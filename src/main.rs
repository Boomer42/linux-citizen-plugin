// src/main.rs - v1.0.0
//
// =========================================================================================
// LINUX CITIZEN PLUGIN - v1.0.0
// =========================================================================================

use openaction::*;
use openaction::global_events::*;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use mouse_keyboard_input::VirtualDevice;
use mouse_keyboard_input::key_codes::*;
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write, Read};
use std::time::{Duration, SystemTime};
use std::thread;
use std::sync::Arc;
use dashmap::DashMap;
use tokio::sync::mpsc;
use tokio::process::Command;
use std::path::PathBuf;
use base64::{Engine as _, engine::general_purpose};

mod audio_control;
use crate::audio_control::*; 

// -----------------------------------------------------------------------------------------
// DATA STRUCTURES
// -----------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CustomKeySettings {
    pub key: String,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CitizenKeySettings {
    #[serde(rename = "action_id")]
    pub action_id: String,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "lowercase")]
pub enum GroupEntryType { Custom, Citizen }
impl Default for GroupEntryType { fn default() -> Self { GroupEntryType::Custom } }

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GroupEntry {
    #[serde(default)]
    pub entry_type: GroupEntryType,
    pub key: String,
    pub action_id: String,
    pub delay: f64,
    #[serde(default)]
    pub delay_unit: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GroupSettings {
    pub entries: Vec<GroupEntry>,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct TaskKillSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct StatisticsSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub display_stat: String,
    #[serde(default)]
    pub layout_order: Vec<String>,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

fn default_true() -> bool { true }

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct AppVolumeSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub application_name: String,
    #[serde(default)]
    pub default_volume: f32,
    #[serde(default = "default_true")]
    pub show_title: bool,
    #[serde(default = "default_true")]
    pub show_vol: bool,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GlobalSettings {
    #[serde(alias = "actionmapsPath", default)]
    pub actionmaps_path: String,
    #[serde(alias = "scRoot", default)]
    pub sc_root: String,
    #[serde(default = "default_poll_rate")]
    pub poll_rate: u64,
    #[serde(default = "default_poll_unit")]
    pub poll_unit: String,
}
fn default_poll_rate() -> u64 { 30 }
fn default_poll_unit() -> String { "s".into() }

#[derive(Debug)]
enum WorkJob {
    Single(String),
    Sequence(Vec<GroupEntry>),
    RawAction(InputAction),
}

// -----------------------------------------------------------------------------------------
// UTILS
// -----------------------------------------------------------------------------------------

/// Resolves the directory containing the running plugin binary so all bundled assets
/// (icons, default keybinds markdown, plugin.log) work regardless of install location or CWD.
fn get_plugin_dir() -> PathBuf {
    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        return exe;
    }
    dirs::config_dir()
        .map(|p| p.join("opendeck").join("plugins").join("com.linuxcitizen.starcitizen.sdPlugin"))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Resolves the plugin's log file path dynamically inside the active plugin directory.
fn get_log_path() -> PathBuf {
    get_plugin_dir().join("plugin.log")
}

/// Resolves the OpenDeck user config directory respecting XDG_CONFIG_HOME.
fn get_opendeck_config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .map(|p| p.join("opendeck"))
        .unwrap_or_else(get_plugin_dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn log_to_file(msg: &str, level: &str) {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] [{}] {}", now, level, msg);
    let log_path = get_log_path();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "{}", formatted);
    }
}

fn get_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_path.txt")
}

fn get_root_cache_path() -> PathBuf {
    get_opendeck_config_dir().join("linux_citizen_root.txt")
}

fn save_path_to_cache(path: &str) {
    if let Ok(mut file) = std::fs::File::create(get_cache_path()) { let _ = file.write_all(path.as_bytes()); }
}

fn save_root_to_cache(path: &str) {
    if let Ok(mut file) = std::fs::File::create(get_root_cache_path()) { let _ = file.write_all(path.as_bytes()); }
}

fn load_path_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_cache_path()) { let _ = file.read_to_string(&mut s); }
    s.trim().to_string()
}

fn load_root_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_root_cache_path()) { let _ = file.read_to_string(&mut s); }
    s.trim().to_string()
}

fn format_bytes(bytes_per_sec: f64) -> String {
    if bytes_per_sec > 1048576.0 { format!("{:.1} MB/s", bytes_per_sec / 1048576.0) }
    else if bytes_per_sec > 1024.0 { format!("{:.1} KB/s", bytes_per_sec / 1024.0) }
    else { format!("{:.0} B/s", bytes_per_sec) }
}

/// Detects the running Linux distribution from /etc/os-release (PRETTY_NAME).
fn detect_linux_distro() -> String {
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

/// Searches for a Wine runner binary inside `<root>/runners` or `<parent_of_root>/runners`.
fn find_wine_in_runners(root: &str) -> Option<String> {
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

/// Resolves the best available Wine executable for the given SC root, falling back to `wine` in PATH.
fn resolve_wine_command(root: &str) -> String {
    if !root.is_empty() {
        if let Some(runner_wine) = find_wine_in_runners(root) {
            return runner_wine;
        }
    }
    "wine".to_string()
}

fn find_true_root(start_path: &str) -> Option<String> {
    let mut curr = std::path::PathBuf::from(start_path);
    
    // First, check if drive_c is immediately here
    if curr.join("drive_c").exists() {
        return Some(curr.to_string_lossy().to_string());
    }

    // Next, look down one level (e.g. user selected 'star-citizen', but prefix is inside 'star-citizen/star-citizen')
    if let Ok(entries) = std::fs::read_dir(&curr) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if entry.path().join("drive_c").exists() {
                    return Some(entry.path().to_string_lossy().to_string());
                }
            }
        }
    }

    // Walk up until we find drive_c or hit root
    for _ in 0..10 {
        if !curr.pop() { break; }
        if curr.join("drive_c").exists() {
            return Some(curr.to_string_lossy().to_string());
        }
    }
    
    // If we didn't find drive_c walking up, maybe we are inside it?
    let s = start_path.to_string();
    if let Some(idx) = s.find("/drive_c") {
        return Some(s[..idx].to_string());
    }
    None
}

/// Splits a `+`-delimited key sequence while preserving `n+` and `num+` (Numpad Plus) intact.
fn split_key_sequence(seq: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = seq.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '+' {
            let lower = cur.trim().to_lowercase();
            if (lower == "n" || lower == "num") && (i + 1 == chars.len() || chars[i + 1] == '+') {
                cur.push('+');
                out.push(cur.trim().to_string());
                cur.clear();
                if i + 1 < chars.len() && chars[i + 1] == '+' {
                    i += 1;
                }
            } else {
                let tok = cur.trim().to_string();
                if !tok.is_empty() { out.push(tok); }
                cur.clear();
            }
        } else {
            cur.push(chars[i]);
        }
        i += 1;
    }
    let tok = cur.trim().to_string();
    if !tok.is_empty() { out.push(tok); }
    out
}

/// Translates Star Citizen XML keyboard/mouse input tokens (e.g. `lalt+np_5`, `f6+lalt`, `mwheel_up`)
/// into the normalized labels expected by both `map_label_to_info()` and `KeyMap.html`.
/// Modifiers are always ordered before primary keys so `simulate_sequence()` presses modifiers first.
fn convert_sc_input(input: &str) -> String {
    let mut modifiers = Vec::new();
    let mut keys = Vec::new();
    for p in split_key_sequence(input) {
        let clean = p.trim().to_lowercase();
        if clean.is_empty() || clean == "none" { continue; }
        let mapped = match clean.as_str() {
            "lalt" => { modifiers.push("LAlt".to_string()); continue; }
            "ralt" => { modifiers.push("RAlt".to_string()); continue; }
            "lctrl" => { modifiers.push("LCtrl".to_string()); continue; }
            "rctrl" => { modifiers.push("RCtrl".to_string()); continue; }
            "lshift" => { modifiers.push("LShift".to_string()); continue; }
            "rshift" => { modifiers.push("RShift".to_string()); continue; }
            "space" => "Space".to_string(),
            "enter" | "return" => "Enter".to_string(),
            "escape" | "esc" => "Esc".to_string(),
            "backspace" | "bksp" => "Bksp".to_string(),
            "tab" => "Tab".to_string(),
            "comma" => ",".to_string(),
            "period" | "dot" => ".".to_string(),
            "slash" => "/".to_string(),
            "minus" => "-".to_string(),
            "equals" | "equal" => "=".to_string(),
            "semicolon" => ";".to_string(),
            "apostrophe" => "'".to_string(),
            "lbracket" | "bracket_left" => "[".to_string(),
            "rbracket" | "bracket_right" => "]".to_string(),
            "backslash" => "\\".to_string(),
            "grave" | "~" => "`".to_string(),
            "up" => "Up".to_string(),
            "down" => "Down".to_string(),
            "left" => "Left".to_string(),
            "right" => "Right".to_string(),
            "insert" | "ins" => "Ins".to_string(),
            "home" | "hm" => "Hm".to_string(),
            "pgup" | "pgu" => "PgU".to_string(),
            "delete" | "del" => "Del".to_string(),
            "end" => "End".to_string(),
            "pgdn" | "pgd" => "PgD".to_string(),
            "print" | "sysrq" | "prt" => "Prt".to_string(),
            "scrolllock" | "scr" => "Scr".to_string(),
            "pause" | "pse" => "Pse".to_string(),
            "mouse1" => "Mouse1".to_string(),
            "mouse2" => "Mouse2".to_string(),
            "mouse3" => "Mouse3".to_string(),
            "mwheel_up" | "scroll up" => "Scroll Up".to_string(),
            "mwheel_down" | "scroll down" => "Scroll Down".to_string(),
            "np_add" | "num+" => "n+".to_string(),
            "np_subtract" | "num-" => "n-".to_string(),
            "np_multiply" | "num*" => "n*".to_string(),
            "np_divide" | "num/" => "n/".to_string(),
            "np_period" | "num." => "n.".to_string(),
            "np_enter" | "nent" => "nent".to_string(),
            s if s.starts_with("np_") && s.len() > 3 => format!("n{}", &s[3..]),
            s if s.starts_with("np") && s.len() > 2 => format!("n{}", &s[2..]),
            s if s.starts_with("num") && s.len() == 4 && s[3..].chars().all(|c| c.is_ascii_digit()) => format!("n{}", &s[3..]),
            s if s.starts_with('f') && s.len() >= 2 && s[1..].chars().all(|c| c.is_ascii_digit()) => s.to_uppercase(),
            other => other.to_string(),
        };
        keys.push(mapped);
    }
    modifiers.extend(keys);
    modifiers.join("+")
}

fn parse_actionmaps(path: &str) -> DashMap<String, String> {
    let map = DashMap::new();
    if path.is_empty() { return map; }
    let file = match std::fs::File::open(path) { Ok(f) => f, Err(_) => return map };
    let reader = BufReader::new(file);
    let mut current_action: Option<String> = None;
    for line in reader.lines().map_while(Result::ok) {
        let l = line.trim();
        
        // 1. Detect Action start
        if let Some(start) = l.find("<action name=\"") {
            let rest = &l[start + 14..];
            if let Some(end) = rest.find('\"') { 
                let action_name = rest[..end].to_string();
                // Clear any existing default for this action immediately.
                // If we find a keyboard rebind later, we will update it.
                map.insert(action_name.clone(), "".to_string());
                current_action = Some(action_name); 
            }
        }
        
        // 2. Check for Keyboard rebind within that action
        if let Some(action_name) = &current_action {
            if l.contains("device=\"keyboard\"") {
                if let Some(start) = l.find("input=\"") {
                    let rest = &l[start + 7..];
                    if let Some(end) = rest.find('\"') {
                        let converted = convert_sc_input(&rest[..end]);
                        map.insert(action_name.clone(), converted);
                        // We found our keyboard bind, stop looking in this action
                        current_action = None;
                    }
                }
            }
        }
        
        // 3. Reset on close tag
        if l.contains("</action>") { current_action = None; }
    }
    map
}

fn get_sc_defaults() -> DashMap<String, String> {
    let m = DashMap::new();
    let md_path = get_plugin_dir().join("Star_Citizen_Default_Keybinds.md");

    if let Ok(content) = std::fs::read_to_string(&md_path) {
        for line in content.lines() {
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() >= 4 {
                let key = parts[2].trim().replace("`", "");
                let internal_id = parts[3].trim().replace("`", "");
                // Skip header and Markdown alignment separator rows (e.g. --- or :---)
                let is_separator = internal_id.trim_matches(|c| c == '-' || c == ':').is_empty();
                if !internal_id.is_empty() && internal_id != "Internal ID" && !is_separator {
                    let mapped_key = convert_sc_input(&key);
                    if !mapped_key.is_empty() {
                        m.insert(internal_id, mapped_key);
                    }
                }
            }
        }
    } else {
        log_to_file(&format!("Could not read defaults file at {:?}", md_path), "WARN");
    }
    m
}

// --- Scanning Logic ---
fn check_uinput_module() -> bool { std::path::Path::new("/dev/uinput").exists() }
fn check_input_group() -> bool { if let Ok(out) = std::process::Command::new("groups").output() { String::from_utf8_lossy(&out.stdout).contains("input") } else { false } }
fn check_udev_rules() -> bool { std::path::Path::new("/etc/udev/rules.d/99-uinput.rules").exists() }
fn check_executable_bit() -> bool { if let Ok(exe) = std::env::current_exe() { if let Ok(meta) = std::fs::metadata(exe) { use std::os::unix::fs::PermissionsExt; return meta.permissions().mode() & 0o111 != 0; } } false }

/// Detects the host distro's package manager and returns distro-appropriate install commands
/// for the Dependencies tab's COPY boxes (kdialog/zenity and ImageMagick).
fn detect_install_commands() -> (&'static str, &'static str, &'static str) {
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
        ("unknown", "Install kdialog or zenity via your package manager", "Install imagemagick via your package manager")
    }
}

async fn perform_scan() -> serde_json::Value {
    let k_out = Command::new("which").arg("kdialog").output().await;
    let z_out = Command::new("which").arg("zenity").output().await;
    let img_out = Command::new("which").arg("convert").output().await;
    let uinput_mod = check_uinput_module();
    let input_grp = check_input_group();
    let udev_r = check_udev_rules();
    let exec_b = check_executable_bit();
    let distro = detect_linux_distro();
    let (pkg_mgr, cmd_kdialog, cmd_magick) = detect_install_commands();

    let kdialog = k_out.as_ref().map(|o| o.status.success()).unwrap_or(false);
    let zenity = z_out.as_ref().map(|o| o.status.success()).unwrap_or(false);
    let imagemagick = img_out.as_ref().map(|o| o.status.success()).unwrap_or(false);

    let mut dep_logs = Vec::new();
    
    // Dependencies Logs
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Detected OS: {} (pkg: {})", distro, pkg_mgr)}));
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning kdialog/zenity... (kdialog: {}, zenity: {})", kdialog, zenity)}));
    if let Ok(o) = &k_out { if o.status.success() { dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())})); } }
    if let Ok(o) = &z_out { if o.status.success() { dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())})); } }
    
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning imagemagick (convert)... ({})", imagemagick)}));
    if let Ok(o) = &img_out { if o.status.success() { dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())})); } }

    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning uinput module... ({})", uinput_mod)}));
    if uinput_mod { dep_logs.push(serde_json::json!({"text": "[DEP] Found /dev/uinput"})); }

    // Permissions Logs
    let mut perm_logs = Vec::new();
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking user groups for 'input'... ({})", input_grp)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking udev rules at /etc/udev/rules.d/99-uinput.rules... ({})", udev_r)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking executable bit for plugin... ({})", exec_b)}));

    serde_json::json!({
        "permissions": { "uinput_module": uinput_mod, "input_group": input_grp, "udev_rules": udev_r, "executable": exec_b, "logs": perm_logs },
        "dependencies": {
            "kdialog": kdialog || zenity,
            "imagemagick": imagemagick,
            "uinput": uinput_mod,
            "distro": distro,
            "pkg_manager": pkg_mgr,
            "install_cmds": { "kdialog": cmd_kdialog, "imagemagick": cmd_magick },
            "logs": dep_logs
        }
    })
}

// -----------------------------------------------------------------------------------------
// ENGINE
// -----------------------------------------------------------------------------------------

pub struct PluginEngine {
    worker: Arc<InputWorker>,
    actionmaps_path: DashMap<String, String>,
    sc_root: DashMap<String, String>,
    resolved_binds: Arc<DashMap<String, String>>,
    default_binds: DashMap<String, String>,
    last_press: DashMap<String, SystemTime>,
    citizen_ids: DashMap<String, String>,
    custom_ids: DashMap<String, String>,
    group_ids: DashMap<String, String>,
    task_kill_ids: DashMap<String, String>,
    start_game_ids: DashMap<String, String>,
    stats_ids: DashMap<String, String>,
    avol_ids: DashMap<String, String>,
    swd_ids: DashMap<String, String>,
    toggle_states: DashMap<String, bool>,
    cached_nickname: Arc<DashMap<String, String>>,
    last_net_bytes: Arc<DashMap<String, (u64, u64, SystemTime)>>,
    global_activity: Arc<DashMap<String, Vec<String>>>, 
    mapping_active: Arc<std::sync::atomic::AtomicBool>,
    watcher_interval: Arc<std::sync::atomic::AtomicU64>,
    watcher_notify: Arc<tokio::sync::Notify>,
    cached_scan: tokio::sync::RwLock<Option<(SystemTime, serde_json::Value)>>,
}

impl PluginEngine {
    /// Returns a cached system scan if it is less than 5 seconds old (preventing startup scan bursts
    /// when multiple buttons connect simultaneously), or performs a fresh scan when expired or forced.
    async fn get_scan(&self, force: bool) -> serde_json::Value {
        if !force {
            let guard = self.cached_scan.read().await;
            if let Some((ts, val)) = guard.as_ref() {
                if ts.elapsed().unwrap_or(Duration::from_secs(999)) < Duration::from_secs(5) {
                    return val.clone();
                }
            }
        }
        self.add_activity("SCAN", "Running system permissions & dependency scan.");
        let fresh = perform_scan().await;
        let mut guard = self.cached_scan.write().await;
        *guard = Some((SystemTime::now(), fresh.clone()));
        fresh
    }
    fn add_activity(&self, cat: &str, msg: &str) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let formatted = format!("[{}] [INFO] [{}] {}", now, cat, msg);
        
        // Log to UI Activity Trace
        let mut list = self.global_activity.entry("logs".into()).or_insert(Vec::new());
        list.push(formatted.clone());
        if list.len() > 30 { list.remove(0); }
        
        // Log to main plugin.log file
        log_to_file(&format!("[{}] {}", cat, msg), "INFO");
    }

    fn auto_detect_actionmaps(&self) -> Option<String> {
        self.add_activity("SCAN", "Automatic file search initiated.");
        let rel_xml = "drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/Profiles/default/actionmaps.xml";
        let mut paths: Vec<String> = Vec::new();

        // Check configured SC install root first if already set
        if let Some(root) = self.sc_root.get("root") {
            let r = root.value();
            if !r.is_empty() {
                paths.push(format!("{}/{}", r.trim_end_matches('/'), rel_xml));
            }
        }

        // Check common portable Linux Wine / LUG Helper / Lutris install locations
        if let Some(home) = dirs::home_dir() {
            let h = home.to_string_lossy();
            paths.push(format!("{}/.wine/{}", h, rel_xml));
            paths.push(format!("{}/Games/star-citizen/{}", h, rel_xml));
            paths.push(format!("{}/Games/star-citizen/star-citizen/{}", h, rel_xml));
        }

        for p in paths {
            self.add_activity("SCAN", &format!("Checking location: {}", p));
            if std::path::Path::new(&p).exists() {
                self.add_activity("SCAN", &format!("Found mapping file at {}", p));
                return Some(p);
            }
        }
        self.add_activity("SCAN", "Auto-detect found no files. Set Install Root in Global Settings.");
        None
    }

    fn new() -> Self {
        log_to_file("Plugin Engine initializing (v1.0.0)...", "INFO");
        let resolved = Arc::new(DashMap::new());
        let defaults = get_sc_defaults();
        for r in defaults.iter() { resolved.insert(r.key().clone(), r.value().clone()); }
        let activity = Arc::new(DashMap::new());
        activity.insert("logs".into(), Vec::new());

        let mut cached_path = load_path_from_cache();
        let cached_root = load_root_from_cache();
        
        let engine = Self {
            worker: Arc::new(InputWorker::new(resolved.clone())),
            actionmaps_path: DashMap::new(),
            sc_root: DashMap::new(),
            resolved_binds: resolved,
            default_binds: defaults,
            last_press: DashMap::new(),
            citizen_ids: DashMap::new(),
            custom_ids: DashMap::new(),
            group_ids: DashMap::new(),
            task_kill_ids: DashMap::new(),
            start_game_ids: DashMap::new(),
            stats_ids: DashMap::new(),
            avol_ids: DashMap::new(),
            swd_ids: DashMap::new(),
            toggle_states: DashMap::new(),
            cached_nickname: Arc::new(DashMap::new()),
            last_net_bytes: Arc::new(DashMap::new()),
            global_activity: activity,
            mapping_active: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            watcher_interval: Arc::new(std::sync::atomic::AtomicU64::new(30)),
            watcher_notify: Arc::new(tokio::sync::Notify::new()),
            cached_scan: tokio::sync::RwLock::new(None),
        };

        if !cached_root.is_empty() {
            engine.sc_root.insert("root".into(), cached_root.clone());
            engine.add_activity("FILE", &format!("Loaded SC root from cache: {}", cached_root));
        }

        if cached_path.is_empty() || !std::path::Path::new(&cached_path).exists() {
            if let Some(detected) = engine.auto_detect_actionmaps() {
                cached_path = detected;
                save_path_to_cache(&cached_path);
            }
        } else {
            engine.add_activity("FILE", &format!("Loaded mapping path from cache: {}", cached_path));
        }

        if !cached_path.is_empty() {
            engine.actionmaps_path.insert("path".into(), cached_path);
            engine.reload_binds(true);
        }
        engine
    }
    
    fn reload_binds(&self, is_startup: bool) {
        if let Some(p) = self.actionmaps_path.get("path") {
            let path = p.value();
            let overrides = parse_actionmaps(path);
            let mut new_binds = Vec::new();
            
            // Compare with current resolved binds to find new changes
            for r in overrides.iter() {
                let id = r.key();
                let key = r.value();
                if self.resolved_binds.get(id).map(|r| r.value() != key).unwrap_or(true) {
                    new_binds.push(format!("{} -> {}", id, key));
                }
            }

            if is_startup {
                self.add_activity("FILE", &format!("Mapping file location: {}", path));
            } else if !new_binds.is_empty() {
                self.add_activity("WATCHER", &format!("Detected {} updates in {}: {}", new_binds.len(), path, new_binds.join(", ")));
                self.add_activity("FILE", &format!("Mapping file location: {}", path));
            }

            if is_startup || !new_binds.is_empty() {
                self.resolved_binds.clear();
                for r in self.default_binds.iter() { self.resolved_binds.insert(r.key().clone(), r.value().clone()); }
                for r in overrides.iter() { self.resolved_binds.insert(r.key().clone(), r.value().clone()); }
            }
            
            if !overrides.is_empty() {
                self.mapping_active.store(true, std::sync::atomic::Ordering::SeqCst);
            } else {
                self.mapping_active.store(false, std::sync::atomic::Ordering::SeqCst);
            }
        }
    }    fn assign_id(&self, instance_id: &str, prefix: &str, map: &DashMap<String, String>) -> String {
        if let Some(id) = map.get(instance_id) { return id.value().clone(); }
        let mut idx = 0; loop { let candidate = format!("{}-{:02}", prefix, idx); let mut found = false; for r in map.iter() { if r.value() == &candidate { found = true; break; } } if !found { map.insert(instance_id.to_string(), candidate.clone()); return candidate; } idx += 1; }
    }
    fn should_debounce(&self, button_id: &String) -> bool { let now = SystemTime::now(); if let Some(last) = self.last_press.get(button_id) { if now.duration_since(*last).unwrap_or(Duration::from_secs(0)) < Duration::from_millis(150) { return true; } } self.last_press.insert(button_id.clone(), now); false }
    fn is_path_valid(&self) -> bool { 
        if self.mapping_active.load(std::sync::atomic::Ordering::SeqCst) { return true; }
        if let Some(p) = self.actionmaps_path.get("path") { 
            let path = p.value(); 
            !path.is_empty() && std::path::Path::new(path).exists() 
        } else { false } 
    }

    fn is_root_valid(&self) -> bool {
        if let Some(r) = self.sc_root.get("root") {
            let root = r.value();
            if root.is_empty() { return false; }
            
            self.add_activity("SCAN", &format!("Validating SC Root: {}", root));
            
            // Try to find the true root if they picked a subfolder
            let true_root = find_true_root(root).unwrap_or_else(|| root.clone());
            
            // Canonical check
            let launcher = format!("{}/drive_c/Program Files/Roberts Space Industries/RSI Launcher/RSI Launcher.exe", true_root);
            if std::path::Path::new(&launcher).exists() { 
                self.add_activity("SCAN", "Launcher verified in drive_c.");
                return true; 
            }

            // Case-insensitive / Fallback check
            let direct_launcher = format!("{}/RSI Launcher.exe", root);
            if std::path::Path::new(&direct_launcher).exists() {
                 self.add_activity("SCAN", "Launcher verified in direct folder.");
                 return true;
            }

            self.add_activity("SCAN", "Launcher not found in selected path.");
            false
        } else { false }
    }
    fn get_live_stats(&self) -> serde_json::Value {
        let mut stats = serde_json::json!({ "game_running": false, "nickname": "Unknown", "uptime": "--", "memory": "--", "cpu": "--", "cpu_sys_pct": 0, "cpu_threads": 1, "total_ram_gb": 0, "net_down": "0 B/s", "net_up": "0 B/s", "path_valid": self.is_path_valid(), "cpu_temp": "--", "gpu_temp": "--", "sys_temp": "--", "sys_ram_gb": "--", "internet_ping": "--", "server_ping": "--", "gpu_vram": "--", "game_io": "-- / --", "sys_io": "-- / --" });
        if let Ok(out) = std::process::Command::new("nproc").output() { if let Ok(s) = String::from_utf8(out.stdout) { if let Ok(n) = s.trim().parse::<u64>() { stats["cpu_threads"] = serde_json::json!(n); } } }
        
        // RAM metrics
        let mut total_ram_gb = 0.0_f64;
        let mut sys_ram_gb = 0.0_f64;
        if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
            let mut mem_total = 0.0_f64;
            let mut mem_avail = 0.0_f64;
            for line in meminfo.lines() {
                if line.starts_with("MemTotal:") { mem_total = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0.0) / 1024.0 / 1024.0; total_ram_gb = mem_total.round(); }
                if line.starts_with("MemAvailable:") { mem_avail = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0.0) / 1024.0 / 1024.0; }
            }
            sys_ram_gb = mem_total - mem_avail;
        }
        stats["total_ram_gb"] = serde_json::json!(total_ram_gb);
        stats["sys_ram_gb"] = serde_json::Value::String(format!("{:.1}", sys_ram_gb));

        // Temperature metrics
        let mut amdgpu_found = false;
        let mut sys_temp_found = false;
        if let Ok(out) = std::process::Command::new("sensors").output() {
            let s = String::from_utf8_lossy(&out.stdout);
            for line in s.lines() {
                if line.starts_with("Package id 0:") || line.starts_with("Tctl:") || line.starts_with("Tdie:") || line.starts_with("Core 0:") {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    for p in parts { if p.starts_with('+') && p.contains("°C") { stats["cpu_temp"] = serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C")); break; } }
                }
                if line.starts_with("gigabyte_wmi") || line.starts_with("MB Temperature") || line.starts_with("acpitz") || line.starts_with("nct6775") || line.starts_with("asus") { sys_temp_found = true; }
                if sys_temp_found && (line.starts_with("temp1:") || line.starts_with("SYSTIN:") || line.starts_with("System:")) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    for p in parts { if p.starts_with('+') && p.contains("°C") { stats["sys_temp"] = serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C")); sys_temp_found = false; break; } }
                }
                if line.starts_with("amdgpu") { amdgpu_found = true; }
                if amdgpu_found && (line.starts_with("edge:") || line.starts_with("junction:") || line.starts_with("temp1:")) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    for p in parts { if p.starts_with('+') && p.contains("°C") { stats["gpu_temp"] = serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C")); amdgpu_found = false; break; } }
                }
            }
        }
        
        // NVIDIA GPU (Overrides AMD if present)
        if let Ok(out) = std::process::Command::new("nvidia-smi").arg("--query-gpu=temperature.gpu,memory.used,memory.total").arg("--format=csv,noheader,nounits").output() {
            let temp = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !temp.is_empty() && !temp.contains("failed") && !temp.contains("command not found") { 
                let parts: Vec<&str> = temp.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 3 {
                    stats["gpu_temp"] = serde_json::Value::String(format!("{}C", parts[0]));
                    if let (Ok(used), Ok(total)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>()) {
                        stats["gpu_vram"] = serde_json::Value::String(format!("{:.1} / {:.1} GB", used / 1024.0, total / 1024.0));
                    }
                }
            }
        }
        
        // Ping
        if let Ok(po) = std::process::Command::new("ping").arg("-c").arg("1").arg("-W").arg("1").arg("1.1.1.1").output() {
            let ps = String::from_utf8_lossy(&po.stdout);
            if let Some(idx) = ps.find("time=") {
                if let Some(end) = ps[idx..].find(" ms") {
                    stats["internet_ping"] = serde_json::Value::String(format!("{}ms", &ps[idx+5..idx+end]));
                }
            }
        }
        
        // Disk IO (Overall Drive)
        if let Ok(diskstats) = std::fs::read_to_string("/proc/diskstats") {
            let mut s_r = 0u64; let mut s_w = 0u64;
            for line in diskstats.lines() {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 14 {
                    let name = parts[2];
                    // Aggregate all primary block devices (sd* and nvme*)
                    if (name.starts_with("sd") && name.len() == 3) || (name.starts_with("nvme") && name.len() == 7 && name.ends_with("n1")) { 
                        s_r += parts[5].parse::<u64>().unwrap_or(0); 
                        s_w += parts[9].parse::<u64>().unwrap_or(0); 
                    }
                }
            }
            let now = SystemTime::now();
            if let Some(mut last) = self.last_net_bytes.get_mut("sys_disk_io") {
                let (l_r, l_w, l_time) = *last;
                let dur = now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
                *last = (s_r, s_w, now);
                if dur > 0.0 {
                    let r_spd = (s_r.saturating_sub(l_r)) as f64 * 512.0 / dur;
                    let w_spd = (s_w.saturating_sub(l_w)) as f64 * 512.0 / dur;
                    stats["sys_io"] = serde_json::Value::String(format!("{} / {}", format_bytes(r_spd), format_bytes(w_spd)));
                }
            } else {
                self.last_net_bytes.insert("sys_disk_io".to_string(), (s_r, s_w, now));
            }
        }
        
        // Global CPU Load
        if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
            if let Some(line) = stat.lines().next() {
                if line.starts_with("cpu ") {
                    let parts: Vec<u64> = line.split_whitespace().skip(1).filter_map(|s| s.parse().ok()).collect();
                    if parts.len() >= 4 {
                        let idle = parts[3] + *parts.get(4).unwrap_or(&0);
                        let total: u64 = parts.iter().sum();
                        
                        if let Some(mut last) = self.last_net_bytes.get_mut("cpu_stat") {
                            let (l_total, l_idle, _) = *last;
                            *last = (total, idle, SystemTime::now());
                            let total_diff = total.saturating_sub(l_total) as f64;
                            let idle_diff = idle.saturating_sub(l_idle) as f64;
                            if total_diff > 0.0 {
                                let cpu_usage = 100.0 * (1.0 - (idle_diff / total_diff));
                                stats["cpu_sys_pct"] = serde_json::json!(cpu_usage.round() as u64);
                            }
                        } else {
                            self.last_net_bytes.insert("cpu_stat".to_string(), (total, idle, SystemTime::now()));
                        }
                    }
                }
            }
        }

        let pid_output = std::process::Command::new("pgrep").arg("-f").arg("StarCitizen.exe").output();
        if let Ok(o) = pid_output {
            let pid_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !pid_str.is_empty() {
                let first_pid = pid_str.lines().next().unwrap_or("").trim();
                if !first_pid.is_empty() {
                    stats["game_running"] = serde_json::json!(true);
                    
                    // Game Process Specific IO
                    if let Ok(io_txt) = std::fs::read_to_string(format!("/proc/{}/io", first_pid)) {
                        let mut g_r = 0u64; let mut g_w = 0u64;
                        for line in io_txt.lines() {
                            if line.starts_with("read_bytes:") { g_r = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0); }
                            if line.starts_with("write_bytes:") { g_w = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0); }
                        }
                        let now = SystemTime::now();
                        if let Some(mut last) = self.last_net_bytes.get_mut("sc_process_io") {
                            let (l_r, l_w, l_time) = *last;
                            let dur = now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
                            *last = (g_r, g_w, now);
                            if dur > 0.0 {
                                let r_spd = (g_r.saturating_sub(l_r)) as f64 / dur;
                                let w_spd = (g_w.saturating_sub(l_w)) as f64 / dur;
                                stats["game_io"] = serde_json::Value::String(format!("{} / {}", format_bytes(r_spd), format_bytes(w_spd)));
                            }
                        } else {
                            self.last_net_bytes.insert("sc_process_io".to_string(), (g_r, g_w, now));
                        }
                    }
                    let ps_o = std::process::Command::new("ps").arg("-p").arg(first_pid).arg("-o").arg("rss,etime,%cpu").arg("--no-headers").output();
                    if let Ok(po) = ps_o {
                        let txt = String::from_utf8_lossy(&po.stdout).trim().to_string();
                        let pts: Vec<&str> = txt.split_whitespace().collect();
                        if pts.len() >= 3 {
                            if let Ok(kb) = pts[0].parse::<u64>() { stats["memory"] = serde_json::Value::String(format!("{:.1}", kb as f64 / 1024.0 / 1024.0)); }
                            stats["uptime"] = serde_json::Value::String(pts[1].to_string());
                            let cpu_raw = pts[2].parse::<f64>().unwrap_or(0.0);
                            let threads = stats["cpu_threads"].as_u64().unwrap_or(1).max(1) as f64;
                            stats["cpu"] = serde_json::Value::String(format!("{:.0}%", (cpu_raw / threads).min(100.0)));
                        }
                    }
                    if let Ok(net_txt) = std::fs::read_to_string("/proc/net/dev") {
                        let mut total_rx = 0u64; let mut total_tx = 0u64;
                        for line in net_txt.lines().skip(2) {
                            let parts: Vec<&str> = line.split_whitespace().collect();
                            if parts.len() > 9 { total_rx += parts[1].parse::<u64>().unwrap_or(0); total_tx += parts[9].parse::<u64>().unwrap_or(0); }
                        }
                        let now = SystemTime::now();
                        if let Some(mut last) = self.last_net_bytes.get_mut("sys") {
                            let (l_rx, l_tx, l_time) = *last;
                            let dur = now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
                            if dur > 0.0 { let rx_speed = (total_rx.saturating_sub(l_rx)) as f64 / dur; let tx_speed = (total_tx.saturating_sub(l_tx)) as f64 / dur; stats["net_down"] = serde_json::Value::String(format_bytes(rx_speed)); stats["net_up"] = serde_json::Value::String(format_bytes(tx_speed)); }
                            *last = (total_rx, total_tx, now);
                        } else { self.last_net_bytes.insert("sys".into(), (total_rx, total_tx, now)); }
                    }
                    if let Ok(o) = std::process::Command::new("ss").arg("-tunp").output() {
                        let s = String::from_utf8_lossy(&o.stdout);
                        for line in s.lines() {
                            if line.contains(first_pid) && line.contains("ESTAB") {
                                let parts: Vec<&str> = line.split_whitespace().collect();
                                if parts.len() > 5 {
                                    let mut remote_ip = parts[5].split(':').next().unwrap_or("");
                                    
                                    // Handle IPv6 mapped addresses like [::ffff:34.182.171.49]:443
                                    if remote_ip.starts_with("[::ffff:") {
                                        remote_ip = remote_ip.trim_start_matches("[::ffff:").trim_end_matches(']');
                                    } else if remote_ip.starts_with('[') {
                                        remote_ip = remote_ip.trim_start_matches('[').trim_end_matches(']');
                                    }

                                    // Skip local IPs
                                    if remote_ip != "127.0.0.1" && !remote_ip.starts_with("192.168") && !remote_ip.starts_with("10.") && remote_ip.len() > 3 {
                                        if let Ok(po) = std::process::Command::new("ping").arg("-c").arg("1").arg("-W").arg("1").arg(remote_ip).output() {
                                            let ps = String::from_utf8_lossy(&po.stdout);
                                            if let Some(idx) = ps.find("time=") {
                                                if let Some(end) = ps[idx..].find(" ms") {
                                                    stats["server_ping"] = serde_json::Value::String(format!("{}ms", &ps[idx+5..idx+end]));
                                                    break;
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(p) = self.actionmaps_path.get("path") {
            let mut log_path = std::path::PathBuf::from(p.value()); if log_path.is_file() { for _ in 0..6 { log_path.pop(); } } log_path.push("Game.log");
            if log_path.exists() {
                if let Some(n) = self.cached_nickname.get("name") { stats["nickname"] = serde_json::Value::String(n.value().clone()); }
                if let Ok(mut file) = std::fs::File::open(&log_path) {
                    use std::io::Seek; let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                    if stats["nickname"] == "Unknown" {
                        let to_read = 1024 * 1024; let start = if len > to_read { len - to_read } else { 0 }; let _ = file.seek(std::io::SeekFrom::Start(start));
                        let mut buf = Vec::new(); if file.read_to_end(&mut buf).is_ok() { let content = String::from_utf8_lossy(&buf); if let Some(pos) = content.rfind("nickname=\"") { let sub = &content[pos + 10..]; if let Some(end) = sub.find('\"') { let name = sub[..end].to_string(); self.cached_nickname.insert("name".into(), name.clone()); stats["nickname"] = serde_json::Value::String(name); } } }
                    }
                }
            }
        }
        stats
    }
}

// ARCHITECTURE NOTE: JSON Override Mechanism for Buggy set_image(None)
// The OpenDeck software has a known bug where `set_image(None)` or `set_image("")` fails to restore 
// the default icon specified in `manifest.json`. To bypass this, we manually map UUIDs to their 
// default PNG files and load them directly when an image override is cleared.
fn get_default_icon_for_action(uuid: &str) -> String {
    log_to_file(&format!("Image manually restored/fallback triggered for action UUID: {}", uuid), "INFO");
    let rel_path = match uuid {
        "com.linuxcitizen.starcitizen.StartGame" => "Default_Icons/Penguin_Start_Star_Citizen.png",
        "com.linuxcitizen.starcitizen.CustomKey" => "Default_Icons/Penguin_Custom_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CitizenKey" => "Default_Icons/Penguin_Citizen_Key_Bind.png",
        "com.linuxcitizen.starcitizen.CustomGroupBind" => "Default_Icons/Penguin_Custom_Group_Bind.png",
        "com.linuxcitizen.starcitizen.TaskKill" => "Default_Icons/Penguin_Task_Kill.png",
        "com.linuxcitizen.starcitizen.ScrollWheelDial" => "Default_Icons/Penguin_Scroll_Wheel_Dial.png",
        _ => return "".to_string()
    };

    let full_path = get_plugin_dir().join(rel_path);
    if let Ok(bytes) = std::fs::read(&full_path) {
        use base64::{Engine as _, engine::general_purpose};
        format!("data:image/png;base64,{}", general_purpose::STANDARD.encode(bytes))
    } else {
        "".to_string()
    }
}

// -----------------------------------------------------------------------------------------
// INPUT WORKER
// -----------------------------------------------------------------------------------------

struct InputWorker { tx: mpsc::UnboundedSender<WorkJob> }
impl InputWorker {
    fn new(resolved_binds: Arc<DashMap<String, String>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<WorkJob>();
        thread::spawn(move || {
            log_to_file("Uinput Device Initializing...", "INFO");
            let mut device = match VirtualDevice::default() { Ok(d) => d, Err(e) => { log_to_file(&format!("UINPUT ERROR: {}", e), "ERROR"); return; } };
            log_to_file("Uinput Device Initialized Successfully.", "INFO");
            while let Some(job) = rx.blocking_recv() {
                match job {
                    WorkJob::Single(seq) => simulate_sequence(&mut device, &seq),
                    WorkJob::RawAction(action) => {
                        match action {
                            InputAction::Key(code) => {
                                let _ = device.press(code);
                                thread::sleep(Duration::from_millis(10));
                                let _ = device.release(code);
                            },
                            InputAction::Scroll(dy) => { let _ = device.scroll_y(dy); },
                            InputAction::MouseMove(dx, dy) => {
                                let _ = device.move_mouse_x(dx);
                                let _ = device.move_mouse_y(dy);
                            }
                        }
                    },
                    WorkJob::Sequence(entries) => {
                        for (i, entry) in entries.iter().enumerate() {
                            if entry.delay > 0.0 { 
                                let ms = if entry.delay_unit == "s" { (entry.delay * 1000.0) as u64 } else { entry.delay as u64 }; 
                                if ms > 0 { 
                                    log_to_file(&format!("[MACRO] Step {}: Sleeping for {}ms (Raw: {} {})", i, ms, entry.delay, entry.delay_unit), "INFO");
                                    thread::sleep(Duration::from_millis(ms)); 
                                } 
                            } else {
                                log_to_file(&format!("[MACRO] Step {}: No delay (Raw: {} {})", i, entry.delay, entry.delay_unit), "INFO");
                            }
                            
                            let seq = match entry.entry_type { GroupEntryType::Custom => entry.key.clone(), GroupEntryType::Citizen => resolved_binds.get(&entry.action_id).map(|r| r.value().clone()).unwrap_or_default() };
                            log_to_file(&format!("[MACRO] Step {}: Simulating sequence '{}'", i, seq), "INFO");
                            simulate_sequence(&mut device, &seq); 
                        }
                    }
                }
            }
        });
        Self { tx }
    }
}

fn simulate_sequence(device: &mut VirtualDevice, sequence: &str) {
    if sequence.is_empty() { return; }
    let mut pressed_keys = Vec::new(); 
    let parts = split_key_sequence(sequence);
    
    for (i, part) in parts.iter().enumerate() { 
        if let Some(action) = map_label_to_info(part) { 
            match action {
                InputAction::Key(code) => {
                    let _ = device.press(code);
                    pressed_keys.push(code);
                }
                InputAction::Scroll(y) => {
                    let _ = device.scroll_y(y);
                }
                InputAction::MouseMove(x, y) => {
                    let _ = device.move_mouse_x(x);
                    let _ = device.move_mouse_y(y);
                }
            }
            if i < parts.len() - 1 {
                thread::sleep(Duration::from_millis(15)); // Inter-key delay for modifiers
            }
        } 
    }
    let _ = device.synchronize(); thread::sleep(Duration::from_millis(50));
    
    for code in pressed_keys.into_iter().rev() { 
        let _ = device.release(code); 
        thread::sleep(Duration::from_millis(5)); // Slight release delay
    }
    let _ = device.synchronize();
}

async fn common_events(i: &Instance, p: &serde_json::Value, e: &Arc<PluginEngine>) -> OpenActionResult<()> {
    if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
        if event == "logMessage" {
            if let Some(msg) = p.get("payload").and_then(|v| v.get("message")).and_then(|v| v.as_str()) {
                log_to_file(msg, "UI");
            }
            return Ok(());
        }
        match event {
            "didReceiveSettings" => {
                let settings = p.get("payload").and_then(|v| v.get("settings"));
                if let Some(s) = settings {
                    if let Ok(cs) = serde_json::from_value::<CitizenKeySettings>(s.clone()) {
                        let _ = e.citizen_ids.insert(cs.instance_id.clone(), cs.identifier.clone());
                        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"didReceiveSettings","payload":{"settings":s}})).await;
                    }
                }
            }
            "requestGlobalActivity" => {
                let logs = e.global_activity.get("logs").map(|r| r.value().clone()).unwrap_or_default();
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateGlobalActivity","payload":{"logs":logs}})).await;
            }
            "requestAllResolvedBinds" => { 
                let mut map = serde_json::Map::new(); 
                for r in e.resolved_binds.iter() { 
                    map.insert(r.key().clone(), serde_json::Value::String(r.value().clone())); 
                } 
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateAllResolvedBinds","payload":{"binds":map}})).await; 
            }
            "requestLogs" => {
                let log_path = get_log_path();
                let log_size = if let Ok(meta) = std::fs::metadata(&log_path) {
                    let b = meta.len() as f64;
                    if b < 1024.0 { format!("{:.2} B", b) }
                    else if b < 1_048_576.0 { format!("{:.2} KB", b / 1024.0) }
                    else { format!("{:.2} MB", b / 1_048_576.0) }
                } else {
                    "0.00 B".to_string()
                };
                let out = Command::new("tail").arg("-n").arg("2000").arg(&log_path).output().await;
                let logs = match out {
                    Ok(o) => {
                        if o.status.success() {
                            String::from_utf8_lossy(&o.stdout).into_owned()
                        } else {
                            format!("tail failed: {}", String::from_utf8_lossy(&o.stderr))
                        }
                    },
                    Err(e) => format!("Command spawn error: {}", e),
                };
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"sendLogsToUI","payload":{"logs":logs,"size":log_size}})).await;
            }
            "deleteLog" => {
                let log_path = get_log_path();
                let _ = std::fs::remove_file(&log_path);
                let _ = std::fs::File::create(&log_path);
                e.add_activity("FILE", "Plugin log cleared and remade by user.");
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"sendLogsToUI","payload":{"logs":"","size":"0.00 B"}})).await;
            }
            "requestReloadBinds" => {
                e.reload_binds(false);
                let mut map = serde_json::Map::new();
                for r in e.resolved_binds.iter() {
                    map.insert(r.key().clone(), serde_json::Value::String(r.value().clone()));
                }
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateAllResolvedBinds","payload":{"binds":map}})).await;
            }
            "requestPermissionsStatus" => {
                let force = p.get("payload").and_then(|v| v.get("force")).and_then(|v| v.as_bool()).unwrap_or(false);
                let s = e.get_scan(force).await;
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updatePermissionsUI","payload":s["permissions"]})).await;
            }
            "requestPermissionsDetails" => {
                let target = p.get("payload").and_then(|v| v.get("target")).and_then(|v| v.as_str()).unwrap_or("");
                let (output, explanation, found) = match target {
                    "uinput_mod" => {
                        let out = Command::new("ls").arg("/dev/uinput").output().await;
                        let out_str = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        let found = out_str.contains("/dev/uinput");
                        let exp = if found { "/dev/uinput found. Module is loaded." } else { "/dev/uinput not found. Run modprobe command." };
                        (out_str, exp, found)
                    },
                    "input_group" => {
                        let out = Command::new("groups").output().await;
                        let out_str = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        let found = out_str.contains("input");
                        let exp = if found { "User is in the 'input' group." } else { "User is missing from 'input' group. Run usermod command." };
                        (out_str, exp, found)
                    },
                    "udev_rules" => {
                        let out = Command::new("ls").arg("-l").arg("/etc/udev/rules.d/99-uinput.rules").output().await;
                        let mut out_str = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        if out_str.is_empty() {
                            out_str = "ls: cannot access '/etc/udev/rules.d/99-uinput.rules': No such file or directory".to_string();
                        }
                        let found = out_str.contains("99-uinput.rules");
                        let exp = if found { "udev rules file found. Permissions will persist." } else { "udev rules missing. Device permissions will reset on reboot." };
                        (out_str, exp, found)
                    },
                    "executable" => {
                        if let Ok(exe) = std::env::current_exe() {
                            if let Ok(meta) = std::fs::metadata(&exe) {
                                use std::os::unix::fs::PermissionsExt;
                                let mode = meta.permissions().mode();
                                let out_str = format!("Permissions: {:o}", mode);
                                let found = mode & 0o111 != 0;
                                let exp = if found { "Plugin binary is marked as executable." } else { "Plugin binary is not executable. Run chmod command." };
                                (out_str, exp, found)
                            } else {
                                ("".to_string(), "Could not read file metadata.", false)
                            }
                        } else {
                            ("".to_string(), "Could not determine plugin path.", false)
                        }
                    },
                    _ => {
                        ("".to_string(), "Unknown target.", false)
                    }
                };
                e.add_activity("PERM", &format!("Check {}: {}", target, output));
                e.add_activity("PERM", explanation);
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "permissionsDetailsResult",
                    "payload": {
                        "target": target,
                        "output": output,
                        "explanation": explanation,
                        "found": found
                    }
                })).await;
            }            "requestDependencyStatus" => {
                let force = p.get("payload").and_then(|v| v.get("force")).and_then(|v| v.as_bool()).unwrap_or(false);
                let s = e.get_scan(force).await;
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateDependencyStatus","payload":s["dependencies"]})).await;
            }
            "requestDependencyDetails" => {
                let target = p.get("payload").and_then(|v| v.get("target")).and_then(|v| v.as_str()).unwrap_or("");
                let (output, explanation, found) = match target {
                    "kdialog" => {
                        let k_out = Command::new("which").arg("kdialog").output().await;
                        let z_out = Command::new("which").arg("zenity").output().await;
                        let k_str = k_out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        let z_str = z_out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        let out_str = if !k_str.is_empty() { k_str } else { z_str };
                        let found = !out_str.is_empty();
                        let exp = if found { "File dialog tool found. The plugin can open file/folder pickers." } else { "Neither kdialog nor zenity found. Install one via your distro's package manager." };
                        (out_str, exp, found)
                    },
                    "imagemagick" => {
                        let out = Command::new("which").arg("convert").output().await;
                        let out_str = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        let found = !out_str.is_empty();
                        let exp = if found { "ImageMagick found. Icon resizing and processing is enabled." } else { "ImageMagick not found. Install 'imagemagick' via your distro's package manager." };
                        (out_str, exp, found)
                    },
                    "uinput" => {
                        let out = Command::new("ls").arg("-l").arg("/dev/uinput").output().await;
                        let mut out_str = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
                        if out_str.is_empty() {
                            out_str = "ls: cannot access '/dev/uinput': No such file or directory".to_string();
                        }
                        let found = out_str.contains("/dev/uinput");
                        let exp = if found { "/dev/uinput exists. Keyboard driver is active and ready to simulate keys." } else { "/dev/uinput missing. The plugin cannot type. Verify module loading." };
                        (out_str, exp, found)
                    },
                    _ => {
                        ("".to_string(), "Unknown target.", false)
                    }
                };
                e.add_activity("DEPS", &format!("Check {}: {}", target, output));
                e.add_activity("DEPS", explanation);
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "dependencyDetailsResult",
                    "payload": {
                        "target": target,
                        "output": output,
                        "explanation": explanation,
                        "found": found
                    }
                })).await;
            }
            "requestPathStatus" => {
                let valid = e.is_path_valid();
                let root_valid = e.is_root_valid();
                let path = e.actionmaps_path.get("path").map(|r| r.value().clone()).unwrap_or_default();
                let root = e.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                let wine_bin = resolve_wine_command(&root);
                if valid && p.get("payload").and_then(|v| v.get("manual")).and_then(|v| v.as_bool()).unwrap_or(false) {
                    e.add_activity("FILE", &format!("Path validated: {}", path));
                }
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updatePathStatus","payload":{"valid":valid, "root_valid": root_valid, "path": path, "root": root, "wine_bin": wine_bin}})).await;
            }
            "openFilePicker" => {
                e.add_activity("FILE", "Opening system file picker...");
                let picker = if Command::new("which").arg("kdialog").output().await.map(|o| o.status.success()).unwrap_or(false) { 
                    Some(Command::new("kdialog").arg("--getopenfilename").arg(".").arg("actionmaps.xml").output().await) 
                } else if Command::new("which").arg("zenity").output().await.map(|o| o.status.success()).unwrap_or(false) { 
                    Some(Command::new("zenity").arg("--file-selection").arg("--title=Select actionmaps.xml").output().await) 
                } else { None };
                if let Some(Ok(out)) = picker { 
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string(); 
                    if !path.is_empty() { 
                        let _ = i.send_to_property_inspector(&serde_json::json!({"event": "filePickerResult", "payload": { "path": path }})).await; 
                    } 
                }
            }
            "openFolderPicker" => {
                e.add_activity("FILE", "Opening system folder picker...");
                let picker = if Command::new("which").arg("kdialog").output().await.map(|o| o.status.success()).unwrap_or(false) { 
                    Some(Command::new("kdialog").arg("--getexistingdirectory").arg(".").output().await) 
                } else if Command::new("which").arg("zenity").output().await.map(|o| o.status.success()).unwrap_or(false) { 
                    Some(Command::new("zenity").arg("--file-selection").arg("--directory").arg("--title=Select Star Citizen Root").output().await) 
                } else { None };
                if let Some(Ok(out)) = picker { 
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string(); 
                    if !path.is_empty() { 
                        let _ = i.send_to_property_inspector(&serde_json::json!({"event": "folderPickerResult", "payload": { "path": path }})).await; 
                    } 
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub struct CitizenKeyAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for CitizenKeyAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CitizenKey";
    type Settings = CitizenKeySettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CZB", &self.engine.citizen_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } } Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.citizen_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        if let Some(seq) = self.engine.resolved_binds.get(&s.action_id) { let _ = self.engine.worker.tx.send(WorkJob::Single(seq.value().clone())); }
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct CustomKeyAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for CustomKeyAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CustomKey";
    type Settings = CustomKeySettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CKB", &self.engine.custom_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; 
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.custom_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let _ = self.engine.worker.tx.send(WorkJob::Single(s.key.clone())); Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct GroupAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for GroupAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CustomGroupBind";
    type Settings = GroupSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CGB", &self.engine.group_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } } Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.group_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let _ = self.engine.worker.tx.send(WorkJob::Sequence(s.entries.clone())); Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct TaskKillAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for TaskKillAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.TaskKill";
    type Settings = TaskKillSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "FKG", &self.engine.task_kill_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } } Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.task_kill_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let _ = std::process::Command::new("pkill").arg("-9").arg("StarCitizen.exe").spawn(); Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { 
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestGameStatus" {
                let running = std::process::Command::new("pgrep").arg("-x").arg("StarCitizen.exe").output().map(|o| o.status.success()).unwrap_or(false);
                let os = detect_linux_distro();
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "updateGameStatus",
                    "payload": { "running": running }
                })).await;
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "updateSystemOS",
                    "payload": { "os": os }
                })).await;
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await 
    }
}

pub struct StatisticsAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for StatisticsAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.Statistics";
    type Settings = StatisticsSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STA", &self.engine.stats_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.display_stat.is_empty() { cur.display_stat = "None".into(); }
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let stats = self.engine.get_live_stats(); let _ = update_stat_button_ui(i, &cur, &stats).await;
        let _ = i.send_to_property_inspector(&cur).await; Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.stats_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats(); let _ = update_stat_button_ui(i, s, &stats).await;
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; } let stats = self.engine.get_live_stats(); let _ = update_stat_button_ui(i, s, &stats).await; Ok(()) }
    async fn send_to_plugin(&self, i: &Instance, s: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestLiveStats" { 
                let stats = self.engine.get_live_stats(); 
                let _ = update_stat_button_ui(i, s, &stats).await; 
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateLiveStats","payload":stats})).await; 
                return Ok(()); 
            }
        }
        common_events(i, p, &self.engine).await
    }}

async fn update_stat_button_ui(i: &Instance, s: &StatisticsSettings, stats: &serde_json::Value) -> OpenActionResult<()> {
    if s.display_stat == "None" || s.display_stat.is_empty() {
        // Clearing the image forces OpenDeck to fall back to the default icon specified in manifest.json
        let _ = i.set_image(Some("".to_string()), None).await;
        return Ok(());
    }

    let val = match s.display_stat.as_str() { 
        "Uptime" => stats["uptime"].as_str().unwrap_or("--").to_string(), 
        "AllRAM" => format!("{}/{}/{}", stats["memory"].as_str().unwrap_or("--"), stats["sys_ram_gb"].as_str().unwrap_or("--"), stats["total_ram_gb"].as_f64().unwrap_or(32.0)), 
        "CPUTemp" => stats["cpu_temp"].as_str().unwrap_or("--").to_string(), 
        "GPUTemp" => stats["gpu_temp"].as_str().unwrap_or("--").to_string(), 
        "SysTemp" => stats["sys_temp"].as_str().unwrap_or("--").to_string(), 
        "CPU" => format!("{} / {}%", stats["cpu"].as_str().unwrap_or("--"), stats["cpu_sys_pct"].as_u64().unwrap_or(0)), 
        "Network" => format!("{} / {}", stats["net_down"].as_str().unwrap_or("--"), stats["net_up"].as_str().unwrap_or("--")), 
        "InternetPing" => stats["internet_ping"].as_str().unwrap_or("--").to_string(),
        "ServerPing" => stats["server_ping"].as_str().unwrap_or("--").to_string(),
        "GPUVRAM" => stats["gpu_vram"].as_str().unwrap_or("--").to_string(),
        "GameIO" => stats["game_io"].as_str().unwrap_or("--").to_string(),
        "SysIO" => stats["sys_io"].as_str().unwrap_or("--").to_string(),
        _ => "--".to_string() 
    };
    
    // Create a clean display string for the top of the button
    let display_title = match s.display_stat.as_str() {
        "AllRAM" => "GM/SYS/TOT",
        "CPUTemp" => "CPU TEMP",
        "GPUTemp" => "GPU TEMP",
        "SysTemp" => "SYS TEMP",
        "CPU" => "CPU (GM/SYS)",
        "Network" => "NET DN / UP",
        "InternetPing" => "INT PING",
        "ServerPing" => "SRV PING",
        "GPUVRAM" => "GPU VRAM",
        "GameIO" => "SC IO (R/W)",
        "SysIO" => "SYS IO (R/W)",
        _ => s.display_stat.as_str()
    };
    
    // ARCHITECTURE NOTE: Dynamic SVG Layout Scaling Math
    // To ensure text never clips within the 144x144px SVG bounds, we use a dynamic scaling algorithm.
    // By assuming an average character width of ~0.6x the font size (for uppercase/number-heavy fonts),
    // we calculate the maximum possible font size that fits within the available horizontal space (e.g., 136px).
    let char_count = val.chars().count().max(1) as f64;
    let mut font_size = (136.0 / (char_count * 0.6)).floor() as u32;
    if font_size > 36 { font_size = 36; }
    if font_size < 11 { font_size = 11; }
    
    let title_char_count = display_title.chars().count().max(1) as f64;
    let mut title_font_size = (136.0 / (title_char_count * 0.6)).floor() as u32;
    if title_font_size > 22 { title_font_size = 22; }
    if title_font_size < 10 { title_font_size = 10; }
    
    let bg_svg = if !s.img_default.is_empty() {
        format!("<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />", s.img_default)
    } else {
        "<rect width='144' height='144' fill='#00111a' />".to_string()
    };
    
    let title_bg = if !s.img_default.is_empty() { "<rect x='0' y='32' width='144' height='26' fill='#00111a' opacity='0.85' />" } else { "" };
    let vol_bg = if !s.img_default.is_empty() { "<rect x='0' y='82' width='144' height='28' fill='#00111a' opacity='0.85' />" } else { "" };
    
    let svg = format!("<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>{} {} <text x='72' y='55' font-size='{}' fill='#62a1af' text-anchor='middle' font-weight='bold'>{}</text> {} <text x='72' y='105' font-size='{}' fill='#00f0ff' text-anchor='middle' font-weight='900'>{}</text></svg>", bg_svg, title_bg, title_font_size, display_title.to_uppercase(), vol_bg, font_size, val);
    let b64 = general_purpose::STANDARD.encode(svg); let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await; Ok(())
}

pub struct AppVolumeAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for AppVolumeAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.AppVolumeControl";
    type Settings = AppVolumeSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "AVC", &self.engine.avol_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.avol_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let _ = self.update_dial_ui(i, s).await;
        Ok(())
    }
    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if s.application_name.is_empty() { return Ok(()); }
        let _ = crate::audio_control::toggle_app_mute(&s.application_name);
        let _ = self.update_dial_ui(i, s).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"})).await;
        Ok(())
    }

    async fn dial_rotate(&self, i: &Instance, s: &Self::Settings, delta: i16, _pressed: bool) -> OpenActionResult<()> {
        log_to_file(&format!("DIAL ROTATED! Delta: {}, App: {}", delta, s.application_name), "DEBUG");
        
        if s.application_name.is_empty() { return Ok(()); }
        
        let mut current_vol = s.default_volume;
        if let Ok(apps) = crate::audio_control::list_playing_applications() {
            for app in apps {
                if app.name.to_lowercase().contains(&s.application_name.to_lowercase()) || app.name == s.application_name {
                    current_vol = app.volume_percent; break;
                }
            }
        }
        
        let new_vol = (current_vol + (delta as f32 * 2.0)).clamp(0.0, 100.0);
        log_to_file(&format!("Calculated new volume: {}% for {}", new_vol, s.application_name), "DEBUG");
        
        let mut cur = s.clone(); cur.default_volume = new_vol; let _ = i.set_settings(&cur).await;
        let res = crate::audio_control::set_app_volume(&s.application_name, new_vol);
        log_to_file(&format!("set_app_volume result: {:?}", res), "DEBUG");
        
        let _ = self.update_dial_ui(i, &cur).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"})).await;
        Ok(())
    }
    
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let _ = self.update_dial_ui(i, s).await;
        Ok(())
    }
    
    async fn send_to_plugin(&self, i: &Instance, _s: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestPlayingApplications" { if let Ok(apps) = list_playing_applications() { let _ = i.send_to_property_inspector(&serde_json::json!({"event":"playingApplications","payload":{"applications":apps}})).await; return Ok(()); } }
            if event == "setAppVolume" {
                if let (Some(app), Some(vol)) = (p.get("app").and_then(|v| v.as_str()), p.get("vol").and_then(|v| v.as_f64())) {
                    let _ = set_app_volume(app, vol as f32);
                }
                return Ok(());
            }
            if event != "logMessage" { log_to_file(&format!("Received event on AppVolume action: {}", event), "INFO"); }
        }
        common_events(i, p, &self.engine).await
    }
}

impl AppVolumeAction {
    async fn update_dial_ui(&self, i: &Instance, s: &AppVolumeSettings) -> OpenActionResult<()> {
        if s.application_name.is_empty() {
            let _ = i.set_image(Some("".to_string()), None).await;
            return Ok(());
        }
        
        let mut current_vol = s.default_volume;
        let mut icon_data = "🔈".to_string();
        if s.application_name.to_lowercase().contains("a50") || s.application_name.to_lowercase().contains("headset") || s.application_name.to_lowercase().contains("headphones") {
            icon_data = "🎧".to_string();
        } else if s.application_name.contains("Master Volume") {
            icon_data = "🔊".to_string();
        }
        let mut is_emoji = true;
        let mut is_muted = false;
        
        if let Ok(apps) = crate::audio_control::list_playing_applications() {
            for app in apps {
                if app.name.to_lowercase().contains(&s.application_name.to_lowercase()) || app.name == s.application_name {
                    current_vol = app.volume_percent;
                    is_muted = app.is_muted;
                    if let Some(uri) = app.icon_uri {
                        icon_data = uri;
                        if icon_data.starts_with("data:image") { is_emoji = false; }
                    }
                    break;
                }
            }
        }
        
        let display_name = if s.application_name.len() > 14 { &s.application_name[..14] } else { &s.application_name };
        
        // Dynamically scale title font
        let title_char_count = display_name.chars().count().max(1) as f64;
        let mut title_font_size = (140.0 / (title_char_count * 0.55)).floor() as u32;
        if title_font_size > 28 { title_font_size = 28; }
        if title_font_size < 12 { title_font_size = 12; }

        let title_bg = if s.show_title { "<rect x='0' y='0' width='144' height='46' fill='#00111a' opacity='0.85' />" } else { "" };
        let title_svg = if s.show_title {
            format!("<text x='72' y='32' font-size='{}' fill='#e0f8ff' font-weight='bold' font-family='sans-serif' text-anchor='middle'>{}</text>", title_font_size, display_name.to_uppercase())
        } else { "".to_string() };
        
        // Dynamically scale volume font
        let vol_str = format!("{:.0}%", current_vol);
        let vol_char_count = vol_str.chars().count().max(1) as f64;
        let mut vol_font_size = (140.0 / (vol_char_count * 0.55)).floor() as u32;
        if vol_font_size > 42 { vol_font_size = 42; }
        if vol_font_size < 16 { vol_font_size = 16; }

        let vol_bg = if s.show_vol { "<rect x='0' y='98' width='144' height='46' fill='#00111a' opacity='0.85' />" } else { "" };
        let vol_svg = if s.show_vol {
            let vol_color = if is_muted { "#ff3c3c" } else { "#00f0ff" };
            format!("<text x='72' y='134' font-size='{}' fill='{}' font-weight='900' font-family='sans-serif' text-anchor='middle'>{}</text>", vol_font_size, vol_color, vol_str)
        } else { "".to_string() };
        
        let icon_svg = if is_emoji {
            format!("<text x='72' y='72' font-size='100' text-anchor='middle' dominant-baseline='central'>{}</text>", icon_data)
        } else {
            let opacity = if is_muted { "0.3" } else { "1.0" };
            format!("<image x='8' y='8' width='128' height='128' href='{}' opacity='{}' preserveAspectRatio='xMidYMid meet' />", icon_data, opacity)
        };

        let mute_overlay = if is_muted {
            "<text x='72' y='74' font-size='110' fill='#ff3c3c' font-weight='bold' font-family='sans-serif' text-anchor='middle' dominant-baseline='central'>X</text>"
        } else { "" };

        let bg_svg = if is_muted && !s.img_toggle.is_empty() {
            format!("<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />", s.img_toggle)
        } else if !s.img_default.is_empty() {
            format!("<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />", s.img_default)
        } else {
            "<rect width='144' height='144' fill='#000a0f' />".to_string()
        };

        let svg = format!(
            "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>
                {}
                {}
                {}
                {}
                {}
                {}
                {}
            </svg>",
            bg_svg,
            icon_svg,
            mute_overlay,
            title_bg,
            title_svg,
            vol_bg,
            vol_svg
        );
        
        use base64::{Engine as _, engine::general_purpose};
        let b64 = general_purpose::STANDARD.encode(svg);
        let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await;
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct ScrollWheelSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub sensitivity: i32,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

pub struct ScrollWheelAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for ScrollWheelAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.ScrollWheelDial";
    type Settings = ScrollWheelSettings;
    
    async fn dial_rotate(&self, _i: &Instance, s: &Self::Settings, delta: i16, _pressed: bool) -> OpenActionResult<()> {
        let sens = if s.sensitivity == 0 { 1 } else { s.sensitivity };
        log_to_file(&format!("SCROLL DIAL ROTATED! Delta: {}, Sens: {}", delta, sens), "DEBUG");
        
        let amount = delta as i32 * 120 * sens;
        let _ = self.engine.worker.tx.send(WorkJob::RawAction(InputAction::Scroll(amount)));
        Ok(())
    }
    
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "SWD", &self.engine.swd_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await;
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } } Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.swd_ids.remove(&i.instance_id); Ok(())
    }
    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        Ok(())
    }
    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct StartGameSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

pub struct StartGameAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for StartGameAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.StartGame";
    type Settings = StartGameSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STR", &self.engine.start_game_ids);
        let mut cur = s.clone(); cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&cur).await; if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } } Ok(())
    }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        if !s.img_default.is_empty() { let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await; } else { let def = get_default_icon_for_action(Self::UUID); if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; } }
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.start_game_ids.remove(&i.instance_id); Ok(())
    }
    
    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let mut t = self.engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !s.img_toggle.is_empty() { *t = !*t; }
        if *t && !s.img_toggle.is_empty() {
            let _ = i.set_image(Some(s.img_toggle.clone()), Some(0)).await;
        } else if !s.img_default.is_empty() {
            let _ = i.set_image(Some(s.img_default.clone()), Some(0)).await;
        } else {
            let def = get_default_icon_for_action(Self::UUID);
            if !def.is_empty() { let _ = i.set_image(Some(def), Some(0)).await; }
        }
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file("StartGameAction key_down triggered!", "INFO");
        if !s.img_pressed.is_empty() { let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await; }
        if self.engine.should_debounce(&i.instance_id) { 
            log_to_file("StartGameAction skipped due to debounce.", "WARN");
            return Ok(()); 
        }

        let root = self.engine.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
        if root.is_empty() {
            let msg = "Star Citizen Install Root is not configured. Open Settings -> Global to select it.";
            self.engine.add_activity("LAUNCH", msg);
            log_to_file(msg, "ERROR");
            return Ok(());
        }

        self.engine.add_activity("LAUNCH", "Direct RSI Launcher initialization triggered.");

        // Dynamically resolve Wine from the install's runners directory, falling back to system PATH `wine`
        let wine_bin = resolve_wine_command(&root);
        let prefix = &root;
        let launcher_exe = "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe";

        match std::process::Command::new(&wine_bin)
            .env("WINEPREFIX", prefix)
            .arg(launcher_exe)
            .spawn() 
        {
            Ok(child) => {
                let msg = format!("RSI Launcher started via {}. PID: {}", wine_bin, child.id());
                self.engine.add_activity("LAUNCH", &msg);
            },
            Err(e) => {
                let msg = format!("Direct launch failed using '{}': {}", wine_bin, e);
                self.engine.add_activity("LAUNCH", "Critical: Failed to spawn wine process.");
                log_to_file(&msg, "ERROR");
            }
        }
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { 
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestGameStatus" {
                let running = std::process::Command::new("pgrep").arg("-f").arg("StarCitizen.exe").output().map(|o| o.status.success()).unwrap_or(false);
                let os = detect_linux_distro();
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "updateGameStatus",
                    "payload": { "running": running }
                })).await;
                let _ = i.send_to_property_inspector(&serde_json::json!({
                    "event": "updateSystemOS",
                    "payload": { "os": os }
                })).await;
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await 
    }
}

pub struct GlobalHandler { engine: Arc<PluginEngine> }
#[async_trait]
impl GlobalEventHandler for GlobalHandler { 
    async fn did_receive_global_settings(&self, ev: DidReceiveGlobalSettingsEvent) -> OpenActionResult<()> {
        if let Ok(gs) = serde_json::from_value::<GlobalSettings>(ev.payload.settings) {
            if !gs.sc_root.is_empty() {
                let mut final_root = gs.sc_root.clone();
                if let Some(true_root) = find_true_root(&gs.sc_root) {
                    final_root = true_root;
                }
                
                let current_root = self.engine.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                if final_root != current_root {
                    self.engine.add_activity("CONFIG", &format!("SC Root set to: {}", final_root));
                    self.engine.sc_root.insert("root".into(), final_root.clone());
                    save_root_to_cache(&final_root);
                    
                    // Auto-derive XML from new root
                    let derived = format!("{}/drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/Profiles/default/actionmaps.xml", final_root);
                    if std::path::Path::new(&derived).exists() {
                         self.engine.add_activity("SCAN", &format!("Auto-detected XML in root: {}", derived));
                         self.engine.actionmaps_path.insert("path".into(), derived.clone());
                         save_path_to_cache(&derived);
                         self.engine.reload_binds(false);
                    }
                }
            }

            if !gs.actionmaps_path.is_empty() {
                let current_path = self.engine.actionmaps_path.get("path").map(|r| r.value().clone()).unwrap_or_default();
                if gs.actionmaps_path != current_path {
                    self.engine.add_activity("FILE", &format!("Path manually set to: {}", gs.actionmaps_path));
                    self.engine.actionmaps_path.insert("path".into(), gs.actionmaps_path.clone());
                    save_path_to_cache(&gs.actionmaps_path);
                    self.engine.reload_binds(false);
                }
            }

            let secs = if gs.poll_unit == "s" { gs.poll_rate } else { gs.poll_rate * 60 };
            let final_secs = secs.max(10);

            let old_secs = self.engine.watcher_interval.swap(final_secs, std::sync::atomic::Ordering::SeqCst);
            if old_secs != final_secs {
                self.engine.add_activity("CONFIG", &format!("Sync rate updated to {}s.", final_secs));
                log_to_file(&format!("Watcher poll rate updated to {}s.", final_secs), "INFO");
                self.engine.watcher_notify.notify_one();
            }
            }
            Ok(())
            }
            }

#[tokio::main]
async fn main() -> OpenActionResult<()> {
    let engine = Arc::new(PluginEngine::new());
    
    // Responsive background re-mapping loop
    let loop_engine = engine.clone();
    tokio::spawn(async move {
        loop {
            let secs = loop_engine.watcher_interval.load(std::sync::atomic::Ordering::SeqCst);
            tokio::select! {
                _ = loop_engine.watcher_notify.notified() => {
                    log_to_file("WATCHER: Resetting timer due to configuration change.", "INFO");
                }
                _ = tokio::time::sleep(Duration::from_secs(secs)) => {
                    loop_engine.reload_binds(false);
                }
            }
        }
    });

    set_global_event_handler(Box::leak(Box::new(GlobalHandler { engine: engine.clone() })));
    register_action(CitizenKeyAction { engine: engine.clone() }).await;
    register_action(CustomKeyAction { engine: engine.clone() }).await;
    register_action(GroupAction { engine: engine.clone() }).await;
    register_action(TaskKillAction { engine: engine.clone() }).await;
    register_action(StatisticsAction { engine: engine.clone() }).await;
    register_action(AppVolumeAction { engine: engine.clone() }).await;
    register_action(ScrollWheelAction { engine: engine.clone() }).await;
    register_action(StartGameAction { engine: engine.clone() }).await;
    run(std::env::args().collect()).await
}

#[derive(Debug, Clone)]
enum InputAction {
    Key(u16),
    Scroll(i32),
    MouseMove(i32, i32),
}

fn map_label_to_info(label: &str) -> Option<InputAction> {
    let l = label.trim().to_lowercase();
    match l.as_str() {
        "lctrl" => Some(InputAction::Key(KEY_LEFTCTRL)), "rctrl" => Some(InputAction::Key(KEY_RIGHTCTRL)), "lalt" => Some(InputAction::Key(KEY_LEFTALT)), "ralt" => Some(InputAction::Key(KEY_RIGHTALT)), "lshift" => Some(InputAction::Key(KEY_LEFTSHIFT)), "rshift" => Some(InputAction::Key(KEY_RIGHTSHIFT)),
        "space" => Some(InputAction::Key(KEY_SPACE)), "enter" => Some(InputAction::Key(KEY_ENTER)), "esc" => Some(InputAction::Key(KEY_ESC)), "bksp" => Some(InputAction::Key(KEY_BACKSPACE)), "tab" => Some(InputAction::Key(KEY_TAB)),
        "up" => Some(InputAction::Key(KEY_UP)), "down" => Some(InputAction::Key(KEY_DOWN)), "left" => Some(InputAction::Key(KEY_LEFT)), "right" => Some(InputAction::Key(KEY_RIGHT)),
        "mouse1" => Some(InputAction::Key(BTN_LEFT)), "mouse2" => Some(InputAction::Key(BTN_RIGHT)), "mouse3" => Some(InputAction::Key(BTN_MIDDLE)),
        "scroll up" => Some(InputAction::Scroll(120)), "scroll down" => Some(InputAction::Scroll(-120)), // 120 is standard high-res wheel click
        "mousex_right" => Some(InputAction::MouseMove(100, 0)), "mousex_left" => Some(InputAction::MouseMove(-100, 0)), // Mouse Right / Left
        "mousey_down" => Some(InputAction::MouseMove(0, 100)), "mousey_up" => Some(InputAction::MouseMove(0, -100)), // Mouse Down / Up
        
        "f1"=>Some(InputAction::Key(KEY_F1)), "f2"=>Some(InputAction::Key(KEY_F2)), "f3"=>Some(InputAction::Key(KEY_F3)), "f4"=>Some(InputAction::Key(KEY_F4)), "f5"=>Some(InputAction::Key(KEY_F5)), "f6"=>Some(InputAction::Key(KEY_F6)), "f7"=>Some(InputAction::Key(KEY_F7)), "f8"=>Some(InputAction::Key(KEY_F8)), "f9"=>Some(InputAction::Key(KEY_F9)), "f10"=>Some(InputAction::Key(KEY_F10)), "f11"=>Some(InputAction::Key(KEY_F11)), "f12"=>Some(InputAction::Key(KEY_F12)),
        "["=>Some(InputAction::Key(KEY_LEFTBRACE)), "]"=>Some(InputAction::Key(KEY_RIGHTBRACE)), "\\"=>Some(InputAction::Key(KEY_BACKSLASH)), ";"=>Some(InputAction::Key(KEY_SEMICOLON)), "'"=>Some(InputAction::Key(KEY_APOSTROPHE)), ","=>Some(InputAction::Key(KEY_COMMA)), "."=>Some(InputAction::Key(KEY_DOT)), "/"=>Some(InputAction::Key(KEY_SLASH)), "-"=>Some(InputAction::Key(KEY_MINUS)), "="=>Some(InputAction::Key(KEY_EQUAL)), "`"=>Some(InputAction::Key(KEY_GRAVE)),
        "n1"=>Some(InputAction::Key(KEY_KP1)), "n2"=>Some(InputAction::Key(KEY_KP2)), "n3"=>Some(InputAction::Key(KEY_KP3)), "n4"=>Some(InputAction::Key(KEY_KP4)), "n5"=>Some(InputAction::Key(KEY_KP5)), "n6"=>Some(InputAction::Key(KEY_KP6)), "n7"=>Some(InputAction::Key(KEY_KP7)), "n8"=>Some(InputAction::Key(KEY_KP8)), "n9"=>Some(InputAction::Key(KEY_KP9)), "n0"=>Some(InputAction::Key(KEY_KP0)), 
        "n."=>Some(InputAction::Key(KEY_KPDOT)), "nent"=>Some(InputAction::Key(KEY_KPENTER)), "num"=>Some(InputAction::Key(KEY_NUMLOCK)), "n/"=>Some(InputAction::Key(KEY_KPSLASH)), "n*"=>Some(InputAction::Key(KEY_KPASTERISK)), "n-"=>Some(InputAction::Key(KEY_KPMINUS)), "n+"=>Some(InputAction::Key(KEY_KPPLUS)),
        "ins"=>Some(InputAction::Key(KEY_INSERT)), "hm"=>Some(InputAction::Key(KEY_HOME)), "pgu"=>Some(InputAction::Key(KEY_PAGEUP)), "del"=>Some(InputAction::Key(KEY_DELETE)), "end"=>Some(InputAction::Key(KEY_END)), "pgd"=>Some(InputAction::Key(KEY_PAGEDOWN)),
        "prt"=>Some(InputAction::Key(KEY_SYSRQ)), "scr"=>Some(InputAction::Key(KEY_SCROLLLOCK)), "pse"=>Some(InputAction::Key(KEY_PAUSE)),
        "win"=>Some(InputAction::Key(KEY_LEFTMETA)), "ctx"=>Some(InputAction::Key(KEY_COMPOSE)),
        
        "a"=>Some(InputAction::Key(KEY_A)),"b"=>Some(InputAction::Key(KEY_B)),"c"=>Some(InputAction::Key(KEY_C)),"d"=>Some(InputAction::Key(KEY_D)),"e"=>Some(InputAction::Key(KEY_E)),"f"=>Some(InputAction::Key(KEY_F)),"g"=>Some(InputAction::Key(KEY_G)),"h"=>Some(InputAction::Key(KEY_H)),"i"=>Some(InputAction::Key(KEY_I)),"j"=>Some(InputAction::Key(KEY_J)),"k"=>Some(InputAction::Key(KEY_K)),"l"=>Some(InputAction::Key(KEY_L)),"m"=>Some(InputAction::Key(KEY_M)),"n"=>Some(InputAction::Key(KEY_N)),"o"=>Some(InputAction::Key(KEY_O)),"p"=>Some(InputAction::Key(KEY_P)),"q"=>Some(InputAction::Key(KEY_Q)),"r"=>Some(InputAction::Key(KEY_R)),"s"=>Some(InputAction::Key(KEY_S)),"t"=>Some(InputAction::Key(KEY_T)),"u"=>Some(InputAction::Key(KEY_U)),"v"=>Some(InputAction::Key(KEY_V)),"w"=>Some(InputAction::Key(KEY_W)),"x"=>Some(InputAction::Key(KEY_X)),"y"=>Some(InputAction::Key(KEY_Y)),"z"=>Some(InputAction::Key(KEY_Z)),
        "1"=>Some(InputAction::Key(KEY_1)),"2"=>Some(InputAction::Key(KEY_2)),"3"=>Some(InputAction::Key(KEY_3)),"4"=>Some(InputAction::Key(KEY_4)),"5"=>Some(InputAction::Key(KEY_5)),"6"=>Some(InputAction::Key(KEY_6)),"7"=>Some(InputAction::Key(KEY_7)),"8"=>Some(InputAction::Key(KEY_8)),"9"=>Some(InputAction::Key(KEY_9)),"0"=>Some(InputAction::Key(11)),
        _ => None,
    }
}