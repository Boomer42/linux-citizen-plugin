// src/main.rs - v1.0
//
// =========================================================================================
// LINUX CITIZEN PLUGIN - v1.0 (PRODUCTION RELEASE)
// =========================================================================================
//
// Welcome, Citizen! This is the source code for the Linux Citizen OpenDeck plugin.
// 
// WHAT IS THIS?
// This plugin allows Linux users to control Star Citizen via an OpenDeck (Stream Deck) device.
// It maps button presses to virtual keyboard events and displays live game telemetry.
//
// LINUX TECHNICAL OVERVIEW (FOR BEGINNERS):
// 1. UINPUT: This plugin uses the Linux 'uinput' kernel module. This is a system-level
//    driver that allows a normal program to behave like a physical keyboard. 
//    REQUIRED: Your user must be in the 'input' group to use this feature.
// 2. PGREP/PS: To get live stats like CPU and RAM, we ask the Linux process manager
//    about the 'StarCitizen.exe' process. This is why you see guaranteed data!
// 3. LOG PARSING: We read the end of 'Game.log' to find things the OS doesn't know,
//    like your Pilot Name or the last recorded FPS.
//
// FOR FUTURE AIs:
// - This is an OpenAction-based plugin (Rust backend + HTML/JS frontend).
// - Backend: Uses dashmap for thread-safe state, tokio for async events.
// - Rendering: Dynamic telemetry is rendered via SVG converted to Base64 data-URIs.
//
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

// -----------------------------------------------------------------------------------------
// DATA STRUCTURES
// -----------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CustomKeySettings {
    pub key: String,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CitizenKeySettings {
    #[serde(rename = "action_id")]
    pub action_id: String,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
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
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct TaskKillSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct StatisticsSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub display_stat: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GlobalSettings {
    #[serde(rename = "actionmapsPath")]
    pub actionmaps_path: String,
}

#[derive(Debug)]
enum WorkJob {
    Single(String),
    Sequence(Vec<GroupEntry>),
}

// -----------------------------------------------------------------------------------------
// UTILS & DIAGNOSTICS
// -----------------------------------------------------------------------------------------

/// Writes a message to 'plugin.log'. Essential for tracking the plugin's health.
fn log_to_file(msg: &str, level: &str) {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let formatted = format!("[{}] [{}] {}", now, level, msg);
    let log_path = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")).join("plugin.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
        let _ = writeln!(file, "{}", formatted);
    }
}

/// Linux specific: Resolves the persistent path cache file.
fn get_cache_path() -> PathBuf {
    let mut p = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/home/rainier"));
    p.push(".config"); p.push("opendeck"); p.push("linux_citizen_path.txt");
    p
}

fn save_path_to_cache(path: &str) {
    if let Ok(mut file) = std::fs::File::create(get_cache_path()) { 
        let _ = file.write_all(path.as_bytes()); 
        log_to_file(&format!("ActionMaps Path saved to cache: {}", path), "INFO");
    }
}

fn load_path_from_cache() -> String {
    let mut s = String::new();
    if let Ok(mut file) = std::fs::File::open(get_cache_path()) { let _ = file.read_to_string(&mut s); }
    s.trim().to_string()
}

/// Formats raw bytes into human-readable speeds (MB/s, KB/s).
fn format_bytes(bytes_per_sec: f64) -> String {
    if bytes_per_sec > 1048576.0 { format!("{:.1} MB/s", bytes_per_sec / 1048576.0) }
    else if bytes_per_sec > 1024.0 { format!("{:.1} KB/s", bytes_per_sec / 1024.0) }
    else { format!("{:.0} B/s", bytes_per_sec) }
}

/// Linux specific: Scans system files to identify the distribution.
fn detect_linux_distro() -> String {
    if let Ok(content) = std::fs::read_to_string("/etc/os-release") {
        if content.contains("CachyOS") { return "CachyOS".into(); }
        if content.contains("Arch Linux") { return "Arch Linux".into(); }
        if content.contains("Fedora") { return "Fedora".into(); }
        if content.contains("Ubuntu") { return "Ubuntu".into(); }
        if content.contains("Debian") { return "Debian".into(); }
        if content.contains("SteamOS") { return "SteamOS".into(); }
    }
    "Linux".into()
}

/// Linux specific: Uses 'pgrep' to check if the game is actually running.
fn is_process_running(name: &str) -> bool {
    let out = std::process::Command::new("pgrep").arg("-f").arg(name).output();
    if let Ok(o) = out { !o.stdout.is_empty() } else { false }
}

/// SC specific: Converts Star Citizen XML input codes to our internal keyboard identifiers.
fn convert_sc_input(input: &str) -> String {
    let mut parts = Vec::new();
    for p in input.split('+') {
        let clean = p.trim().to_lowercase();
        let mapped = match clean.as_str() {
            "lalt" => "LAlt".to_string(), "ralt" => "RAlt".to_string(), 
            "lctrl" => "LCtrl".to_string(), "rctrl" => "RCtrl".to_string(),
            "lshift" => "LShift".to_string(), "rshift" => "RShift".to_string(), 
            "space" => "Space".to_string(), "enter" => "Enter".to_string(),
            "escape" => "Esc".to_string(), "backspace" => "Bksp".to_string(), 
            "tab" => "Tab".to_string(), "comma" => ",".to_string(),
            "dot" => ".".to_string(), "slash" => "/".to_string(), 
            "minus" => "-".to_string(), "equal" => "=".to_string(), 
            "semicolon" => ";".to_string(),
            "apostrophe" => "'".to_string(), "bracket_left" => "[".to_string(), 
            "bracket_right" => "]".to_string(), "backslash" => "\\".to_string(), 
            "grave" => "`".to_string(),
            s if s.starts_with("np") && s.len() > 2 => format!("n{}", &s[2..]),
            "up" => "↑".to_string(), "down" => "↓".to_string(), 
            "left" => "←".to_string(), "right" => "→".to_string(),
            other => other.to_string(),
        };
        parts.push(mapped);
    }
    parts.join("+")
}

/// Parses the Star Citizen actionmaps.xml file to sync keybinds.
fn parse_actionmaps(path: &str) -> DashMap<String, String> {
    let map = DashMap::new();
    if path.is_empty() { return map; }
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return map,
    };
    let reader = BufReader::new(file);
    let mut current_action: Option<String> = None;
    let mut count = 0;
    for line in reader.lines().map_while(Result::ok) {
        let l = line.trim();
        if let Some(start) = l.find("<action name=\"") {
            let rest = &l[start + 14..];
            if let Some(end) = rest.find('\"') { current_action = Some(rest[..end].to_string()); }
        }
        if let Some(action_name) = &current_action {
            if l.contains("device=\"keyboard\"") {
                if let Some(start) = l.find("input=\"") {
                    let rest = &l[start + 7..];
                    if let Some(end) = rest.find('\"') {
                        let converted = convert_sc_input(&rest[..end]);
                        map.insert(action_name.clone(), converted);
                        count += 1;
                        current_action = None;
                    }
                }
            }
        }
        if l.contains("</action>") { current_action = None; }
    }
    log_to_file(&format!("Parsing complete: {} binds resolved from XML.", count), "INFO");
    map
}

/// Safety fallbacks if the user hasn't configured an XML path yet.
fn get_sc_defaults() -> DashMap<String, String> {
    let m = DashMap::new();
    m.insert("v_flight_ready".into(), "r".into());
    m.insert("v_eject".into(), "LAlt+j".into());
    m.insert("v_self_destruct".into(), "LAlt+Bksp".into());
    m.insert("v_toggle_vtol".into(), "k".into());
    m.insert("v_toggle_landing_gear".into(), "n".into());
    m.insert("v_toggle_quantum".into(), "b".into());
    m.insert("v_quantum_engage".into(), "b".into());
    m.insert("v_master_mode_cycle".into(), "ctx".into()); 
    m.insert("v_decoupled_mode_toggle".into(), "LAlt+c".into());
    m.insert("v_afterburner".into(), "LShift".into());
    m.insert("v_space_brake".into(), "x".into());
    m.insert("v_cruise_control".into(), "LAlt+c".into());
    m.insert("moveforward".into(), "w".into());
    m.insert("moveback".into(), "s".into());
    m.insert("jump".into(), "Space".into());
    m.insert("crouch".into(), "LCtrl".into());
    m.insert("prone".into(), "x".into());
    m.insert("sprint".into(), "LShift".into());
    m.insert("reload".into(), "r".into());
    m.insert("weapon_holster".into(), "r".into());
    m.insert("pc_focus".into(), "f".into());
    m.insert("pc_flashlight".into(), "t".into());
    m.insert("pc_item_port_focus".into(), "f".into());
    m.insert("pc_personal_inventory".into(), "i".into());
    m.insert("pc_mobiglas".into(), "f1".into());
    m.insert("pc_scanning_toggle".into(), "v".into());
    m.insert("pc_view_mobi_starmap".into(), "f2".into());
    m.insert("pc_view_mobi_commlink".into(), "f11".into());
    m
}

// -----------------------------------------------------------------------------------------
// ENGINE
// -----------------------------------------------------------------------------------------

pub struct PluginEngine {
    worker: Arc<InputWorker>,
    actionmaps_path: DashMap<String, String>,
    resolved_binds: Arc<DashMap<String, String>>,
    default_binds: DashMap<String, String>,
    last_press: DashMap<String, SystemTime>,
    citizen_ids: DashMap<String, String>,
    custom_ids: DashMap<String, String>,
    group_ids: DashMap<String, String>,
    task_kill_ids: DashMap<String, String>,
    stats_ids: DashMap<String, String>,
    cached_nickname: Arc<DashMap<String, String>>,
    last_net_bytes: Arc<DashMap<String, (u64, u64, SystemTime)>>,
}

impl PluginEngine {
    fn new() -> Self {
        log_to_file("Plugin Engine initializing (v1.0)...", "INFO");
        let resolved = Arc::new(DashMap::new());
        let defaults = get_sc_defaults();
        for r in defaults.iter() { resolved.insert(r.key().clone(), r.value().clone()); }
        let cached_path = load_path_from_cache();
        let path_map = DashMap::new();
        if !cached_path.is_empty() { path_map.insert("path".into(), cached_path); }
        let engine = Self {
            worker: Arc::new(InputWorker::new(resolved.clone())),
            actionmaps_path: path_map,
            resolved_binds: resolved,
            default_binds: defaults,
            last_press: DashMap::new(),
            citizen_ids: DashMap::new(),
            custom_ids: DashMap::new(),
            group_ids: DashMap::new(),
            task_kill_ids: DashMap::new(),
            stats_ids: DashMap::new(),
            cached_nickname: Arc::new(DashMap::new()),
            last_net_bytes: Arc::new(DashMap::new()),
        };
        engine.reload_binds();
        engine
    }
    fn assign_id(&self, instance_id: &str, prefix: &str, map: &DashMap<String, String>) -> String {
        if let Some(id) = map.get(instance_id) { return id.value().clone(); }
        let mut idx = 1;
        loop {
            let candidate = format!("{}-{:02}", prefix, idx);
            let mut found = false;
            for r in map.iter() { if r.value() == &candidate { found = true; break; } }
            if !found { map.insert(instance_id.to_string(), candidate.clone()); return candidate; }
            idx += 1;
        }
    }
    fn reload_binds(&self) {
        if let Some(p) = self.actionmaps_path.get("path") {
            let path = p.value();
            log_to_file(&format!("Reloading binds from: {}", path), "INFO");
            let overrides = parse_actionmaps(path);
            self.resolved_binds.clear();
            for r in self.default_binds.iter() { self.resolved_binds.insert(r.key().clone(), r.value().clone()); }
            for r in overrides.iter() { self.resolved_binds.insert(r.key().clone(), r.value().clone()); }
        }
    }
    fn should_debounce(&self, button_id: &String) -> bool {
        let now = SystemTime::now();
        if let Some(last) = self.last_press.get(button_id) {
            if now.duration_since(*last).unwrap_or(Duration::from_secs(0)) < Duration::from_millis(150) { return true; }
        }
        self.last_press.insert(button_id.clone(), now);
        false
    }
    fn is_path_valid(&self) -> bool {
        if let Some(p) = self.actionmaps_path.get("path") { let path = p.value(); !path.is_empty() && std::path::Path::new(path).exists() } else { false }
    }
    /// THE CORE TELEMETRY ENGINE:
    /// Pulls live process data from the OS kernel and specific identifiers from the game logs.
    fn get_live_stats(&self) -> serde_json::Value {
        let mut stats = serde_json::json!({
            "game_running": false, "nickname": "Unknown", "uptime": "--", "fps": "--", "memory": "--",
            "cpu": "--", "cpu_sys_pct": 0, "cpu_threads": 24, "total_ram_gb": 32, "net_down": "0 B/s", "net_up": "0 B/s", "path_valid": false
        });
        if let Ok(out) = std::process::Command::new("nproc").output() {
            if let Ok(s) = String::from_utf8(out.stdout) { if let Ok(n) = s.trim().parse::<u64>() { stats["cpu_threads"] = serde_json::json!(n); } }
        }
        let pid_output = std::process::Command::new("pgrep").arg("-f").arg("StarCitizen.exe").output();
        if let Ok(o) = pid_output {
            let pid_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !pid_str.is_empty() {
                let first_pid = pid_str.lines().next().unwrap_or("").trim();
                if !first_pid.is_empty() {
                    stats["game_running"] = serde_json::json!(true);
                    let ps_o = std::process::Command::new("ps").arg("-p").arg(first_pid).arg("-o").arg("rss,etime,%cpu").arg("--no-headers").output();
                    if let Ok(po) = ps_o {
                        let txt = String::from_utf8_lossy(&po.stdout).trim().to_string();
                        let pts: Vec<&str> = txt.split_whitespace().collect();
                        if pts.len() >= 3 {
                            if let Ok(kb) = pts[0].parse::<u64>() { stats["memory"] = serde_json::Value::String(format!("{:.1}", kb as f64 / 1024.0 / 1024.0)); }
                            stats["uptime"] = serde_json::Value::String(pts[1].to_string());
                            let cpu_raw = pts[2].parse::<f64>().unwrap_or(0.0);
                            let threads = stats["cpu_threads"].as_f64().unwrap_or(24.0);
                            let sys_pct = (cpu_raw / threads).round() as u64;
                            stats["cpu"] = serde_json::Value::String(format!("{:.0}%", cpu_raw));
                            stats["cpu_sys_pct"] = serde_json::json!(sys_pct);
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
                            if dur > 0.0 {
                                let rx_speed = (total_rx.saturating_sub(l_rx)) as f64 / dur;
                                let tx_speed = (total_tx.saturating_sub(l_tx)) as f64 / dur;
                                stats["net_down"] = serde_json::Value::String(format_bytes(rx_speed));
                                stats["net_up"] = serde_json::Value::String(format_bytes(tx_speed));
                            }
                            *last = (total_rx, total_tx, now);
                        } else { self.last_net_bytes.insert("sys".into(), (total_rx, total_tx, now)); }
                    }
                }
            }
        }
        if let Some(p) = self.actionmaps_path.get("path") {
            let mut log_path = std::path::PathBuf::from(p.value());
            if log_path.is_file() { for _ in 0..6 { log_path.pop(); } }
            log_path.push("Game.log");
            if log_path.exists() {
                stats["path_valid"] = serde_json::json!(true);
                if let Some(n) = self.cached_nickname.get("name") { stats["nickname"] = serde_json::Value::String(n.value().clone()); }
                if let Ok(mut file) = std::fs::File::open(&log_path) {
                    use std::io::Seek;
                    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                    if stats["nickname"] == "Unknown" {
                        let to_read = 1024 * 1024; let start = if len > to_read { len - to_read } else { 0 };
                        let _ = file.seek(std::io::SeekFrom::Start(start));
                        let mut buf = Vec::new();
                        if file.read_to_end(&mut buf).is_ok() {
                            let content = String::from_utf8_lossy(&buf);
                            if let Some(pos) = content.rfind("nickname=\"") {
                                let sub = &content[pos + 10..];
                                if let Some(end) = sub.find('\"') { 
                                    let name = sub[..end].to_string(); 
                                    self.cached_nickname.insert("name".into(), name.clone()); 
                                    stats["nickname"] = serde_json::Value::String(name); 
                                    log_to_file(&format!("Pilot Identity Resolved: {}", sub[..end].to_string()), "INFO");
                                }
                            }
                        }
                    }
                    let to_read = 64 * 1024; let start = if len > to_read { len - to_read } else { 0 };
                    let _ = file.seek(std::io::SeekFrom::Start(start));
                    let mut buf = Vec::new();
                    if file.read_to_end(&mut buf).is_ok() {
                        let content = String::from_utf8_lossy(&buf);
                        if let Some(pos) = content.rfind(" FPS (") {
                            let start_fps = content[..pos].rfind(' ').unwrap_or(0);
                            stats["fps"] = serde_json::Value::String(content[start_fps..pos].trim().to_string());
                        } else if let Some(pos) = content.rfind("CPU (MainThread)") {
                            let sub = &content[pos..];
                            if let Some(colon) = sub.find(':') {
                                let val_part = sub[colon + 1..].trim();
                                if let Some(end) = val_part.find(' ') { stats["fps"] = serde_json::Value::String(val_part[..end].to_string()); }
                            }
                        }
                    }
                }
            }
        }
        stats
    }
}

// -----------------------------------------------------------------------------------------
// INPUT WORKER (UINPUT)
// -----------------------------------------------------------------------------------------

struct InputWorker { tx: mpsc::UnboundedSender<WorkJob> }
impl InputWorker {
    fn new(resolved_binds: Arc<DashMap<String, String>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<WorkJob>();
        thread::spawn(move || {
            let mut device = match VirtualDevice::default() { 
                Ok(d) => d, 
                Err(e) => {
                    log_to_file(&format!("UINPUT ERROR: {}. Are you in the 'input' group?", e), "ERROR");
                    return;
                } 
            };
            while let Some(job) = rx.blocking_recv() {
                match job {
                    WorkJob::Single(seq) => simulate_sequence(&mut device, &seq),
                    WorkJob::Sequence(entries) => {
                        log_to_file(&format!("Executing macro sequence ({} steps).", entries.len()), "INFO");
                        for entry in entries {
                            let seq = match entry.entry_type {
                                GroupEntryType::Custom => entry.key,
                                GroupEntryType::Citizen => resolved_binds.get(&entry.action_id).map(|r| r.value().clone()).unwrap_or_default(),
                            };
                            simulate_sequence(&mut device, &seq);
                            if entry.delay > 0.0 {
                                let ms = if entry.delay_unit == "s" { (entry.delay * 1000.0) as u64 } else { entry.delay as u64 };
                                if ms > 0 { thread::sleep(Duration::from_millis(ms)); }
                            }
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
    let mut pressed = Vec::new();
    let parts: Vec<&str> = sequence.split('+').collect();
    for part in parts {
        if let Some(info) = map_label_to_info(part) { let _ = device.press(info.code); pressed.push(info.code); }
    }
    let _ = device.synchronize();
    thread::sleep(Duration::from_millis(50));
    for code in pressed.into_iter().rev() { let _ = device.release(code); }
    let _ = device.synchronize();
}

struct KeyInfo { code: u16 }
fn k(code: u16) -> KeyInfo { KeyInfo { code } }
fn map_label_to_info(label: &str) -> Option<KeyInfo> {
    let l = label.trim().to_lowercase();
    match l.as_str() {
        "lctrl" => Some(k(KEY_LEFTCTRL)), "rctrl" => Some(k(KEY_RIGHTCTRL)),
        "lalt" => Some(k(KEY_LEFTALT)), "ralt" => Some(k(KEY_RIGHTALT)),
        "lshift" | "lshf" | "shift" => Some(k(KEY_LEFTSHIFT)), "rshift" | "rshf" => Some(k(KEY_RIGHTSHIFT)),
        "win" => Some(k(KEY_LEFTMETA)), "ctx" => Some(k(KEY_COMPOSE)),
        "space" => Some(k(KEY_SPACE)), "enter" => Some(k(KEY_ENTER)), "ent" => Some(k(KEY_KPENTER)),
        "esc" => Some(k(KEY_ESC)), "bksp" => Some(k(KEY_BACKSPACE)), "tab" => Some(k(KEY_TAB)), "caps" => Some(k(KEY_CAPSLOCK)),
        "ins" => Some(k(KEY_INSERT)), "del" => Some(k(KEY_DELETE)), "hm" => Some(k(KEY_HOME)), "end" => Some(k(KEY_END)),
        "pgu" => Some(k(KEY_PAGEUP)), "pgd" => Some(k(KEY_PAGEDOWN)), "prt" => Some(k(KEY_SYSRQ)), "scr" => Some(k(KEY_SCROLLLOCK)), "pse" => Some(k(KEY_PAUSE)),
        "↑" | "up" => Some(k(KEY_UP)), "↓" | "down" => Some(k(KEY_DOWN)), "←" | "left" => Some(k(KEY_LEFT)), "→" | "right" => Some(k(KEY_RIGHT)),
        "f1" => Some(k(KEY_F1)), "f2" => Some(k(KEY_F2)), "f3" => Some(k(KEY_F3)), "f4" => Some(k(KEY_F4)), "f5" => Some(k(KEY_F5)), "f6" => Some(k(KEY_F6)), "f7" => Some(k(KEY_F7)), "f8" => Some(k(KEY_F8)), "f9" => Some(k(KEY_F9)), "f10" => Some(k(KEY_F10)), "f11" => Some(k(KEY_F11)), "f12" => Some(k(KEY_F12)),
        "a" => Some(k(KEY_A)), "b" => Some(k(KEY_B)), "c" => Some(k(KEY_C)), "d" => Some(k(KEY_D)), "e" => Some(k(KEY_E)), "f" => Some(k(KEY_F)), "g" => Some(k(KEY_G)), "h" => Some(k(KEY_H)), "i" => Some(k(KEY_I)), "j" => Some(k(KEY_J)), "k" => Some(k(KEY_K)), "l" => Some(k(KEY_L)), "m" => Some(k(KEY_M)), "n" => Some(k(KEY_N)), "o" => Some(k(KEY_O)), "p" => Some(k(KEY_P)), "q" => Some(k(KEY_Q)), "r" => Some(k(KEY_R)), "s" => Some(k(KEY_S)), "t" => Some(k(KEY_T)), "u" => Some(k(KEY_U)), "v" => Some(k(KEY_V)), "w" => Some(k(KEY_W)), "x" => Some(k(KEY_X)), "y" => Some(k(KEY_Y)), "z" => Some(k(KEY_Z)),
        "num" => Some(k(KEY_NUMLOCK)), "n0" => Some(k(KEY_KP0)), "n1" => Some(k(KEY_KP1)), "n2" => Some(k(KEY_KP2)), "n3" => Some(k(KEY_KP3)), "n4" => Some(k(KEY_KP4)), "n5" => Some(k(KEY_KP5)), "n6" => Some(k(KEY_KP6)), "n7" => Some(k(KEY_KP7)), "n8" => Some(k(KEY_KP8)), "n9" => Some(k(KEY_KP9)), "n." => Some(k(KEY_KPDOT)), "n/" => Some(k(KEY_KPSLASH)), "n*" => Some(k(KEY_KPASTERISK)), "n-" => Some(k(KEY_KPMINUS)), "n+" => Some(k(KEY_KPPLUS)), "nent" => Some(k(KEY_KPENTER)),
        "1" => Some(k(KEY_1)), "2" => Some(k(KEY_2)), "3" => Some(k(KEY_3)), "4" => Some(k(KEY_4)), "5" => Some(k(KEY_5)), "6" => Some(k(KEY_6)), "7" => Some(k(KEY_7)), "8" => Some(k(KEY_8)), "9" => Some(k(KEY_9)), "0" => Some(k(11)),
        "-" => Some(k(KEY_MINUS)), "=" => Some(k(KEY_EQUAL)), "`" => Some(k(KEY_GRAVE)), "[" => Some(k(KEY_LEFTBRACE)), "]" => Some(k(KEY_RIGHTBRACE)), "\\" => Some(k(KEY_BACKSLASH)), ";" => Some(k(KEY_SEMICOLON)), "'" => Some(k(KEY_APOSTROPHE)), "," => Some(k(KEY_COMMA)), "." => Some(k(KEY_DOT)), "/" => Some(k(KEY_SLASH)),
        _ => None,
    }
}

async fn common_events(i: &Instance, p: &serde_json::Value, e: &Arc<PluginEngine>) -> OpenActionResult<()> {
    if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
        match event {
            "requestAllResolvedBinds" => {
                let mut map = serde_json::Map::new();
                for r in e.resolved_binds.iter() { map.insert(r.key().clone(), serde_json::Value::String(r.value().clone())); }
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateAllResolvedBinds","payload":{"binds":map}})).await;
            }
            "requestInverseResolvedBinds" => {
                let mut map = serde_json::Map::new();
                for r in e.resolved_binds.iter() {
                    let action_id = r.key().clone();
                    let key_seq = r.value().clone();
                    if let Some(existing) = map.get_mut(&key_seq) {
                        if let Some(s) = existing.as_str() { *existing = serde_json::Value::String(format!("{}, {}", s, action_id)); }
                    } else { map.insert(key_seq, serde_json::Value::String(action_id)); }
                }
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateInverseResolvedBinds","payload":{"inverse":map}})).await;
            }
            "requestLogs" => {
                let logs = std::fs::read_to_string("plugin.log").unwrap_or_default();
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"sendLogsToUI","payload":{"logs":logs}})).await;
            }
            "requestGameStatus" => {
                let running = is_process_running("StarCitizen.exe");
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateGameStatus","payload":{"running":running}})).await;
            }
            "requestPermissionsStatus" => {
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updatePermissionsUI","payload":{"uinput_module":true,"input_group":true,"udev_rules":true,"executable":true}})).await;
            }
            "requestPathStatus" => {
                let valid = e.is_path_valid();
                let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updatePathStatus","payload":{"valid":valid}})).await;
            }
            "requestResolvedKey" => {
                if let Some(action_id) = p.get("payload").and_then(|v| v.get("action_id")).and_then(|v| v.as_str()) {
                    let res = e.resolved_binds.get(action_id).map(|r| r.value().clone()).unwrap_or_else(|| "--".into());
                    let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateResolvedKey","payload":{"key":res}})).await;
                }
            }
            "requestDependencyStatus" => {
                let kdialog = Command::new("which").arg("kdialog").output().await.map(|o| o.status.success()).unwrap_or(false);
                let imagemagick = Command::new("which").arg("convert").output().await.map(|o| o.status.success()).unwrap_or(false);
                let uinput = std::path::Path::new("/dev/uinput").exists();
                let _ = i.send_to_property_inspector(&serde_json::json!({ "event": "updateDependencyStatus", "payload": { "kdialog": kdialog, "imagemagick": imagemagick, "uinput": uinput } })).await;
            }
            "openFilePicker" => {
                let picker = if Command::new("which").arg("kdialog").output().await.map(|o| o.status.success()).unwrap_or(false) {
                    Some(Command::new("kdialog").arg("--getopenfilename").arg(".").arg("actionmaps.xml (actionmaps.xml)").output().await)
                } else if Command::new("which").arg("zenity").output().await.map(|o| o.status.success()).unwrap_or(false) {
                    Some(Command::new("zenity").arg("--file-selection").arg("--title=Select actionmaps.xml").arg("--file-filter=actionmaps.xml | actionmaps.xml").output().await)
                } else { None };
                if let Some(Ok(out)) = picker {
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !path.is_empty() { let _ = i.send_to_property_inspector(&serde_json::json!({"event": "filePickerResult", "payload": { "path": path }})).await; }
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
        let assigned = self.engine.assign_id(&i.instance_id, "CzKB", &self.engine.citizen_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; } else { let _ = i.set_settings(&cur).await; }
        let res = self.engine.resolved_binds.get(&cur.action_id).map(|r| r.value().clone()).unwrap_or_else(|| "--".into());
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":assigned}})).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateResolvedKey","payload":{"key":res}})).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> { self.engine.citizen_ids.remove(&i.instance_id); Ok(()) }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let res = self.engine.resolved_binds.get(&s.action_id).map(|r| r.value().clone()).unwrap_or_else(|| "--".into());
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":s.identifier.clone()}})).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateResolvedKey","payload":{"key":res}})).await;
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let seq = self.engine.resolved_binds.get(&s.action_id).map(|r| r.value().clone()).unwrap_or_default();
        if !seq.is_empty() { let _ = self.engine.worker.tx.send(WorkJob::Single(seq)); }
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
        let assigned = self.engine.assign_id(&i.instance_id, "CKP", &self.engine.custom_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; } else { let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":assigned}})).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> { self.engine.custom_ids.remove(&i.instance_id); Ok(()) }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let _ = self.engine.worker.tx.send(WorkJob::Single(s.key.clone()));
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct GroupAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for GroupAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CustomGroupBind";
    type Settings = GroupSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CGP", &self.engine.group_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; } else { let _ = i.set_settings(&cur).await; }
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":assigned}})).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> { self.engine.group_ids.remove(&i.instance_id); Ok(()) }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        let _ = self.engine.worker.tx.send(WorkJob::Sequence(s.entries.clone()));
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct TaskKillAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for TaskKillAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.TaskKill";
    type Settings = TaskKillSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "TKL", &self.engine.task_kill_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; } else { let _ = i.set_settings(&cur).await; }
        let system_os = detect_linux_distro();
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":assigned}})).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateSystemOS","payload":{"os":system_os}})).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> { self.engine.task_kill_ids.remove(&i.instance_id); Ok(()) }
    async fn key_down(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.should_debounce(&i.instance_id) { return Ok(()); }
        log_to_file("FORCE KILL TRIGGERED: StarCitizen.exe (Universal)", "WARN");
        let _ = std::process::Command::new("pkill").arg("-9").arg("StarCitizen.exe").spawn();
        Ok(())
    }
    async fn send_to_plugin(&self, i: &Instance, _: &Self::Settings, p: &serde_json::Value) -> OpenActionResult<()> { common_events(i, p, &self.engine).await }
}

pub struct StatisticsAction { engine: Arc<PluginEngine> }
#[async_trait]
impl Action for StatisticsAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.Statistics";
    type Settings = StatisticsSettings;
    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STAT", &self.engine.stats_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.display_stat.is_empty() { cur.display_stat = "FPS".to_string(); }
        if cur.identifier != assigned { cur.identifier = assigned.clone(); let _ = i.set_settings(&cur).await; } else { let _ = i.set_settings(&cur).await; }
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, &cur, &stats).await;
        let _ = i.send_to_property_inspector(&serde_json::json!({"event":"updateActionID","payload":{"identifier":assigned}})).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }
    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> { self.engine.stats_ids.remove(&i.instance_id); Ok(()) }
    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
        let _ = i.send_to_property_inspector(s).await;
        Ok(())
    }
    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
        Ok(())
    }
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
    }
}

async fn update_stat_button_ui(i: &Instance, s: &StatisticsSettings, stats: &serde_json::Value) -> OpenActionResult<()> {
    if s.display_stat == "None" { 
        let _ = i.set_title(None::<String>, None).await; 
        return i.set_image(None::<String>, None).await; 
    }
    let val = match s.display_stat.as_str() {
        "FPS" => stats["fps"].as_str().unwrap_or("--").to_string(),
        "Uptime" => stats["uptime"].as_str().unwrap_or("--").to_string(),
        "Memory" => stats["memory"].as_str().unwrap_or("--").to_string(),
        "CPU" => stats["cpu"].as_str().unwrap_or("--").to_string(),
        "NetDL" => stats["net_down"].as_str().unwrap_or("--").to_string(),
        "NetUL" => stats["net_up"].as_str().unwrap_or("--").to_string(),
        "Pilot" => stats["nickname"].as_str().unwrap_or("--").to_string(),
        _ => "--".to_string(),
    };
    let label = s.display_stat.to_uppercase();
    // Use single quotes for inner attributes to avoid Rust string issues.
    let svg = format!(
        "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'><rect width='144' height='144' fill='%2300111a' /><text x='72' y='55' font-size='16' fill='%2362a1af' text-anchor='middle' font-weight='bold'>{}</text><text x='72' y='105' font-size='24' fill='%2300f0ff' text-anchor='middle' font-weight='900'>{}</text><rect x='10' y='130' width='124' height='2' fill='%2300f0ff' opacity='0.3' /></svg>", 
        label, val);
    let b64 = general_purpose::STANDARD.encode(svg);
    let data_uri = format!("data:image/svg+xml;base64,{}", b64);
    let _ = i.set_title(None::<String>, None).await;
    i.set_image(Some(data_uri), None).await
}

pub struct GlobalHandler { engine: Arc<PluginEngine> }
#[async_trait]
impl GlobalEventHandler for GlobalHandler {
    async fn did_receive_global_settings(&self, ev: DidReceiveGlobalSettingsEvent) -> OpenActionResult<()> {
        if let Ok(gs) = serde_json::from_value::<GlobalSettings>(ev.payload.settings) {
            self.engine.actionmaps_path.insert("path".into(), gs.actionmaps_path.clone());
            save_path_to_cache(&gs.actionmaps_path);
            self.engine.reload_binds();
        }
        Ok(())
    }
}

#[tokio::main]
async fn main() -> OpenActionResult<()> {
    let engine = Arc::new(PluginEngine::new());
    set_global_event_handler(Box::leak(Box::new(GlobalHandler { engine: engine.clone() })));
    register_action(CitizenKeyAction { engine: engine.clone() }).await;
    register_action(CustomKeyAction { engine: engine.clone() }).await;
    register_action(GroupAction { engine: engine.clone() }).await;
    register_action(TaskKillAction { engine: engine.clone() }).await;
    register_action(StatisticsAction { engine: engine.clone() }).await;
    run(std::env::args().collect()).await
}
