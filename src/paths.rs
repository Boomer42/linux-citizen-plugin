//! =========================================================================================
//! src/paths.rs — PORTABLE PATHS, LOGGING, DISTRO DETECTION & WINE DISCOVERY
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! Everyone installs Linux, OpenDeck, and Star Citizen in slightly different folders.
//! Instead of hardcoding one person's username or hard drive, this file figures out all
//! folders automatically at runtime:
//!   - Where this plugin lives on your PC (so it can find its icons, keybind table, and log).
//!   - Where OpenDeck stores its config cache files (`~/.config/opendeck/`).
//!   - What Linux distribution & package manager you use (Arch/CachyOS, Ubuntu, Fedora, etc.).
//!   - Where your Star Citizen `drive_c` and Wine runner live when you pick your game folder.
//!
//! FOR FUTURE AIs:
//! - NEVER hardcode user home paths (`/home/...`), mount points (`/mnt/...`), or specific
//!   Wine runner version strings here or anywhere else in the repo.
//! - Always resolve bundled assets (`Default_Icons/`, `Star_Citizen_Default_Keybinds.md`,
//!   `plugin.log`) via `get_plugin_dir()` (which uses `std::env::current_exe()`), never bare
//!   relative paths that break if OpenDeck's working directory changes.

use base64::{engine::general_purpose, Engine as _};
use dashmap::DashMap;
use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// Maximum retention window for `plugin.log` (7 days).
const MAX_LOG_AGE_DAYS: i64 = 7;
/// Hard ceiling for `plugin.log` size (100 MB). When exceeded, trim down to 90 MB of newest lines.
const MAX_LOG_BYTES: u64 = 100 * 1024 * 1024;
const TRIM_TARGET_BYTES: u64 = 90 * 1024 * 1024;

/// Serializes file writes and log pruning so concurrent threads never interleave lines.
static LOG_LOCK: Mutex<()> = Mutex::new(());
/// Counts log writes so we check size/age retention periodically without stat'ing on every single line.
static LOG_WRITE_COUNT: AtomicU64 = AtomicU64::new(0);

/// In-memory cache of bundled default penguin PNGs (base64 data URIs) so button releases
/// never re-read or re-encode the same PNG from disk.
static DEFAULT_ICON_CACHE: OnceLock<DashMap<String, String>> = OnceLock::new();

/// Resolved writable log file path (prefers `plugin.log` beside the binary; automatically falls
/// back to `~/.config/opendeck/linux_citizen_plugin.log` if the plugin lives in a read-only
/// system directory like `/usr/lib/opendeck/plugins/`).
static RESOLVED_LOG_PATH: OnceLock<PathBuf> = OnceLock::new();

/// Cached check for whether OpenDeck/this plugin is running inside a Flatpak sandbox (`/.flatpak-info`).
static IN_FLATPAK: OnceLock<bool> = OnceLock::new();

/// Returns `true` when running inside a Flatpak sandbox (cached once at startup).
pub fn is_running_in_flatpak() -> bool {
    *IN_FLATPAK.get_or_init(|| std::path::Path::new("/.flatpak-info").exists())
}

/// Builds a blocking `std::process::Command` that runs `program` on the real host OS:
/// - On native Linux: returns `Command::new(program)` directly (zero overhead).
/// - Inside Flatpak: automatically wraps with `flatpak-spawn --host <program>` so host tools
///   (`pactl`, `pkill`, `pgrep`, `wine`, Lutris/LUG scripts) work seamlessly once
///   `--talk-name=org.freedesktop.Flatpak` is granted!
pub fn host_command(program: &str) -> std::process::Command {
    if is_running_in_flatpak() {
        let mut cmd = std::process::Command::new("flatpak-spawn");
        cmd.arg("--host").arg(program);
        cmd
    } else {
        std::process::Command::new(program)
    }
}

/// Async (`tokio::process::Command`) counterpart to `host_command()` for non-blocking host probes.
#[allow(dead_code)]
pub fn async_host_command(program: &str) -> tokio::process::Command {
    if is_running_in_flatpak() {
        let mut cmd = tokio::process::Command::new("flatpak-spawn");
        cmd.arg("--host").arg(program);
        cmd
    } else {
        tokio::process::Command::new(program)
    }
}

/// Locale-safe (`LC_ALL=C`) async host command builder so parsed outputs from `ping`, `ps`,
/// `sensors`, `ss`, and `nvidia-smi` work identically on German, French, Spanish, and all other
/// non-English Linux locales (preventing localized labels like `Zeit=` or decimal commas!).
pub fn async_host_command_c(program: &str) -> tokio::process::Command {
    if is_running_in_flatpak() {
        let mut cmd = tokio::process::Command::new("flatpak-spawn");
        cmd.arg("--host").arg("--env=LC_ALL=C").arg(program);
        cmd
    } else {
        let mut cmd = tokio::process::Command::new(program);
        cmd.env("LC_ALL", "C");
        cmd
    }
}

/// Checks whether `bin` exists in `$PATH` on the real host OS (uses `flatpak-spawn --host` when
/// running inside a Flatpak sandbox so host `pactl` / package managers are detected accurately!).
pub fn host_command_exists(bin: &str) -> bool {
    if !is_running_in_flatpak() {
        return find_in_path(bin).is_some();
    }
    host_command("sh")
        .arg("-c")
        .arg("command -v \"$1\" >/dev/null 2>&1")
        .arg("lc_chk")
        .arg(bin)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Finds the folder where the running `linux_citizen_plugin` binary lives.
/// Every bundled asset (icons, default keybinds markdown, and `plugin.log`) sits beside it.
pub fn get_plugin_dir() -> PathBuf {
    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        return exe;
    }
    dirs::config_dir()
        .map(|p| p.join("opendeck").join("plugins").join("com.linuxcitizen.starcitizen.sdPlugin"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Returns a guaranteed-writable path for `plugin.log`: uses `<plugin_dir>/plugin.log` when the
/// plugin directory is writable, and automatically falls back to
/// `~/.config/opendeck/linux_citizen_plugin.log` on read-only system/distro installs.
pub fn get_log_path() -> PathBuf {
    RESOLVED_LOG_PATH
        .get_or_init(|| {
            let primary = get_plugin_dir().join("plugin.log");
            if OpenOptions::new().create(true).append(true).open(&primary).is_ok() {
                return primary;
            }
            get_opendeck_config_dir().join("linux_citizen_plugin.log")
        })
        .clone()
}

/// Finds OpenDeck's user config directory (`$XDG_CONFIG_HOME/opendeck` or `~/.config/opendeck`),
/// creating it if needed so cache files can always be written safely.
pub fn get_opendeck_config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .map(|p| p.join("opendeck"))
        .unwrap_or_else(get_plugin_dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Enforces the dual log retention policy on `plugin.log`:
///   1. Keep at most 7 days of logs (drop anything older than 7 days).
///   2. Never exceed 100 MB on disk (if over 100 MB, keep the newest 90 MB of lines).
/// Whichever limit hits first wins!
///
/// FOR HUMANS:
/// Runs automatically on startup and periodically while you use the plugin so `plugin.log`
/// never quietly fills up your drive with months of old logs.
///
/// FOR FUTURE AIs:
/// - Acquires `LOG_LOCK` and rewrites via `plugin.log.tmp` -> `rename` for crash safety.
/// - Fast-paths out with zero rewrite when file size <= 100 MB and the very first timestamped
///   line is already newer than 7 days.
pub fn prune_log_file() {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    prune_log_locked();
}

fn parse_line_timestamp(line: &str) -> Option<chrono::NaiveDateTime> {
    if !line.starts_with('[') || line.len() < 21 {
        return None;
    }
    let end = line.find(']')?;
    chrono::NaiveDateTime::parse_from_str(&line[1..end], "%Y-%m-%d %H:%M:%S").ok()
}

fn prune_log_locked() {
    let log_path = get_log_path();
    let meta = match std::fs::metadata(&log_path) {
        Ok(m) if m.len() > 0 => m,
        _ => return,
    };

    let cutoff = (chrono::Local::now() - chrono::Duration::days(MAX_LOG_AGE_DAYS)).naive_local();
    let over_size = meta.len() > MAX_LOG_BYTES;

    // Fast path: if under 100 MB, peek at the first few lines to see if the oldest log is already <= 7 days old.
    if !over_size {
        if let Ok(mut f) = std::fs::File::open(&log_path) {
            let mut head = [0u8; 512];
            if let Ok(n) = f.read(&mut head) {
                let sample = String::from_utf8_lossy(&head[..n]);
                for line in sample.lines() {
                    if let Some(ts) = parse_line_timestamp(line) {
                        if ts >= cutoff {
                            return; // Already within both 7 days and 100 MB!
                        }
                        break;
                    }
                }
            }
        }
    }

    // Read either the whole file (if <= 100 MB) or just the newest 90 MB tail (if > 100 MB).
    let mut raw = Vec::new();
    let mut file = match std::fs::File::open(&log_path) {
        Ok(f) => f,
        Err(_) => return,
    };
    if over_size {
        let start = meta.len().saturating_sub(TRIM_TARGET_BYTES);
        let _ = file.seek(SeekFrom::Start(start));
    }
    if file.read_to_end(&mut raw).is_err() {
        return;
    }

    let mut content = String::from_utf8_lossy(&raw).into_owned();
    // If we seeked into the middle of a line, discard the partial first fragment.
    if over_size {
        if let Some(nl) = content.find('\n') {
            content = content[nl + 1..].to_string();
        }
    }

    // Drop any lines older than 7 days while preserving continuation lines belonging to kept entries.
    let mut kept = String::with_capacity(content.len());
    let mut keep_current = true;
    for line in content.lines() {
        if let Some(ts) = parse_line_timestamp(line) {
            keep_current = ts >= cutoff;
        }
        if keep_current {
            kept.push_str(line);
            kept.push('\n');
        }
    }

    // Atomically swap trimmed log into place via a temp sibling file.
    let tmp_path = log_path.with_extension("log.tmp");
    if let Ok(mut tmp) = std::fs::File::create(&tmp_path) {
        if tmp.write_all(kept.as_bytes()).is_ok() {
            let _ = std::fs::rename(&tmp_path, &log_path);
        } else {
            let _ = std::fs::remove_file(&tmp_path);
        }
    }
}

fn write_log_line(formatted: &str) {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let log_path = get_log_path();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "{}", formatted);
    }
    // Periodically check the 7-day / 100 MB cap every 250 writes (zero overhead on hot path).
    let count = LOG_WRITE_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if count % 250 == 0 {
        prune_log_locked();
    }
}

/// Writes one structured, timestamped line to `plugin.log` in the format:
/// `[YYYY-MM-DD HH:MM:SS] [LEVEL] [SOURCE] [CATEGORY] message`
///
/// FOR HUMANS:
/// Every event clearly shows whether it came from `[BACKEND]` (the Rust plugin engine) or
/// `[UI]` (the OpenDeck settings screen), plus a category tag like `[KEY]`, `[DIAL]`, `[ICON]`,
/// `[SETTINGS]`, or `[SIM]` so you can screenshot or copy the Debug Log for troubleshooting.
pub fn log_event(source: &str, category: &str, level: &str, msg: &str) {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] [{}] [{}] [{}] {}", now, level, source, category, msg);
    write_log_line(&formatted);
}

/// Convenience helper for general backend log lines (`[BACKEND] [SYS]`).
pub fn log_to_file(msg: &str, level: &str) {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = if msg.starts_with('[') {
        format!("[{}] [{}] [BACKEND] {}", now, level, msg)
    } else {
        format!("[{}] [{}] [BACKEND] [SYS] {}", now, level, msg)
    };
    write_log_line(&formatted);
}

/// Formats a byte count into human-readable `"12.34 KB"` / `"4.56 MB"` for the Debug Log footer.
fn format_log_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b < 1024.0 {
        format!("{:.2} B", b)
    } else if b < 1_048_576.0 {
        format!("{:.2} KB", b / 1024.0)
    } else {
        format!("{:.2} MB", b / 1_048_576.0)
    }
}

/// Reads the newest `max_lines` lines from `plugin.log` in pure Rust (zero `/usr/bin/tail`
/// subprocess!) under `LOG_LOCK`, returning `(tail_text, human_readable_file_size)`.
///
/// FOR FUTURE AIs:
/// Seeks at most 512 KB back from EOF so even a 95 MB log file tails in <1 millisecond.
pub fn read_log_tail(max_lines: usize) -> (String, String) {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let log_path = get_log_path();
    let meta = match std::fs::metadata(&log_path) {
        Ok(m) => m,
        Err(_) => return (String::new(), "0.00 B".to_string()),
    };
    let size_str = format_log_size(meta.len());
    if meta.len() == 0 {
        return (String::new(), size_str);
    }

    const MAX_READ_BYTES: u64 = 512 * 1024;
    let mut file = match std::fs::File::open(&log_path) {
        Ok(f) => f,
        Err(_) => return (String::new(), size_str),
    };
    let seeked = meta.len() > MAX_READ_BYTES;
    if seeked {
        let _ = file.seek(SeekFrom::Start(meta.len() - MAX_READ_BYTES));
    }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() {
        return (String::new(), size_str);
    }
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if seeked {
        if let Some(nl) = text.find('\n') {
            text = text[nl + 1..].to_string();
        }
    }
    let all_lines: Vec<&str> = text.lines().collect();
    let start = all_lines.len().saturating_sub(max_lines);
    (all_lines[start..].join("\n"), size_str)
}

/// Safely truncates `plugin.log` under `LOG_LOCK` so clearing logs never races with writes or pruning.
pub fn clear_log_file() {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let log_path = get_log_path();
    let _ = std::fs::File::create(&log_path);
}

/// Replaces the current user's `$HOME` directory path with `~` so exported Support Bundles
/// never leak the user's Linux username when pasted into GitHub issues or Discord.
pub fn redact_home_path(text: &str) -> String {
    if let Some(home) = dirs::home_dir() {
        let h = home.to_string_lossy();
        if !h.is_empty() && h != "/" {
            return text.replace(h.as_ref(), "~");
        }
    }
    text.to_string()
}

/// Reads the live plugin version string from the sibling `manifest.json` (never hardcoded!).
pub fn get_plugin_version() -> String {
    let manifest_path = get_plugin_dir().join("manifest.json");
    if let Ok(raw) = std::fs::read_to_string(&manifest_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(v) = val.get("Version").and_then(|s| s.as_str()) {
                return v.to_string();
            }
        }
    }
    "unknown".to_string()
}

/// Cache file path that remembers the user's `actionmaps.xml` path across restarts.
pub fn get_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_path.txt")
}

/// Cache file path that remembers the user's Star Citizen install root across restarts.
pub fn get_root_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_root.txt")
}

/// Cache file path that remembers the selected Star Citizen channel (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`).
pub fn get_channel_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_channel.txt")
}

/// Saves the resolved `actionmaps.xml` path to disk so startup doesn't have to re-scan.
pub fn save_path_to_cache(path: &str) {
    if let Ok(mut file) = std::fs::File::create(get_cache_path()) {
        let _ = file.write_all(path.as_bytes());
    }
}

/// Saves the resolved Star Citizen Wine prefix root to disk.
pub fn save_root_to_cache(path: &str) {
    if let Ok(mut file) = std::fs::File::create(get_root_cache_path()) {
        let _ = file.write_all(path.as_bytes());
    }
}

/// Saves the active Star Citizen release channel (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`, etc.).
pub fn save_channel_to_cache(channel: &str) {
    let clean = channel.trim();
    if clean.is_empty() {
        return;
    }
    if let Ok(mut file) = std::fs::File::create(get_channel_cache_path()) {
        let _ = file.write_all(clean.as_bytes());
    }
}

/// Loads the last saved `actionmaps.xml` path from cache (returns empty string if none).
pub fn load_path_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_cache_path()) {
        let _ = file.read_to_string(&mut s);
    }
    s.trim().to_string()
}

/// Loads the last saved Star Citizen install root from cache (returns empty string if none).
pub fn load_root_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_root_cache_path()) {
        let _ = file.read_to_string(&mut s);
    }
    s.trim().to_string()
}

/// Loads the last saved Star Citizen release channel from cache (defaults to `"LIVE"`).
pub fn load_channel_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_channel_cache_path()) {
        let _ = file.read_to_string(&mut s);
    }
    let trimmed = s.trim();
    if trimmed.is_empty() {
        "LIVE".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Standard Star Citizen install channels shown in the Global Settings dropdown.
pub const STANDARD_SC_CHANNELS: [&str; 4] = ["LIVE", "PTU", "EPTU", "TECH-PREVIEW"];

/// Builds the expected `actionmaps.xml` path for a given Star Citizen Wine prefix root and channel.
///
/// FOR HUMANS:
/// Given your Star Citizen folder and channel (like `LIVE` or `PTU`), this builds the exact
/// path to that channel's keybind file so switching channels takes 1 click.
/// Handles BOTH modern lowercase `user/client` AND legacy uppercase `USER/Client` directories on
/// case-sensitive Linux filesystems (ext4 / btrfs / xfs)!
pub fn build_channel_actionmaps_path(root: &str, channel: &str) -> String {
    let ch = if channel.trim().is_empty() { "LIVE" } else { channel.trim() };
    let base = format!(
        "{}/drive_c/Program Files/Roberts Space Industries/StarCitizen/{}",
        root.trim_end_matches('/'),
        ch
    );
    let lower = format!("{}/user/client/0/Profiles/default/actionmaps.xml", base);
    if std::path::Path::new(&lower).exists() {
        return lower;
    }
    for alt in [
        format!("{}/USER/Client/0/Profiles/default/actionmaps.xml", base),
        format!("{}/USER/client/0/Profiles/default/actionmaps.xml", base),
        format!("{}/user/Client/0/Profiles/default/actionmaps.xml", base),
    ] {
        if std::path::Path::new(&alt).exists() {
            return alt;
        }
    }
    lower
}

/// Extracts the channel folder name (e.g. `"LIVE"`, `"PTU"`, `"EPTU"`) from a full path
/// containing `/StarCitizen/<CHANNEL>/`, if present.
pub fn infer_channel_from_path(path: &str) -> Option<String> {
    let marker = "/StarCitizen/";
    let idx = path.find(marker)?;
    let rest = &path[idx + marker.len()..];
    let ch = rest.split('/').next()?.trim();
    if ch.is_empty() {
        None
    } else {
        Some(ch.to_string())
    }
}

/// Scans `<root>/drive_c/Program Files/Roberts Space Industries/StarCitizen/` to see which
/// channels (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`, plus any custom folders like `HOTFIX`)
/// exist on disk and whether each one already has an `actionmaps.xml` file.
///
/// FOR FUTURE AIs:
/// Always returns the 4 standard channels first in predictable order so the UI dropdown stays
/// familiar even before a user downloads PTU/EPTU, followed by any extra installed channels.
pub fn detect_sc_channels(root: &str) -> Vec<serde_json::Value> {
    let mut names: Vec<String> = STANDARD_SC_CHANNELS.iter().map(|s| s.to_string()).collect();

    let sc_base = PathBuf::from(root.trim_end_matches('/'))
        .join("drive_c/Program Files/Roberts Space Industries/StarCitizen");

    if !root.is_empty() {
        if let Ok(entries) = std::fs::read_dir(&sc_base) {
            let mut extras: Vec<String> = Vec::new();
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        let p = entry.path();
                        let looks_like_channel = p.join("Data.p4k").exists()
                            || p.join("user").exists()
                            || p.join("USER").exists()
                            || p.join("Bin64").exists();
                        if looks_like_channel && !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                            extras.push(name.to_string());
                        }
                    }
                }
            }
            extras.sort();
            names.extend(extras);
        }
    }

    names
        .into_iter()
        .map(|name| {
            let dir = sc_base.join(&name);
            let installed = !root.is_empty() && dir.is_dir();
            let xml_path = if root.is_empty() {
                String::new()
            } else {
                build_channel_actionmaps_path(root, &name)
            };
            let has_xml = !xml_path.is_empty() && std::path::Path::new(&xml_path).exists();
            serde_json::json!({
                "name": name,
                "installed": installed,
                "has_xml": has_xml,
                "xml_path": xml_path
            })
        })
        .collect()
}

/// Reads the real host `/etc/os-release` (preferring `/run/host/etc/os-release` inside Flatpak)
/// to show the user's actual Linux distribution name (e.g. `"CachyOS"`, `"Fedora Linux 42"`,
/// `"Ubuntu 24.04 LTS"`, `"Bazzite"`, `"NixOS"`).
fn read_host_os_release() -> Option<String> {
    if is_running_in_flatpak() {
        if let Ok(c) = std::fs::read_to_string("/run/host/etc/os-release") {
            return Some(c);
        }
    }
    std::fs::read_to_string("/etc/os-release").ok()
}

pub fn detect_linux_distro() -> String {
    if let Some(content) = read_host_os_release() {
        for line in content.lines() {
            if let Some(val) = line.strip_prefix("PRETTY_NAME=") {
                let clean = val.trim().trim_matches('"').to_string();
                if !clean.is_empty() {
                    return clean;
                }
            }
        }
    }
    "Linux".into()
}

/// Pure-Rust `PATH` lookup (replaces `/usr/bin/which`, which is omitted by default on minimal
/// Fedora Workstation, Silverblue/Bazzite, Debian, and Flatpak environments).
///
/// FOR HUMANS:
/// Checks whether a Linux command (like `kdialog`, `zenity`, `convert`, or `dnf`) exists on the
/// system without relying on the external `which` tool being installed.
pub fn find_in_path(bin: &str) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(bin);
        if let Ok(meta) = std::fs::metadata(&candidate) {
            if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Detects which Linux package manager / OS family is installed (`steamos`, `nixos`, `rpm-ostree`,
/// `pacman`, `apt`, `dnf`, `zypper`) — Flatpak-host-aware via `/run/host/etc/os-release` +
/// `host_command_exists()` — so the Dependencies tab shows accurate, runnable commands for EVERY distro!
pub fn detect_install_commands() -> (&'static str, &'static str, &'static str) {
    let os_rel = read_host_os_release().unwrap_or_default().to_lowercase();
    if os_rel.contains("id=steamos") || os_rel.contains("id=\"steamos\"") {
        return (
            "steamos",
            "# SteamOS: xdg-desktop-portal & kdialog are preinstalled",
            "# SteamOS: pactl (pipewire-pulse) is preinstalled",
        );
    }
    if os_rel.contains("id=nixos") || os_rel.contains("id=\"nixos\"") {
        return (
            "nixos",
            "# configuration.nix: environment.systemPackages = [ pkgs.xdg-desktop-portal pkgs.zenity ];",
            "# configuration.nix: environment.systemPackages = [ pkgs.pulseaudio ];",
        );
    }
    let is_atomic_fedora = os_rel.contains("bazzite")
        || os_rel.contains("silverblue")
        || os_rel.contains("kinoite")
        || os_rel.contains("aurora")
        || os_rel.contains("bluefin");
    let has_bin = |name: &str| host_command_exists(name);
    if is_atomic_fedora || has_bin("rpm-ostree") || has_bin("bootc") {
        (
            "rpm-ostree",
            "rpm-ostree install zenity",
            "rpm-ostree install pulseaudio-utils",
        )
    } else if has_bin("pacman")
        || os_rel.contains("id=arch")
        || os_rel.contains("id=cachyos")
        || os_rel.contains("id=endeavouros")
        || os_rel.contains("id=manjaro")
        || os_rel.contains("id_like=arch")
    {
        ("pacman", "sudo pacman -S xdg-desktop-portal zenity", "sudo pacman -S libpulse")
    } else if has_bin("apt-get")
        || os_rel.contains("id=ubuntu")
        || os_rel.contains("id=debian")
        || os_rel.contains("id=linuxmint")
        || os_rel.contains("id=pop")
        || os_rel.contains("id_like=debian")
        || os_rel.contains("id_like=ubuntu")
    {
        ("apt", "sudo apt install xdg-desktop-portal zenity", "sudo apt install pulseaudio-utils")
    } else if has_bin("dnf") || os_rel.contains("id=fedora") || os_rel.contains("id_like=fedora") {
        ("dnf", "sudo dnf install xdg-desktop-portal zenity", "sudo dnf install pulseaudio-utils")
    } else if has_bin("zypper") || os_rel.contains("opensuse") || os_rel.contains("suse") {
        ("zypper", "sudo zypper install xdg-desktop-portal zenity", "sudo zypper install pulseaudio-utils")
    } else {
        (
            "unknown",
            "# Install xdg-desktop-portal (or zenity / kdialog) via your distro package manager",
            "# Install pulseaudio-utils (or libpulse) via your distro package manager",
        )
    }
}

/// First-launch helper: checks standard Linux Star Citizen install locations (LUG Helper config,
/// Lutris, Bottles, Steam/Proton compatdata, Heroic, default Wine prefix) so new users on ANY
/// distro get auto-configured with zero clicks!
pub fn auto_discover_sc_root() -> Option<String> {
    let home = dirs::home_dir()?;
    let h = home.to_string_lossy();
    let mut candidates: Vec<String> = Vec::new();

    // 1. Official LUG Helper config (`~/.config/starcitizen-lug/config` -> `WINEPREFIX=...`)
    if let Ok(lug_cfg) = std::fs::read_to_string(home.join(".config/starcitizen-lug/config")) {
        for line in lug_cfg.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed
                .strip_prefix("WINEPREFIX=")
                .or_else(|| trimmed.strip_prefix("wine_prefix="))
            {
                let p = rest.trim().trim_matches('"').trim_matches('\'');
                if !p.is_empty() {
                    let expanded = p.replace("${HOME}", &h).replace("$HOME", &h);
                    let expanded = if let Some(tail) = expanded.strip_prefix("~/") {
                        format!("{}/{}", h, tail)
                    } else if expanded == "~" {
                        h.to_string()
                    } else {
                        expanded
                    };
                    candidates.push(expanded);
                }
            }
        }
    }

    candidates.extend([
        format!("{}/Games/star-citizen", h),
        format!("{}/Games/star-citizen/star-citizen", h),
        format!("{}/Games/lutris/star-citizen", h),
        format!("{}/.local/share/lutris/star-citizen", h),
        format!("{}/.var/app/net.lutris.Lutris/data/lutris/star-citizen", h),
        format!("{}/.wine", h),
    ]);

    // 2. Flatpak & native Bottles directories
    for bottles_base in [
        home.join(".var/app/com.usebottles.bottles/data/bottles/bottles"),
        home.join(".local/share/bottles/bottles"),
        home.join("Games/Heroic/Prefixes"),
    ] {
        if let Ok(entries) = std::fs::read_dir(&bottles_base) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    candidates.push(entry.path().to_string_lossy().into_owned());
                }
            }
        }
    }

    // 3. Steam / Proton compatdata prefixes (native & Flatpak Steam)
    for compat_base in [
        home.join(".local/share/Steam/steamapps/compatdata"),
        home.join(".steam/steam/steamapps/compatdata"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps/compatdata"),
    ] {
        if let Ok(entries) = std::fs::read_dir(&compat_base) {
            for entry in entries.flatten() {
                let pfx = entry.path().join("pfx");
                if pfx.join("drive_c/Program Files/Roberts Space Industries").exists() {
                    candidates.push(pfx.to_string_lossy().into_owned());
                }
            }
        }
    }

    for cand in candidates {
        if let Some(root) = find_true_root(&cand) {
            let launcher = format!(
                "{}/drive_c/Program Files/Roberts Space Industries/RSI Launcher/RSI Launcher.exe",
                root
            );
            let sc_dir = format!(
                "{}/drive_c/Program Files/Roberts Space Industries/StarCitizen",
                root
            );
            if std::path::Path::new(&launcher).exists() || std::path::Path::new(&sc_dir).exists() {
                return Some(root);
            }
        }
    }
    None
}

/// Searches for a custom LUG / Lutris / Bottles Wine binary (sorted newest-first) inside
/// `<root>/runners`, `<parent>/runners`, `~/.local/share/starcitizen-lug/runners`,
/// `~/.local/share/lutris/runners/wine`, and Bottles runners directories!
pub fn find_wine_in_runners(root: &str) -> Option<String> {
    let root_path = PathBuf::from(root);
    let mut candidate_dirs = vec![root_path.join("runners")];
    if let Some(parent) = root_path.parent() {
        candidate_dirs.push(parent.join("runners"));
    }
    if let Some(home) = dirs::home_dir() {
        candidate_dirs.push(home.join(".local/share/starcitizen-lug/runners"));
        candidate_dirs.push(home.join(".local/share/lutris/runners/wine"));
        candidate_dirs.push(home.join(".var/app/net.lutris.Lutris/data/lutris/runners/wine"));
        candidate_dirs.push(home.join(".local/share/bottles/runners"));
        candidate_dirs.push(home.join(".var/app/com.usebottles.bottles/data/bottles/runners"));
    }

    for runners_dir in candidate_dirs {
        if let Ok(entries) = std::fs::read_dir(&runners_dir) {
            let mut dirs: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect();
            // Sort descending by name so the newest runner version is selected deterministically
            dirs.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
            for dir in dirs {
                for rel in ["bin/wine", "files/bin/wine"] {
                    let wine_path = dir.join(rel);
                    if wine_path.exists() {
                        return Some(wine_path.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    None
}

/// Picks the best Wine command to launch RSI Launcher: prefers a runner inside the Star Citizen
/// directory, and gracefully falls back to the system's `wine` in `PATH`.
pub fn resolve_wine_command(root: &str) -> String {
    if !root.is_empty() {
        if let Some(runner_wine) = find_wine_in_runners(root) {
            return runner_wine;
        }
    }
    "wine".to_string()
}

/// "Smart Path" helper: if a user selects a parent folder (e.g. `.../star-citizen`) OR a folder
/// deep inside `drive_c`, this checks here, one level down, and up to 10 levels up to find the
/// true Wine prefix folder that directly contains `drive_c`.
pub fn find_true_root(start_path: &str) -> Option<String> {
    let mut curr = PathBuf::from(start_path);

    // 1. Right here?
    if curr.join("drive_c").exists() {
        return Some(curr.to_string_lossy().to_string());
    }

    // 2. One subfolder down (common LUG Helper layout: star-citizen/star-citizen/drive_c)?
    if let Ok(entries) = std::fs::read_dir(&curr) {
        for entry in entries.flatten() {
            if entry.path().is_dir() && entry.path().join("drive_c").exists() {
                return Some(entry.path().to_string_lossy().to_string());
            }
        }
    }

    // 3. Walk upward if the user picked something deep inside drive_c.
    for _ in 0..10 {
        if !curr.pop() {
            break;
        }
        if curr.join("drive_c").exists() {
            return Some(curr.to_string_lossy().to_string());
        }
    }

    let s = start_path.to_string();
    if let Some(idx) = s.find("/drive_c") {
        return Some(s[..idx].to_string());
    }
    None
}

/// Loads an action's bundled default penguin icon as a base64 PNG data URI (cached in RAM).
///
/// FOR HUMANS:
/// Whenever a button doesn't have a custom icon, we send its built-in penguin picture.
/// We read each penguin picture from disk ONCE and remember it in memory so button presses
/// feel instant without hammering your SSD.
///
/// FOR FUTURE AIs (OPENDECK WORKAROUND):
/// OpenDeck has a known quirk where calling `set_image(None)` or `set_image("")` fails to restore
/// the manifest's default icon after a custom icon is cleared or released. Explicitly re-sending
/// the cached PNG data URI from `Default_Icons/` bypasses that bug reliably.
pub fn get_default_icon_for_action(uuid: &str) -> String {
    let cache = DEFAULT_ICON_CACHE.get_or_init(DashMap::new);
    if let Some(cached) = cache.get(uuid) {
        return cached.value().clone();
    }

    let rel_path = match uuid {
        "com.linuxcitizen.starcitizen.StartGame" => "Default_Icons/Penguin_Start_Star_Citizen.png",
        "com.linuxcitizen.starcitizen.PageNav" => "Default_Icons/Penguin_Page_Nav.png",
        "com.linuxcitizen.starcitizen.CustomKey" => "Default_Icons/Penguin_Custom_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CitizenKey" => "Default_Icons/Penguin_Citizen_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CustomGroupBind" => "Default_Icons/Penguin_Custom_Group_Bind.png",
        "com.linuxcitizen.starcitizen.TaskKill" => "Default_Icons/Penguin_Task_Kill.png",
        "com.linuxcitizen.starcitizen.Statistics" => "Default_Icons/Penguin_Statistics.png",
        "com.linuxcitizen.starcitizen.AppVolumeControl" => "Default_Icons/Penguin_Knob.png",
        "com.linuxcitizen.starcitizen.ScrollWheelDial" => "Default_Icons/Penguin_Scroll_Wheel_Dial.png",
        _ => return String::new(),
    };

    let full_path = get_plugin_dir().join(rel_path);
    let data_uri = if let Ok(bytes) = std::fs::read(&full_path) {
        log_to_file(&format!("Cached default icon in RAM for action UUID: {}", uuid), "INFO");
        format!("data:image/png;base64,{}", general_purpose::STANDARD.encode(bytes))
    } else {
        String::new()
    };

    if !data_uri.is_empty() {
        cache.insert(uuid.to_string(), data_uri.clone());
    }
    data_uri
}

/// Loads any bundled PNG asset relative to the plugin folder (e.g.
/// `"Default_Icons/OLED_Start_Default.png"`) as a `data:image/png;base64,...` URI and caches it
/// in RAM so repeated action appearances never re-read the disk.
///
/// FOR HUMANS:
/// Used by Start Star Citizen and End Star Citizen to auto-fill their Style 5 OLED Penguin
/// Default & Pressed icons into the button's image slots on first placement, so you can
/// clear or replace them anytime just like a custom upload.
pub fn load_bundled_icon_data_uri(rel_path: &str) -> String {
    let cache = DEFAULT_ICON_CACHE.get_or_init(DashMap::new);
    let cache_key = format!("rel:{}", rel_path);
    if let Some(cached) = cache.get(&cache_key) {
        return cached.value().clone();
    }

    let full_path = get_plugin_dir().join(rel_path);
    let data_uri = if let Ok(bytes) = std::fs::read(&full_path) {
        log_to_file(&format!("Cached bundled OLED icon in RAM: {}", rel_path), "INFO");
        format!("data:image/png;base64,{}", general_purpose::STANDARD.encode(bytes))
    } else {
        log_to_file(&format!("Missing bundled icon asset: {}", full_path.display()), "WARN");
        String::new()
    };

    if !data_uri.is_empty() {
        cache.insert(cache_key, data_uri.clone());
    }
    data_uri
}

/// Returns the bundled Style 5 OLED Minimal Penguin Default (`is_pressed == false`) or Pressed
/// (`is_pressed == true`) 144x144 PNG data URI for Linux Citizen's OLED PNG actions (8 actions;
/// Live Statistics renders dynamic SVG telemetry directly).
///
/// FOR HUMANS:
/// Every button and dial in Linux Citizen ships with matching OLED Minimal Penguin artwork
/// (pitch-black OLED idle + frosted-white pressed) stored in `Default_Icons/OLED_*.png`.
/// Both auto-initialization on first placement and the Appearance tab's **Restore** button
/// pull straight from this RAM-cached helper.
pub fn get_oled_icon_for_action(uuid: &str, is_pressed: bool) -> String {
    let rel_path = match (uuid, is_pressed) {
        ("com.linuxcitizen.starcitizen.StartGame", false) => "Default_Icons/OLED_Start_Default.png",
        ("com.linuxcitizen.starcitizen.StartGame", true) => "Default_Icons/OLED_Start_Pressed.png",
        ("com.linuxcitizen.starcitizen.PageNav", false) => "Default_Icons/OLED_PageNav_Default.png",
        ("com.linuxcitizen.starcitizen.PageNav", true) => "Default_Icons/OLED_PageNav_Pressed.png",
        ("com.linuxcitizen.starcitizen.TaskKill", false) => "Default_Icons/OLED_End_Default.png",
        ("com.linuxcitizen.starcitizen.TaskKill", true) => "Default_Icons/OLED_End_Pressed.png",
        ("com.linuxcitizen.starcitizen.CustomKey", false) => "Default_Icons/OLED_CustomKey_Default.png",
        ("com.linuxcitizen.starcitizen.CustomKey", true) => "Default_Icons/OLED_CustomKey_Pressed.png",
        ("com.linuxcitizen.starcitizen.CitizenKey", false) => "Default_Icons/OLED_CitizenKey_Default.png",
        ("com.linuxcitizen.starcitizen.CitizenKey", true) => "Default_Icons/OLED_CitizenKey_Pressed.png",
        ("com.linuxcitizen.starcitizen.CustomGroupBind", false) => "Default_Icons/OLED_GroupBind_Default.png",
        ("com.linuxcitizen.starcitizen.CustomGroupBind", true) => "Default_Icons/OLED_GroupBind_Pressed.png",
        ("com.linuxcitizen.starcitizen.AppVolumeControl", false) => "Default_Icons/OLED_VolumeDial_Default.png",
        ("com.linuxcitizen.starcitizen.AppVolumeControl", true) => "Default_Icons/OLED_VolumeDial_Pressed.png",
        ("com.linuxcitizen.starcitizen.ScrollWheelDial", false) => "Default_Icons/OLED_CustomDial_Default.png",
        ("com.linuxcitizen.starcitizen.ScrollWheelDial", true) => "Default_Icons/OLED_CustomDial_Pressed.png",
        _ => return String::new(),
    };
    load_bundled_icon_data_uri(rel_path)
}

/// Detects earlier bundled OLED Penguin data URIs (v1.4.3 `"START SC"`/`"END SC"` and v1.4.4
/// white-outlined small-text icons) so v1.4.5 seamlessly upgrades those slots to the crisp,
/// outline-free, Stream-Deck-legible large-text icons without touching user uploads or cleared slots.
pub fn is_legacy_v143_oled_uri(uri: &str) -> bool {
    uri.starts_with("data:image/png;base64,")
        && matches!(
            uri.len(),
            // v1.4.3 Start/End abbreviated PNGs
            24990 | 32406 | 22126 | 29046
            // v1.4.4 white-outlined small-text PNGs
            | 19278 | 19486 | 19530 | 19802 | 21262 | 22022 | 22302
            | 30874 | 31050 | 31414 | 31526 | 32786 | 34054 | 34390
        )
}

/// Returns `true` when `StarCitizen.exe` itself is currently running (not just the RSI Launcher).
///
/// FOR HUMANS:
/// Used by the smart `Start Star Citizen` key to automatically morph into `End Star Citizen`
/// (icon + terminate action) while the game is actively running, then revert once it exits.
pub fn is_sc_game_running() -> bool {
    matches!(find_running_sc_process(), Some(("StarCitizen.exe", _)))
}

/// Checks whether Star Citizen (`StarCitizen.exe`) or the RSI Launcher (`RSI Launcher.exe`)
/// is already running so pressing **Start Star Citizen** never spawns duplicate copies.
///
/// FOR HUMANS:
/// Scans running Linux processes (ignoring zombie/exited processes) to see if either the game
/// or the RSI Launcher is already open before launching another instance.
///
/// FOR FUTURE AIs:
/// - Native Linux reads `/proc/<pid>/cmdline` + `/proc/<pid>/stat` in pure Rust (<1ms, zero forks).
/// - Inside Flatpak, `/proc` is isolated to the sandbox PID namespace, so we probe via
///   `host_command("pgrep")` (`flatpak-spawn --host pgrep`) to see real host processes.
pub fn find_running_sc_process() -> Option<(&'static str, String)> {
    if is_running_in_flatpak() {
        for (label, pattern) in [
            ("StarCitizen.exe", "StarCitizen\\.exe"),
            ("RSI Launcher.exe", "RSI Launcher\\.exe"),
        ] {
            if let Ok(out) = host_command("pgrep").arg("-if").arg(pattern).output() {
                if out.status.success() {
                    let pid = String::from_utf8_lossy(&out.stdout)
                        .lines()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !pid.is_empty() {
                        return Some((label, pid));
                    }
                }
            }
        }
        return None;
    }

    let self_pid = std::process::id().to_string();
    let entries = std::fs::read_dir("/proc").ok()?;
    let mut launcher_match: Option<String> = None;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let pid = name.to_string_lossy();
        if pid == self_pid || !pid.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // Skip zombie ('Z') or dead ('X') processes that haven't been reaped yet
        if let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) {
            if let Some(rparen) = stat.rfind(')') {
                let state = stat[rparen + 1..].trim_start().chars().next();
                if matches!(state, Some('Z') | Some('X') | Some('x')) {
                    continue;
                }
            }
        }
        let Ok(raw) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        if raw.is_empty() {
            continue;
        }
        let cmdline = String::from_utf8_lossy(&raw).replace('\0', " ");
        let lower = cmdline.to_lowercase();

        // Ignore shells / grep / pkill helper commands and CIG's CrashHandler so a crash reporter
        // or a shell running `pkill StarCitizen.exe` never falsely matches the live game!
        let first_arg = lower.split_whitespace().next().unwrap_or("");
        let first_bin = first_arg.rsplit('/').next().unwrap_or(first_arg);
        if matches!(
            first_bin,
            "pgrep" | "pkill" | "grep" | "sh" | "bash" | "zsh" | "dash" | "fish"
        ) || lower.contains("crashhandler")
        {
            continue;
        }

        if lower.contains("starcitizen.exe") {
            return Some(("StarCitizen.exe", pid.into_owned()));
        }
        if launcher_match.is_none() && lower.contains("rsi launcher.exe") {
            launcher_match = Some(pid.into_owned());
        }
    }

    launcher_match.map(|pid| ("RSI Launcher.exe", pid))
}
