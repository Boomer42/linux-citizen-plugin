//! =========================================================================================
//! src/audio_control.rs — LINUX AUDIO MIXER (PIPEWIRE / PULSEAUDIO VIA `pactl`)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This file lets your Stream Deck dials control the volume of individual apps (like Discord,
//! Spotify, Firefox, or Star Citizen) and your speakers/headset on Linux:
//!   - `list_playing_applications()` asks Linux's audio server (`pactl`) what speakers/headsets
//!     and sound-playing apps are active right now, along with their current volume, mute state,
//!     and desktop icon (falling back to a friendly emoji if no icon file is found).
//!   - `set_app_volume()` changes the volume of a chosen app or audio device.
//!   - `toggle_app_mute()` mutes or unmutes it when you press the dial down.
//!
//! FOR FUTURE AIs:
//! - Uses `pactl -f json` which works seamlessly on both PipeWire (`pipewire-pulse`) and legacy
//!   PulseAudio without requiring C FFI audio bindings.
//! - Icon lookup dynamically detects the user's active desktop icon theme (`kdeglobals` /
//!   `gtk-3.0/settings.ini` / `gtk-4.0/settings.ini`) plus standard XDG `hicolor` (including
//!   `256x256`/`512x512` and Flatpak exports), `breeze`, `Adwaita`, and `/usr/share/pixmaps`—
//!   never hardcode personal icon themes.
//! - `extract_real_icon()` is `pub` so `actions.rs` can also resolve icons by saved app name
//!   when an app (Spotify, Firefox, Chrome, Discord) is paused or not currently emitting audio.
//! - Some apps report generic PulseAudio stream names (`WEBRTC VoiceEngine` = Discord,
//!   `audio-src` = Spotify), so we normalize those to human-readable names.

use crate::paths::{host_command, is_running_in_flatpak};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

/// Sentinel sink index representing Linux's dynamic `@DEFAULT_SINK@` (always follows whichever
/// speakers or USB/Bluetooth headset are currently active!).
pub const DEFAULT_SINK_INDEX: u32 = u32::MAX;

/// Sentinel source index representing Linux's dynamic `@DEFAULT_SOURCE@` (always follows
/// whichever microphone input is currently active!).
pub const DEFAULT_SOURCE_INDEX: u32 = u32::MAX - 1;

/// Builds a locale-safe (`LC_ALL=C`) `pactl` command that works across all Linux locales
/// (English, German, French, Spanish, etc.) AND automatically bridges out of Flatpak via
/// `flatpak-spawn --host` when OpenDeck runs inside a Flatpak sandbox.
fn pactl_cmd() -> Command {
    if is_running_in_flatpak() {
        let mut cmd = Command::new("flatpak-spawn");
        cmd.arg("--host").arg("--env=LC_ALL=C").arg("pactl");
        cmd
    } else {
        let mut cmd = host_command("pactl");
        cmd.env("LC_ALL", "C");
        cmd
    }
}

/// In-memory cache of desktop app icons (`lookup_key -> Option<base64 data URI>`) so spinning
/// a volume dial never re-scans `/usr/share/icons` or re-encodes SVG/PNG files from disk.
static APP_ICON_CACHE: OnceLock<DashMap<String, Option<String>>> = OnceLock::new();

/// Cached list of resolved icon search directories (computed once per plugin lifetime).
static ICON_SEARCH_DIRS: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// Snapshot of one audio output device ("sink"), microphone input ("source"), or playing app ("sink-input").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    /// PulseAudio/PipeWire numeric sink, source, or sink-input index (or sentinel `DEFAULT_*_INDEX`).
    pub index: u32,
    /// Human-readable display name shown in the UI list and on the dial screen.
    pub name: String,
    /// Current volume / gain percentage (`0.0` to `100.0+`).
    pub volume_percent: f32,
    /// `true` if this entry is a hardware device (sink or microphone source), `false` if it's an app stream.
    pub is_master: bool,
    /// `true` if this entry is a microphone input (`source`), `false` if it's an output (`sink`/`sink-input`).
    #[serde(default)]
    pub is_source: bool,
    /// `true` when currently muted.
    pub is_muted: bool,
    /// Either a base64 `data:image/...` URI loaded from Linux's icon theme, or a fallback emoji.
    pub icon_uri: Option<String>,
}

/// Reads the user's active Linux desktop icon theme name dynamically from KDE (`kdeglobals`)
/// or GTK (`gtk-3.0/settings.ini`, `gtk-4.0/settings.ini`) without hardcoding any theme.
fn detect_active_icon_theme() -> Option<String> {
    let mut cfg_dirs: Vec<PathBuf> = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        cfg_dirs.push(cfg);
    }
    // Inside Flatpak, `dirs::config_dir()` points at `~/.var/app/<id>/config`, so also check host `~/.config`.
    if let Some(home) = dirs::home_dir() {
        let host_cfg = home.join(".config");
        if !cfg_dirs.contains(&host_cfg) {
            cfg_dirs.push(host_cfg);
        }
    }

    for cfg in &cfg_dirs {
        // 1. KDE Plasma (~/.config/kdeglobals -> [Icons] Theme=...)
        if let Ok(content) = std::fs::read_to_string(cfg.join("kdeglobals")) {
            let mut in_icons = false;
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with('[') {
                    in_icons = trimmed == "[Icons]";
                } else if in_icons {
                    if let Some(theme) = trimmed.strip_prefix("Theme=") {
                        let clean = theme.trim();
                        if !clean.is_empty() {
                            return Some(clean.to_string());
                        }
                    }
                }
            }
        }

        // 2. GNOME / GTK (~/.config/gtk-3.0/settings.ini or gtk-4.0/settings.ini)
        for rel in ["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"] {
            if let Ok(content) = std::fs::read_to_string(cfg.join(rel)) {
                for line in content.lines() {
                    if let Some(theme) = line.trim().strip_prefix("gtk-icon-theme-name=") {
                        let clean = theme.trim();
                        if !clean.is_empty() {
                            return Some(clean.to_string());
                        }
                    }
                }
            }
        }
    }

    None
}

/// Builds and caches the ordered list of existing XDG icon directories on this machine:
/// active desktop theme first, then user/Flatpak/system `hicolor`, then `breeze`/`Adwaita`/`pixmaps`.
fn get_icon_search_dirs() -> &'static Vec<PathBuf> {
    ICON_SEARCH_DIRS.get_or_init(|| {
        let mut dirs_out: Vec<PathBuf> = Vec::new();
        let mut push_if_exists = |p: PathBuf| {
            if p.is_dir() && !dirs_out.contains(&p) {
                dirs_out.push(p);
            }
        };

        let theme_subdirs = [
            "scalable/apps",
            "apps/scalable",
            "apps/64",
            "apps/48",
            "128x128/apps",
            "256x256/apps",
            "64x64/apps",
            "48x48/apps",
            "512x512/apps",
        ];

        // 1. User's active desktop icon theme (KDE / GNOME / GTK)
        if let Some(theme) = detect_active_icon_theme() {
            let mut theme_roots: Vec<PathBuf> = Vec::new();
            if let Some(data_dir) = dirs::data_local_dir() {
                theme_roots.push(data_dir.join("icons").join(&theme));
            }
            if let Some(home) = dirs::home_dir() {
                theme_roots.push(home.join(".icons").join(&theme));
                theme_roots.push(home.join(".local/share/icons").join(&theme));
                theme_roots.push(home.join(".nix-profile/share/icons").join(&theme));
            }
            if let Ok(xdg_dirs) = std::env::var("XDG_DATA_DIRS") {
                for d in std::env::split_paths(&xdg_dirs) {
                    theme_roots.push(d.join("icons").join(&theme));
                }
            }
            theme_roots.push(PathBuf::from("/run/host/usr/share/icons").join(&theme));
            theme_roots.push(PathBuf::from("/run/current-system/sw/share/icons").join(&theme));
            theme_roots.push(PathBuf::from("/usr/share/icons").join(&theme));

            for root in theme_roots {
                for sub in &theme_subdirs {
                    push_if_exists(root.join(sub));
                }
            }
        }

        // 2. Standard XDG, NixOS ($XDG_DATA_DIRS), and Flatpak host icon trees
        let mut hicolor_roots: Vec<PathBuf> = Vec::new();
        if let Some(data_dir) = dirs::data_local_dir() {
            hicolor_roots.push(data_dir.join("icons/hicolor"));
            hicolor_roots.push(data_dir.join("flatpak/exports/share/icons/hicolor"));
        }
        if let Some(home) = dirs::home_dir() {
            hicolor_roots.push(home.join(".local/share/icons/hicolor"));
            hicolor_roots.push(home.join(".local/share/flatpak/exports/share/icons/hicolor"));
            hicolor_roots.push(home.join(".nix-profile/share/icons/hicolor"));
        }
        if let Ok(xdg_dirs) = std::env::var("XDG_DATA_DIRS") {
            for d in std::env::split_paths(&xdg_dirs) {
                hicolor_roots.push(d.join("icons/hicolor"));
            }
        }
        hicolor_roots.push(PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor"));
        hicolor_roots.push(PathBuf::from("/run/host/usr/share/icons/hicolor"));
        hicolor_roots.push(PathBuf::from("/run/current-system/sw/share/icons/hicolor"));
        hicolor_roots.push(PathBuf::from("/usr/share/icons/hicolor"));

        for root in hicolor_roots {
            for sub in [
                "scalable/apps",
                "256x256/apps",
                "128x128/apps",
                "512x512/apps",
                "64x64/apps",
                "48x48/apps",
            ] {
                push_if_exists(root.join(sub));
            }
        }

        // 3. Common desktop fallback themes & pixmaps (Native, Flatpak host, and NixOS)
        for fallback in [
            "/usr/share/icons/breeze/apps/48",
            "/usr/share/icons/breeze-dark/apps/48",
            "/usr/share/icons/Adwaita/scalable/apps",
            "/usr/share/pixmaps",
            "/run/host/usr/share/icons/breeze/apps/48",
            "/run/host/usr/share/icons/Adwaita/scalable/apps",
            "/run/host/usr/share/pixmaps",
            "/run/current-system/sw/share/icons/breeze/apps/48",
            "/run/current-system/sw/share/icons/Adwaita/scalable/apps",
            "/run/current-system/sw/share/pixmaps",
        ] {
            push_if_exists(PathBuf::from(fallback));
        }

        dirs_out
    })
}

/// Searches the user's active Linux desktop icon theme and standard XDG/Flatpak icon directories
/// for a real SVG or PNG icon matching an app binary, `application.icon_name`, or display name
/// (e.g. `firefox`, `discord`, `spotify`, `google-chrome`), caching the result in RAM.
pub fn extract_real_icon(name_or_binary: &str) -> Option<String> {
    let key = name_or_binary.trim().to_lowercase();
    if key.is_empty() {
        return None;
    }
    let cache = APP_ICON_CACHE.get_or_init(DashMap::new);
    if let Some(cached) = cache.get(&key) {
        return cached.value().clone();
    }

    let mut names_to_check: Vec<String> = vec![name_or_binary.trim().to_string(), key.clone()];

    // Map common Linux process binaries & app display names to real XDG / Flatpak / theme filenames
    if key.contains("firefox") {
        for n in ["firefox", "org.mozilla.firefox", "firefox-default"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("spotify") {
        for n in ["spotify", "Spotify", "spotify-client", "spotify-launcher", "com.spotify.Client"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("chrome") {
        for n in ["google-chrome", "chrome", "googlechrome", "com.google.Chrome", "chromium"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("chromium") {
        for n in ["chromium", "chromium-browser", "org.chromium.Chromium"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("brave") {
        for n in ["brave-browser", "brave", "com.brave.Browser"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("discord") || key.contains("vesktop") {
        for n in ["discord", "com.discordapp.Discord", "vesktop", "discord-bin"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("obs") {
        for n in ["com.obsproject.Studio", "obs"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("steam") {
        for n in ["steam", "com.valvesoftware.Steam"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("vlc") {
        names_to_check.push("vlc".into());
    }
    if key.contains("vivaldi") {
        for n in ["vivaldi", "vivaldi-stable"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("zen") {
        for n in ["zen-browser", "zen", "io.github.zen_browser.zen"] {
            names_to_check.push(n.into());
        }
    }
    if key.contains("edge") {
        for n in ["microsoft-edge", "com.microsoft.Edge"] {
            names_to_check.push(n.into());
        }
    }

    let search_dirs = get_icon_search_dirs();
    let mut found: Option<String> = None;

    'outer: for dir in search_dirs {
        for name in &names_to_check {
            for ext in ["svg", "png"] {
                let path = dir.join(format!("{}.{}", name, ext));
                if let Ok(bytes) = std::fs::read(&path) {
                    use base64::{engine::general_purpose, Engine as _};
                    let b64 = general_purpose::STANDARD.encode(&bytes);
                    let mime = if ext == "svg" { "image/svg+xml" } else { "image/png" };
                    found = Some(format!("data:{};base64,{}", mime, b64));
                    break 'outer;
                }
            }
        }
    }

    cache.insert(key, found.clone());
    found
}

/// Queries `pactl` for the dynamic `@DEFAULT_SINK@`, all hardware audio output devices (sinks),
/// and active app audio streams (sink-inputs) so Volume Dial Control can list and control them.
pub fn list_playing_applications() -> Result<Vec<AppInfo>, String> {
    let mut app_infos = Vec::new();

    // Detect the active default sink name so we can pin `(Master) Default System Output` at top.
    let default_sink_name = pactl_cmd()
        .arg("get-default-sink")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    // 1. Hardware output devices (speakers, headsets, HDMI audio, etc.)
    //    Uses `pactl_list_items()` which tries `-f json` first (PipeWire / PulseAudio 16+) and
    //    falls back seamlessly to plain-text `pactl list` on Ubuntu 22.04 / Mint 21 / Pop!_OS!
    for sink in pactl_list_items("sinks") {
        let sink_sys_name = sink.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let name_str = sink
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("Master Volume");
        let name = format!("(Device) {}", name_str);

        let mut icon = "preset:speaker".to_string();
        if name_str.to_lowercase().contains("a50")
            || name_str.to_lowercase().contains("headset")
            || name_str.to_lowercase().contains("headphones")
        {
            icon = "preset:headset".to_string();
        } else if name_str == "Master Volume" {
            icon = "preset:master_mixer".to_string();
        }

        let mut vol: f32 = 100.0;
        if let Some(vols) = sink.get("volume").and_then(|v| v.as_object()) {
            if let Some(ch) = vols.values().next() {
                if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                    vol = pct.trim().trim_end_matches('%').trim().parse().unwrap_or(100.0);
                }
            }
        }
        let is_muted = sink.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
        let index = sink.get("index").and_then(|v| v.as_u64()).unwrap_or(999999) as u32;

        // Pin dynamic Default System Output (`@DEFAULT_SINK@`) at the very top of the list
        // so dials keep working automatically when switching speakers <-> headsets!
        if !default_sink_name.is_empty() && sink_sys_name == default_sink_name {
            app_infos.insert(
                0,
                AppInfo {
                    index: DEFAULT_SINK_INDEX,
                    name: "(Master) Default System Output".to_string(),
                    volume_percent: vol,
                    is_master: true,
                    is_source: false,
                    is_muted,
                    icon_uri: Some("preset:master_mixer".to_string()),
                },
            );
        }

        app_infos.push(AppInfo {
            index,
            name,
            volume_percent: vol,
            is_master: true,
            is_source: false,
            is_muted,
            icon_uri: Some(icon),
        });
    }

    // 1b. Microphone inputs (`sources`, skipping loopback `.monitor` devices)
    let default_source_name = pactl_cmd()
        .arg("get-default-source")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    {
        let mut mic_entries: Vec<AppInfo> = Vec::new();
        let mut default_mic: Option<AppInfo> = None;

        for src in pactl_list_items("sources") {
            let src_sys_name = src.get("name").and_then(|v| v.as_str()).unwrap_or("");
            // Skip virtual monitor loopbacks (they mirror speaker output, not real microphones)
            let is_monitor = src_sys_name.ends_with(".monitor")
                || src
                    .get("monitor_source")
                    .and_then(|v| v.as_str())
                    .map(|s| !s.is_empty())
                    .unwrap_or(false)
                || src
                    .get("properties")
                    .and_then(|p| p.get("device.class"))
                    .and_then(|v| v.as_str())
                    .map(|c| c == "monitor")
                    .unwrap_or(false);
            if is_monitor {
                continue;
            }

            let desc = src
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("Microphone");
            let mut vol: f32 = 100.0;
            if let Some(vols) = src.get("volume").and_then(|v| v.as_object()) {
                if let Some(ch) = vols.values().next() {
                    if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                        vol = pct.trim().trim_end_matches('%').trim().parse().unwrap_or(100.0);
                    }
                }
            }
            let is_muted = src.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
            let index = src.get("index").and_then(|v| v.as_u64()).unwrap_or(999998) as u32;

            if !default_source_name.is_empty() && src_sys_name == default_source_name {
                default_mic = Some(AppInfo {
                    index: DEFAULT_SOURCE_INDEX,
                    name: "(Mic) Default Microphone".to_string(),
                    volume_percent: vol,
                    is_master: true,
                    is_source: true,
                    is_muted,
                    icon_uri: Some("preset:mic_studio".to_string()),
                });
            }

            mic_entries.push(AppInfo {
                index,
                name: format!("(Mic) {}", desc),
                volume_percent: vol,
                is_master: true,
                is_source: true,
                is_muted,
                icon_uri: Some("preset:mic_studio".to_string()),
            });
        }

        // Pin `(Mic) Default Microphone` right underneath `(Master) Default System Output`!
        if let Some(dm) = default_mic {
            let insert_pos = if app_infos
                .first()
                .map(|a| a.index == DEFAULT_SINK_INDEX)
                .unwrap_or(false)
            {
                1
            } else {
                0
            };
            app_infos.insert(insert_pos, dm);
        }
        app_infos.extend(mic_entries);
    }

    // 2. Individual playing applications (Discord, Firefox, Spotify, Star Citizen, etc.)
    for input in pactl_list_items("sink-inputs") {
                    let index = input.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;

                    let mut name = "Unknown App".to_string();
                    let mut icon = "preset:speaker".to_string();
                    if let Some(props) = input.get("properties").and_then(|v| v.as_object()) {
                        if let Some(app_name) =
                            props.get("application.name").and_then(|v| v.as_str())
                        {
                            name = app_name.to_string();
                        } else if let Some(media_name) =
                            props.get("media.name").and_then(|v| v.as_str())
                        {
                            name = media_name.to_string();
                        }

                        // Try explicit PulseAudio icon_name first, then process binary, then app name
                        let mut resolved_icon: Option<String> = None;
                        if let Some(icon_name) =
                            props.get("application.icon_name").and_then(|v| v.as_str())
                        {
                            resolved_icon = extract_real_icon(icon_name);
                        }
                        let binary_str = props
                            .get("application.process.binary")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if resolved_icon.is_none() && !binary_str.is_empty() {
                            resolved_icon = extract_real_icon(binary_str);
                        }
                        if resolved_icon.is_none() && name != "Unknown App" {
                            resolved_icon = extract_real_icon(&name);
                        }

                        if let Some(real_icon) = resolved_icon {
                            icon = real_icon;
                        } else if !binary_str.is_empty() {
                            let bin = binary_str.to_lowercase();
                            if bin.contains("firefox")
                                || bin.contains("chrome")
                                || bin.contains("brave")
                                || bin.contains("edge")
                                || bin.contains("web")
                            {
                                icon = "preset:sound_wave".to_string();
                            } else if bin.contains("discord")
                                || bin.contains("teamspeak")
                                || bin.contains("slack")
                            {
                                icon = "preset:voice_comms".to_string();
                            } else if bin.contains("spotify")
                                || bin.contains("vlc")
                                || bin.contains("mpv")
                            {
                                icon = "preset:music_note".to_string();
                            } else if bin.contains("obs") {
                                icon = "preset:tv_monitor".to_string();
                            } else if bin.contains("starcitizen") || bin.contains("rsi") {
                                icon = "preset:game_audio".to_string();
                            }
                        }
                    }

                    // Check stream properties + `/proc/<pid>` (`cmdline`, `cwd`, `environ` WINEPREFIX,
                    // walking up 3 parent PIDs) so BOTH `StarCitizen.exe` AND `RSI Launcher.exe`
                    // running under Wine / LUG / Lutris / Proton / Electron (`wine64-preloader`,
                    // `ALSA plug-in`, `Chromium`, `Wwise`, `FMOD`) are always recognized cleanly as
                    // "Star Citizen" with the `game_audio` icon!
                    let is_star_citizen_stream = input
                        .get("properties")
                        .and_then(|v| v.as_object())
                        .map(|props| is_sc_or_launcher_audio_props(props, &name))
                        .unwrap_or(false);

                    // Friendly name normalization for cryptic PipeWire/WebRTC/Wine stream names
                    if is_star_citizen_stream {
                        name = "Star Citizen".into();
                        if icon == "preset:speaker" || icon.starts_with("preset:") {
                            icon = "preset:game_audio".to_string();
                        }
                    } else if name == "WEBRTC VoiceEngine" || name.to_lowercase().contains("discord") {
                        name = "Discord / Voice".into();
                        if icon == "preset:speaker" || icon == "preset:voice_comms" {
                            if let Some(r) = extract_real_icon("discord") {
                                icon = r;
                            } else {
                                icon = "preset:voice_comms".to_string();
                            }
                        }
                    }
                    if name == "audio-src" || name.to_lowercase().contains("spotify") {
                        name = "Spotify".into();
                        if icon == "preset:speaker" || icon == "preset:music_note" {
                            if let Some(r) = extract_real_icon("spotify") {
                                icon = r;
                            } else {
                                icon = "preset:music_note".to_string();
                            }
                        }
                    }

                    let mut vol: f32 = 100.0;
                    if let Some(vols) = input.get("volume").and_then(|v| v.as_object()) {
                        if let Some(ch) = vols.values().next() {
                            if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                                vol = pct.trim().trim_end_matches('%').trim().parse().unwrap_or(100.0);
                            }
                        }
                    }
                    let is_muted = input.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);

                    app_infos.push(AppInfo {
                        index,
                        name,
                        volume_percent: vol,
                        is_master: false,
                        is_source: false,
                        is_muted,
                        icon_uri: Some(icon),
                    });
    }

    Ok(app_infos)
}

/// Fetches `pactl list <kind>` (`"sinks"`, `"sources"`, or `"sink-inputs"`), using `-f json` on
/// PipeWire / PulseAudio 16+ and automatically falling back to plain-text parsing on Ubuntu 22.04,
/// Linux Mint 21, and Pop!_OS 22.04 (`PulseAudio 15.99.1`, which does not support `-f json`).
fn pactl_list_items(kind: &str) -> Vec<serde_json::Value> {
    if let Ok(out) = pactl_cmd().arg("-f").arg("json").arg("list").arg(kind).output() {
        if out.status.success() {
            if let Ok(serde_json::Value::Array(arr)) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                return arr;
            }
        }
    }
    // Plain-text fallback for PulseAudio 15.x LTS distros (already runs under `LC_ALL=C`)
    let Ok(out) = pactl_cmd().arg("list").arg(kind).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut items: Vec<serde_json::Value> = Vec::new();
    let mut cur_idx: Option<u64> = None;
    let mut cur_name = String::new();
    let mut cur_desc = String::new();
    let mut cur_mute = false;
    let mut cur_vol_pct = "100%".to_string();
    let mut cur_monitor = String::new();
    let mut cur_props = serde_json::Map::new();
    let mut in_props = false;

    let flush = |items: &mut Vec<serde_json::Value>,
                 idx: Option<u64>,
                 name: &mut String,
                 desc: &mut String,
                 mute: &mut bool,
                 vol: &mut String,
                 mon: &mut String,
                 props: &mut serde_json::Map<String, serde_json::Value>| {
        if let Some(i) = idx {
            items.push(serde_json::json!({
                "index": i,
                "name": name.clone(),
                "description": if desc.is_empty() { name.clone() } else { desc.clone() },
                "mute": *mute,
                "volume": { "front-left": { "value_percent": vol.clone() } },
                "monitor_source": mon.clone(),
                "properties": serde_json::Value::Object(std::mem::take(props))
            }));
        }
        name.clear();
        desc.clear();
        *mute = false;
        *vol = "100%".to_string();
        mon.clear();
        props.clear();
    };

    for line in text.lines() {
        if !line.starts_with('\t') && !line.starts_with(' ') {
            if let Some((_, num_str)) = line.split_once('#') {
                if let Ok(idx) = num_str.trim().parse::<u64>() {
                    flush(
                        &mut items,
                        cur_idx.take(),
                        &mut cur_name,
                        &mut cur_desc,
                        &mut cur_mute,
                        &mut cur_vol_pct,
                        &mut cur_monitor,
                        &mut cur_props,
                    );
                    cur_idx = Some(idx);
                    in_props = false;
                }
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed == "Properties:" {
            in_props = true;
            continue;
        }
        if in_props {
            if !line.starts_with("\t\t") && !line.starts_with("        ") {
                in_props = false;
            } else if let Some((k, v)) = trimmed.split_once(" = ") {
                let clean_v = v.trim().trim_matches('"').to_string();
                cur_props.insert(k.trim().to_string(), serde_json::Value::String(clean_v));
                continue;
            }
        }
        if let Some(rest) = trimmed.strip_prefix("Name:") {
            cur_name = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Description:") {
            cur_desc = rest.trim().to_string();
        } else if let Some(rest) = trimmed.strip_prefix("Mute:") {
            cur_mute = rest.trim().eq_ignore_ascii_case("yes");
        } else if let Some(rest) = trimmed.strip_prefix("Monitor of Sink:") {
            let m = rest.trim();
            if m != "n/a" {
                cur_monitor = m.to_string();
            }
        } else if let Some(rest) = trimmed.strip_prefix("Volume:") {
            if let Some(pct_tok) = rest
                .split_whitespace()
                .find(|t| t.trim_end_matches(',').ends_with('%'))
            {
                cur_vol_pct = pct_tok.trim_end_matches(',').to_string();
            }
        }
    }
    flush(
        &mut items,
        cur_idx.take(),
        &mut cur_name,
        &mut cur_desc,
        &mut cur_mute,
        &mut cur_vol_pct,
        &mut cur_monitor,
        &mut cur_props,
    );
    items
}

/// Direct fast-path mute toggle using an already-known PulseAudio/PipeWire index
/// (handles app streams, output sinks / `@DEFAULT_SINK@`, and microphone inputs / `@DEFAULT_SOURCE@`).
/// Returns `true` if `pactl` succeeded, or `false` if the stream index disappeared (e.g. app closed/restarted).
pub fn toggle_app_mute_by_index(index: u32, is_master: bool, is_source: bool, currently_muted: bool) -> bool {
    let target_mute = if currently_muted { "0" } else { "1" };
    let (cmd, target) = if is_source {
        let t = if index == DEFAULT_SOURCE_INDEX {
            "@DEFAULT_SOURCE@".to_string()
        } else {
            index.to_string()
        };
        ("set-source-mute", t)
    } else if is_master {
        let t = if index == DEFAULT_SINK_INDEX {
            "@DEFAULT_SINK@".to_string()
        } else {
            index.to_string()
        };
        ("set-sink-mute", t)
    } else {
        ("set-sink-input-mute", index.to_string())
    };
    pactl_cmd()
        .arg(cmd)
        .arg(&target)
        .arg(target_mute)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Direct fast-path volume / mic gain setter using an already-known PulseAudio/PipeWire index
/// (handles app streams, output sinks / `@DEFAULT_SINK@`, and microphone inputs / `@DEFAULT_SOURCE@`).
/// Returns `true` if `pactl` succeeded, or `false` if the stream index disappeared (e.g. app closed/restarted).
pub fn set_app_volume_by_index(index: u32, is_master: bool, is_source: bool, target_volume_percent: f32) -> bool {
    let vol_str = format!("{}%", target_volume_percent.round() as u32);
    let (cmd, target) = if is_source {
        let t = if index == DEFAULT_SOURCE_INDEX {
            "@DEFAULT_SOURCE@".to_string()
        } else {
            index.to_string()
        };
        ("set-source-volume", t)
    } else if is_master {
        let t = if index == DEFAULT_SINK_INDEX {
            "@DEFAULT_SINK@".to_string()
        } else {
            index.to_string()
        };
        ("set-sink-volume", t)
    } else {
        ("set-sink-input-volume", index.to_string())
    };
    pactl_cmd()
        .arg(cmd)
        .arg(&target)
        .arg(&vol_str)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Detects whether a PipeWire / PulseAudio sink-input belongs to **Star Citizen** OR **RSI Launcher**
/// under Wine / LUG Helper / Lutris / Bottles / Proton!
///
/// FOR HUMANS (NO CODING REQUIRED):
/// On Linux, Star Citizen and the RSI Launcher run inside Wine, so PipeWire often reports them
/// under generic names like `wine64-preloader`, `ALSA plug-in [wine64-preloader]`, `Chromium`,
/// `Wwise`, or `FMOD` instead of "Star Citizen". This inspects the stream metadata AND walks the
/// Linux process tree (`/proc/<pid>/cmdline`, `cwd`, and `WINEPREFIX` environment) so ONE
/// "Star Citizen" dial reliably controls BOTH the RSI Launcher and the live game!
fn is_sc_or_launcher_audio_props(
    props: &serde_json::Map<String, serde_json::Value>,
    resolved_name: &str,
) -> bool {
    let matches_sc_text = |s: &str| -> bool {
        let low = s.to_lowercase();
        low.contains("starcitizen")
            || low.contains("star citizen")
            || low.contains("star-citizen")
            || low.contains("rsi launcher")
            || low.contains("rsilauncher")
            || low.contains("roberts space industries")
    };

    if matches_sc_text(resolved_name) {
        return true;
    }
    for key in [
        "application.name",
        "application.process.binary",
        "media.name",
        "node.name",
        "application.icon_name",
    ] {
        if let Some(val) = props.get(key).and_then(|v| v.as_str()) {
            if matches_sc_text(val) {
                return true;
            }
        }
    }

    // Walk up to 4 process hops (`pid` -> `PPid`) inspecting `cmdline`, `cwd`, and `environ` (`WINEPREFIX`).
    // Inside Flatpak, host PIDs are not visible in sandbox `/proc`, so fall through to the Wine/Wwise/FMOD check!
    if !crate::paths::is_running_in_flatpak() {
        if let Some(pid_str) = props.get("application.process.id").and_then(|v| v.as_str()) {
            let mut cur_pid = pid_str.trim().parse::<u32>().ok();
            for _ in 0..4 {
                let Some(pid) = cur_pid else { break };
                if pid <= 1 {
                    break;
                }
                if let Ok(raw_cmd) = std::fs::read(format!("/proc/{}/cmdline", pid)) {
                    let cmd_str = String::from_utf8_lossy(&raw_cmd);
                    if matches_sc_text(&cmd_str) {
                        return true;
                    }
                }
                if let Ok(cwd) = std::fs::read_link(format!("/proc/{}/cwd", pid)) {
                    if matches_sc_text(&cwd.to_string_lossy()) {
                        return true;
                    }
                }
                if let Ok(raw_env) = std::fs::read(format!("/proc/{}/environ", pid)) {
                    // Only inspect Wine/Proton/Lutris path variables to avoid false matches from unrelated env vars
                    for entry in raw_env.split(|&b| b == 0) {
                        let s = String::from_utf8_lossy(entry);
                        let sl = s.to_lowercase();
                        if (sl.starts_with("wineprefix=")
                            || sl.starts_with("steam_compat_data_path=")
                            || sl.starts_with("lutris_")
                            || sl.starts_with("umu_"))
                            && matches_sc_text(&sl)
                        {
                            return true;
                        }
                    }
                }
                // Read parent PID (`PPid:`) from `/proc/<pid>/status`
                cur_pid = std::fs::read_to_string(format!("/proc/{}/status", pid))
                    .ok()
                    .and_then(|st| {
                        st.lines().find_map(|l| {
                            l.strip_prefix("PPid:")
                                .and_then(|rest| rest.trim().parse::<u32>().ok())
                        })
                    });
            }
        }
    }

    // Fallback for Flatpak (where host `/proc` is isolated) or PID-less Wine/Wwise/FMOD bridge streams
    let joined = format!(
        "{} {} {}",
        resolved_name,
        props.get("application.process.binary").and_then(|v| v.as_str()).unwrap_or(""),
        props.get("media.name").and_then(|v| v.as_str()).unwrap_or("")
    )
    .to_lowercase();
    let looks_like_wine_audio = joined.contains("wine")
        || joined.contains("wwise")
        || joined.contains("fmod")
        || joined.contains("xaudio");
    if looks_like_wine_audio && crate::paths::find_running_sc_process().is_some() {
        return true;
    }

    false
}

/// Normalizes an application name into lowercase alphanumeric characters with any trailing
/// `.exe` stripped so `"StarCitizen.exe"`, `"Star Citizen"`, and `"StarCitizen"` always match!
fn normalize_app_token(s: &str) -> String {
    let low = s.trim().to_lowercase();
    let stripped = low.strip_suffix(".exe").unwrap_or(&low);
    stripped
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

/// Filters an already-fetched `AppInfo` snapshot for every active stream/device/mic matching
/// `app_name_filter`. Prefers exact name match first, then case-insensitive substring & normalized
/// alphanumeric match so reopened apps (Firefox, Spotify, Discord, Wine `StarCitizen.exe`) always
/// reconnect even on a brand-new stream index!
pub fn match_apps_in_slice(all_apps: &[AppInfo], app_name_filter: &str) -> Vec<AppInfo> {
    let trimmed = app_name_filter.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let exact: Vec<AppInfo> = all_apps
        .iter()
        .filter(|app| app.name.eq_ignore_ascii_case(trimmed))
        .cloned()
        .collect();
    if !exact.is_empty() {
        return exact;
    }
    let filter_low = trimmed.to_lowercase();
    let filter_tok = normalize_app_token(trimmed);
    all_apps
        .iter()
        .filter(|app| {
            let n = app.name.to_lowercase();
            if n.contains(&filter_low) || (!app.is_master && !app.is_source && filter_low.contains(&n)) {
                return true;
            }
            if !app.is_master && !app.is_source && !filter_tok.is_empty() {
                let n_tok = normalize_app_token(&app.name);
                if !n_tok.is_empty() && (n_tok.contains(&filter_tok) || filter_tok.contains(&n_tok)) {
                    return true;
                }
            }
            false
        })
        .cloned()
        .collect()
}

/// Finds all active audio devices, microphones, or streams matching `app_name_filter` in one `pactl` query.
pub fn find_matching_apps(app_name_filter: &str) -> Vec<AppInfo> {
    let all = list_playing_applications().unwrap_or_default();
    match_apps_in_slice(&all, app_name_filter)
}

/// Sets the volume/gain percentage (`0%`..`100%`) for every audio stream, device, or mic matching `app_name_filter`.
pub fn set_app_volume(app_name_filter: &str, target_volume_percent: f32) -> Result<String, String> {
    for app in find_matching_apps(app_name_filter) {
        set_app_volume_by_index(app.index, app.is_master, app.is_source, target_volume_percent);
    }
    Ok("Volume updated".into())
}

/// Toggles mute on every audio stream, device, or mic matching `app_name_filter` (used by UI Mute button).
/// Computes one shared target state so multi-stream apps (e.g. Firefox with 2 audio tabs) stay in sync.
pub fn toggle_app_mute(app_name_filter: &str) -> Result<bool, String> {
    let apps = find_matching_apps(app_name_filter);
    if apps.is_empty() {
        return Ok(false);
    }
    let currently_muted = apps.iter().all(|a| a.is_muted);
    for app in &apps {
        toggle_app_mute_by_index(app.index, app.is_master, app.is_source, currently_muted);
    }
    Ok(!currently_muted)
}
