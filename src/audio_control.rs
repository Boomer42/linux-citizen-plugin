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
//! - Icon lookup searches standard XDG icon paths (`~/.local/share/icons/hicolor`, `/usr/share/icons/hicolor`,
//!   `breeze`, `Adwaita`, `/usr/share/pixmaps`)—never hardcode personal custom icon themes.
//! - Some apps report generic PulseAudio stream names (`WEBRTC VoiceEngine` = Discord,
//!   `audio-src` = Spotify), so we normalize those to human-readable names.

use serde::{Deserialize, Serialize};
use std::process::Command;

/// Snapshot of one audio output device ("sink") or playing application ("sink-input").
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    /// PulseAudio/PipeWire numeric sink or sink-input index.
    pub index: u32,
    /// Human-readable display name shown in the UI list and on the dial screen.
    pub name: String,
    /// Current volume percentage (`0.0` to `100.0+`).
    pub volume_percent: f32,
    /// `true` if this entry is a hardware output device (sink), `false` if it's an app stream.
    pub is_master: bool,
    /// `true` when currently muted.
    pub is_muted: bool,
    /// Either a base64 `data:image/...` URI loaded from Linux's icon theme, or a fallback emoji.
    pub icon_uri: Option<String>,
}

/// Searches standard Linux XDG icon directories for a real SVG or PNG icon matching the app's
/// executable name (e.g. `firefox`, `discord`, `spotify`), returning it as a base64 data URI.
fn extract_real_icon(binary: &str) -> Option<String> {
    let bin = binary.to_lowercase();
    let mut names_to_check = vec![bin.clone()];

    // Map common Linux process binary names to standard desktop icon filenames
    if bin.contains("firefox") { names_to_check.push("firefox".into()); }
    if bin.contains("spotify") { names_to_check.push("spotify".into()); }
    if bin.contains("chrome") { names_to_check.push("google-chrome".into()); }
    if bin.contains("brave") { names_to_check.push("brave-browser".into()); }
    if bin.contains("discord") { names_to_check.push("discord".into()); }
    if bin.contains("obs") { names_to_check.push("obs".into()); }

    let mut search_dirs: Vec<String> = Vec::new();
    if let Some(data_dir) = dirs::data_local_dir() {
        for sub in [
            "icons/hicolor/scalable/apps",
            "icons/hicolor/128x128/apps",
            "icons/hicolor/64x64/apps",
        ] {
            search_dirs.push(data_dir.join(sub).to_string_lossy().to_string());
        }
    }
    for dir in [
        "/usr/share/icons/hicolor/scalable/apps",
        "/usr/share/icons/hicolor/128x128/apps",
        "/usr/share/icons/hicolor/64x64/apps",
        "/usr/share/icons/hicolor/48x48/apps",
        "/usr/share/icons/breeze/apps/48",
        "/usr/share/icons/Adwaita/scalable/apps",
        "/usr/share/pixmaps",
    ] {
        search_dirs.push(dir.to_string());
    }

    for name in names_to_check {
        for dir in &search_dirs {
            for ext in ["svg", "png"] {
                let path = format!("{}/{}.{}", dir, name, ext);
                if let Ok(bytes) = std::fs::read(&path) {
                    use base64::{engine::general_purpose, Engine as _};
                    let b64 = general_purpose::STANDARD.encode(&bytes);
                    let mime = if ext == "svg" { "image/svg+xml" } else { "image/png" };
                    return Some(format!("data:{};base64,{}", mime, b64));
                }
            }
        }
    }
    None
}

/// Queries `pactl` for all hardware audio output devices (sinks) and active app audio streams
/// (sink-inputs) so the App Volume Control UI and encoder dial can list and control them.
pub fn list_playing_applications() -> Result<Vec<AppInfo>, String> {
    let mut app_infos = Vec::new();

    // 1. Hardware output devices (speakers, headsets, HDMI audio, etc.)
    if let Ok(out) = Command::new("pactl").arg("-f").arg("json").arg("list").arg("sinks").output() {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            if let Some(arr) = json.as_array() {
                for sink in arr {
                    let name_str = sink
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("Master Volume");
                    let name = format!("(Device) {}", name_str);

                    let mut icon = "🔈".to_string();
                    if name_str.to_lowercase().contains("a50")
                        || name_str.to_lowercase().contains("headset")
                        || name_str.to_lowercase().contains("headphones")
                    {
                        icon = "🎧".to_string();
                    } else if name_str == "Master Volume" {
                        icon = "🔊".to_string();
                    }

                    let mut vol: f32 = 100.0;
                    if let Some(vols) = sink.get("volume").and_then(|v| v.as_object()) {
                        if let Some(ch) = vols.values().next() {
                            if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                                vol = pct.trim_end_matches('%').parse().unwrap_or(100.0);
                            }
                        }
                    }
                    let is_muted = sink.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
                    let index = sink.get("index").and_then(|v| v.as_u64()).unwrap_or(999999) as u32;
                    app_infos.push(AppInfo {
                        index,
                        name,
                        volume_percent: vol,
                        is_master: true,
                        is_muted,
                        icon_uri: Some(icon),
                    });
                }
            }
        }
    }

    // 2. Individual playing applications (Discord, Firefox, Spotify, Star Citizen, etc.)
    if let Ok(out) = Command::new("pactl")
        .arg("-f")
        .arg("json")
        .arg("list")
        .arg("sink-inputs")
        .output()
    {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            if let Some(arr) = json.as_array() {
                for input in arr {
                    let index = input.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;

                    let mut name = "Unknown App".to_string();
                    let mut icon = "🔈".to_string();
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

                        if let Some(binary) =
                            props.get("application.process.binary").and_then(|v| v.as_str())
                        {
                            if let Some(real_icon) = extract_real_icon(binary) {
                                icon = real_icon;
                            } else {
                                let bin = binary.to_lowercase();
                                if bin.contains("firefox")
                                    || bin.contains("chrome")
                                    || bin.contains("brave")
                                    || bin.contains("edge")
                                    || bin.contains("web")
                                {
                                    icon = "🌐".to_string();
                                } else if bin.contains("discord")
                                    || bin.contains("teamspeak")
                                    || bin.contains("slack")
                                {
                                    icon = "💬".to_string();
                                } else if bin.contains("spotify")
                                    || bin.contains("vlc")
                                    || bin.contains("mpv")
                                {
                                    icon = "🎵".to_string();
                                } else if bin.contains("obs") {
                                    icon = "🎥".to_string();
                                } else if bin.contains("starcitizen") || bin.contains("rsi") {
                                    icon = "🚀".to_string();
                                }
                            }
                        }
                    }

                    // Friendly name normalization for cryptic PipeWire/WebRTC stream names
                    if name == "WEBRTC VoiceEngine" || name.to_lowercase().contains("discord") {
                        name = "Discord / Voice".into();
                        if icon == "🔈" || icon == "💬" {
                            if let Some(r) = extract_real_icon("discord") {
                                icon = r;
                            } else {
                                icon = "💬".to_string();
                            }
                        }
                    }
                    if name == "audio-src" || name.to_lowercase().contains("spotify") {
                        name = "Spotify".into();
                        if icon == "🔈" || icon == "🎵" {
                            if let Some(r) = extract_real_icon("spotify") {
                                icon = r;
                            } else {
                                icon = "🎵".to_string();
                            }
                        }
                    }

                    let mut vol: f32 = 100.0;
                    if let Some(vols) = input.get("volume").and_then(|v| v.as_object()) {
                        if let Some(ch) = vols.values().next() {
                            if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                                vol = pct.trim_end_matches('%').parse().unwrap_or(100.0);
                            }
                        }
                    }
                    let is_muted = input.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);

                    app_infos.push(AppInfo {
                        index,
                        name,
                        volume_percent: vol,
                        is_master: false,
                        is_muted,
                        icon_uri: Some(icon),
                    });
                }
            }
        }
    }

    Ok(app_infos)
}

/// Flips mute on/off for every active audio stream or device matching `app_name_filter`.
pub fn toggle_app_mute(app_name_filter: &str) -> Result<String, String> {
    if let Ok(apps) = list_playing_applications() {
        for app in apps {
            if app.name.to_lowercase().contains(&app_name_filter.to_lowercase())
                || app.name == app_name_filter
            {
                let target_mute = if app.is_muted { "0" } else { "1" };
                if app.is_master {
                    let _ = Command::new("pactl")
                        .arg("set-sink-mute")
                        .arg(app.index.to_string())
                        .arg(target_mute)
                        .output();
                } else {
                    let _ = Command::new("pactl")
                        .arg("set-sink-input-mute")
                        .arg(app.index.to_string())
                        .arg(target_mute)
                        .output();
                }
            }
        }
    }
    Ok("Mute toggled".into())
}

/// Sets the volume percentage (`0%`..`100%`) for every audio stream or device matching `app_name_filter`.
pub fn set_app_volume(app_name_filter: &str, target_volume_percent: f32) -> Result<String, String> {
    let vol_str = format!("{}%", target_volume_percent as u32);

    if let Ok(apps) = list_playing_applications() {
        for app in apps {
            if app.name.to_lowercase().contains(&app_name_filter.to_lowercase())
                || app.name == app_name_filter
            {
                if app.is_master {
                    let _ = Command::new("pactl")
                        .arg("set-sink-volume")
                        .arg(app.index.to_string())
                        .arg(&vol_str)
                        .output();
                } else {
                    let _ = Command::new("pactl")
                        .arg("set-sink-input-volume")
                        .arg(app.index.to_string())
                        .arg(&vol_str)
                        .output();
                }
            }
        }
    }
    Ok("Volume updated".into())
}
