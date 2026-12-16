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
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::PathBuf;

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

/// Returns the full path to `plugin.log` inside the active plugin directory.
pub fn get_log_path() -> PathBuf {
    get_plugin_dir().join("plugin.log")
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

/// Writes one timestamped line (`[YYYY-MM-DD HH:MM:SS] [LEVEL] message`) to `plugin.log`.
/// This is the file shown inside the Settings -> Debug Log tab.
pub fn log_to_file(msg: &str, level: &str) {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] [{}] {}", now, level, msg);
    let log_path = get_log_path();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "{}", formatted);
    }
}

/// Cache file path that remembers the user's `actionmaps.xml` path across restarts.
pub fn get_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_path.txt")
}

/// Cache file path that remembers the user's Star Citizen install root across restarts.
pub fn get_root_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_root.txt")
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

/// Reads `/etc/os-release` to show the user's actual Linux distribution name
/// (e.g. `"CachyOS"`, `"Fedora Linux 42"`, `"Ubuntu 24.04 LTS"`).
pub fn detect_linux_distro() -> String {
    if let Ok(content) = std::fs::read_to_string("/etc/os-release") {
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

/// Detects which Linux package manager is installed (`pacman`, `apt`, `dnf`, `zypper`) so the
/// Dependencies tab shows ready-to-copy install commands that match the user's OS.
pub fn detect_install_commands() -> (&'static str, &'static str, &'static str) {
    let has_bin = |name: &str| {
        std::process::Command::new("which")
            .arg(name)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    };
    if has_bin("pacman") {
        ("pacman", "sudo pacman -S kdialog zenity", "sudo pacman -S imagemagick")
    } else if has_bin("apt-get") {
        ("apt", "sudo apt install kdialog zenity", "sudo apt install imagemagick")
    } else if has_bin("dnf") {
        ("dnf", "sudo dnf install kdialog zenity", "sudo dnf install ImageMagick")
    } else if has_bin("zypper") {
        ("zypper", "sudo zypper install kdialog zenity", "sudo zypper install ImageMagick")
    } else {
        (
            "unknown",
            "Install kdialog or zenity via your package manager",
            "Install imagemagick via your package manager",
        )
    }
}

/// Searches for a custom LUG/Lutris Wine binary inside `<root>/runners/*/bin/wine` or
/// `<parent_of_root>/runners/*/bin/wine` so launching Star Citizen uses your SC runner.
pub fn find_wine_in_runners(root: &str) -> Option<String> {
    let root_path = PathBuf::from(root);
    let mut candidate_dirs = vec![root_path.join("runners")];
    if let Some(parent) = root_path.parent() {
        candidate_dirs.push(parent.join("runners"));
    }

    for runners_dir in candidate_dirs {
        if let Ok(entries) = std::fs::read_dir(&runners_dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    let wine_path = entry.path().join("bin/wine");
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

/// Loads an action's bundled default penguin icon as a base64 PNG data URI.
///
/// FOR FUTURE AIs (OPENDECK WORKAROUND):
/// OpenDeck has a known quirk where calling `set_image(None)` or `set_image("")` fails to restore
/// the manifest's default icon after a custom icon is cleared or released. Explicitly re-sending
/// the PNG bytes from `Default_Icons/` bypasses that bug reliably.
pub fn get_default_icon_for_action(uuid: &str) -> String {
    log_to_file(
        &format!("Image manually restored/fallback triggered for action UUID: {}", uuid),
        "INFO",
    );
    let rel_path = match uuid {
        "com.linuxcitizen.starcitizen.StartGame" => "Default_Icons/Penguin_Start_Star_Citizen.png",
        "com.linuxcitizen.starcitizen.CustomKey" => "Default_Icons/Penguin_Custom_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CitizenKey" => "Default_Icons/Penguin_Citizen_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CustomGroupBind" => "Default_Icons/Penguin_Custom_Group_Bind.png",
        "com.linuxcitizen.starcitizen.TaskKill" => "Default_Icons/Penguin_Task_Kill.png",
        "com.linuxcitizen.starcitizen.ScrollWheelDial" => "Default_Icons/Penguin_Scroll_Wheel_Dial.png",
        _ => return String::new(),
    };

    let full_path = get_plugin_dir().join(rel_path);
    if let Ok(bytes) = std::fs::read(&full_path) {
        format!("data:image/png;base64,{}", general_purpose::STANDARD.encode(bytes))
    } else {
        String::new()
    }
}
