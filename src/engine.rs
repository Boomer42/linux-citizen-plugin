//! =========================================================================================
//! src/engine.rs — THE PLUGIN BRAIN (SHARED STATE, SCANS, ICONS & UI ROUTER)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! Think of `PluginEngine` as the ship's central computer that every button and dial shares:
//!   - It keeps the master list of all Star Citizen keybinds in memory (`resolved_binds`).
//!   - It hands out clean slot IDs (`CZB-00`, `CKB-01`, etc.) and ignores accidental double-taps
//!     faster than 150 milliseconds ("debouncing").
//!   - It checks your Linux permissions and dependencies (`/dev/uinput`, `input` group,
//!     `kdialog`/`zenity`, `imagemagick`) and caches the result for 5 seconds so opening the
//!     settings menu doesn't spam your PC with duplicate checks.
//!   - It contains ONE shared icon/toggle helper used by all buttons so icons behave identically.
//!   - `common_events()` answers every message sent by the Settings gear overlay (Debug Log,
//!     Key Map, Permissions, Dependencies, Global file/folder pickers).
//!
//! FOR FUTURE AIs:
//! - `PluginEngine` is wrapped in `Arc<PluginEngine>` and shared across all 8 registered
//!   `Action` structs, `GlobalHandler`, and the background `actionmaps.xml` watcher task.
//! - Every `Action::send_to_plugin` MUST fall through to `common_events(i, p, &self.engine)`
//!   so the shared Settings gear overlay works identically on every button and dial.
//! - Use `apply_action_icon()` and `handle_toggle_release()` instead of duplicating image logic.

use crate::input::InputWorker;
use crate::keybinds::{get_sc_defaults, parse_actionmaps};
use crate::models::CitizenKeySettings;
use crate::paths::{
    detect_install_commands, detect_linux_distro, find_true_root, get_default_icon_for_action,
    get_log_path, load_path_from_cache, load_root_from_cache, log_to_file, resolve_wine_command,
    save_path_to_cache,
};
use crate::stats::collect_live_stats;
use dashmap::DashMap;
use openaction::{Instance, OpenActionResult};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::process::Command;
use tokio::sync::{Notify, RwLock};

// --- System Permissions & Dependencies Scanning ---
// Each helper returns true if that Linux prerequisite is ready for the plugin to work.

/// Checks if the Linux kernel's virtual keyboard/mouse device (`/dev/uinput`) exists.
fn check_uinput_module() -> bool {
    std::path::Path::new("/dev/uinput").exists()
}

/// Checks if the current Linux user belongs to the `input` group (needed to type via uinput).
fn check_input_group() -> bool {
    if let Ok(out) = std::process::Command::new("groups").output() {
        String::from_utf8_lossy(&out.stdout).contains("input")
    } else {
        false
    }
}

/// Checks if the persistent udev rule exists so `/dev/uinput` permissions survive a reboot.
fn check_udev_rules() -> bool {
    std::path::Path::new("/etc/udev/rules.d/99-uinput.rules").exists()
}

/// Checks if this plugin's own binary file has the Linux execute (`+x`) permission bit set.
fn check_executable_bit() -> bool {
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(meta) = std::fs::metadata(exe) {
            use std::os::unix::fs::PermissionsExt;
            return meta.permissions().mode() & 0o111 != 0;
        }
    }
    false
}

/// Executes a full Linux system check for file pickers, ImageMagick, `/dev/uinput`, user groups,
/// udev rules, executable bit, and distro-appropriate install commands.
pub async fn perform_scan() -> serde_json::Value {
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
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Detected OS: {} (pkg: {})", distro, pkg_mgr)}));
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning kdialog/zenity... (kdialog: {}, zenity: {})", kdialog, zenity)}));
    if let Ok(o) = &k_out {
        if o.status.success() {
            dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())}));
        }
    }
    if let Ok(o) = &z_out {
        if o.status.success() {
            dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())}));
        }
    }

    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning imagemagick (convert)... ({})", imagemagick)}));
    if let Ok(o) = &img_out {
        if o.status.success() {
            dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", String::from_utf8_lossy(&o.stdout).trim())}));
        }
    }

    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning uinput module... ({})", uinput_mod)}));
    if uinput_mod {
        dep_logs.push(serde_json::json!({"text": "[DEP] Found /dev/uinput"}));
    }

    let mut perm_logs = Vec::new();
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking user groups for 'input'... ({})", input_grp)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking udev rules at /etc/udev/rules.d/99-uinput.rules... ({})", udev_r)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking executable bit for plugin... ({})", exec_b)}));

    serde_json::json!({
        "permissions": {
            "uinput_module": uinput_mod,
            "input_group": input_grp,
            "udev_rules": udev_r,
            "executable": exec_b,
            "logs": perm_logs
        },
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

// --- Shared Plugin State ---

pub struct PluginEngine {
    pub worker: Arc<InputWorker>,
    pub actionmaps_path: DashMap<String, String>,
    pub sc_root: DashMap<String, String>,
    pub resolved_binds: Arc<DashMap<String, String>>,
    pub default_binds: DashMap<String, String>,
    pub last_press: DashMap<String, SystemTime>,
    pub citizen_ids: DashMap<String, String>,
    pub custom_ids: DashMap<String, String>,
    pub group_ids: DashMap<String, String>,
    pub task_kill_ids: DashMap<String, String>,
    pub start_game_ids: DashMap<String, String>,
    pub stats_ids: DashMap<String, String>,
    pub avol_ids: DashMap<String, String>,
    pub swd_ids: DashMap<String, String>,
    pub toggle_states: DashMap<String, bool>,
    pub cached_nickname: Arc<DashMap<String, String>>,
    pub last_net_bytes: Arc<DashMap<String, (u64, u64, SystemTime)>>,
    pub global_activity: Arc<DashMap<String, Vec<String>>>,
    pub mapping_active: Arc<AtomicBool>,
    pub watcher_interval: Arc<AtomicU64>,
    pub watcher_notify: Arc<Notify>,
    pub cached_scan: RwLock<Option<(SystemTime, serde_json::Value)>>,
}

impl PluginEngine {
    /// Initializes shared state, loads default keybinds, restores cached SC root/XML paths,
    /// and starts the persistent `/dev/uinput` worker thread.
    pub fn new() -> Self {
        log_to_file("Plugin Engine initializing (v1.0.0)...", "INFO");
        let resolved = Arc::new(DashMap::new());
        let defaults = get_sc_defaults();
        for r in defaults.iter() {
            resolved.insert(r.key().clone(), r.value().clone());
        }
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
            mapping_active: Arc::new(AtomicBool::new(false)),
            watcher_interval: Arc::new(AtomicU64::new(30)),
            watcher_notify: Arc::new(Notify::new()),
            cached_scan: RwLock::new(None),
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

    /// Returns a cached system scan if it is less than 5 seconds old (preventing burst scans
    /// when multiple buttons/tabs request status simultaneously), or runs a fresh scan when forced.
    pub async fn get_scan(&self, force: bool) -> serde_json::Value {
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

    /// Records a categorized event to both the UI's ring-buffered activity log and `plugin.log`.
    pub fn add_activity(&self, cat: &str, msg: &str) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let formatted = format!("[{}] [INFO] [{}] {}", now, cat, msg);

        let mut list = self.global_activity.entry("logs".into()).or_default();
        list.push(formatted);
        if list.len() > 30 {
            list.remove(0);
        }

        log_to_file(&format!("[{}] {}", cat, msg), "INFO");
    }

    /// Searches standard portable Wine / LUG Helper / Lutris paths under `$HOME` (and the
    /// configured `sc_root` if present) for Star Citizen's `actionmaps.xml`.
    pub fn auto_detect_actionmaps(&self) -> Option<String> {
        self.add_activity("SCAN", "Automatic file search initiated.");
        let rel_xml = "drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/Profiles/default/actionmaps.xml";
        let mut paths: Vec<String> = Vec::new();

        if let Some(root) = self.sc_root.get("root") {
            let r = root.value();
            if !r.is_empty() {
                paths.push(format!("{}/{}", r.trim_end_matches('/'), rel_xml));
            }
        }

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

    /// Re-parses `actionmaps.xml` and merges overrides over `default_binds`. Stays silent when
    /// no changes are detected during background watcher ticks.
    pub fn reload_binds(&self, is_startup: bool) {
        if let Some(p) = self.actionmaps_path.get("path") {
            let path = p.value();
            let overrides = parse_actionmaps(path);
            let mut new_binds = Vec::new();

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
                self.add_activity(
                    "WATCHER",
                    &format!("Detected {} updates in {}: {}", new_binds.len(), path, new_binds.join(", ")),
                );
                self.add_activity("FILE", &format!("Mapping file location: {}", path));
            }

            if is_startup || !new_binds.is_empty() {
                self.resolved_binds.clear();
                for r in self.default_binds.iter() {
                    self.resolved_binds.insert(r.key().clone(), r.value().clone());
                }
                for r in overrides.iter() {
                    self.resolved_binds.insert(r.key().clone(), r.value().clone());
                }
            }

            self.mapping_active.store(!overrides.is_empty(), Ordering::SeqCst);
        }
    }

    /// Assigns the lowest available sequential button slot ID (e.g. `CZB-00`, `CKB-01`).
    pub fn assign_id(&self, instance_id: &str, prefix: &str, map: &DashMap<String, String>) -> String {
        if let Some(id) = map.get(instance_id) {
            return id.value().clone();
        }
        let mut idx = 0;
        loop {
            let candidate = format!("{}-{:02}", prefix, idx);
            let found = map.iter().any(|r| r.value() == &candidate);
            if !found {
                map.insert(instance_id.to_string(), candidate.clone());
                return candidate;
            }
            idx += 1;
        }
    }

    /// Debounces duplicate rapid key presses within 150ms per button instance.
    pub fn should_debounce(&self, button_id: &String) -> bool {
        let now = SystemTime::now();
        if let Some(last) = self.last_press.get(button_id) {
            if now.duration_since(*last).unwrap_or(Duration::from_secs(0)) < Duration::from_millis(150) {
                return true;
            }
        }
        self.last_press.insert(button_id.clone(), now);
        false
    }

    /// Returns true if we have a valid, existing `actionmaps.xml` file configured.
    pub fn is_path_valid(&self) -> bool {
        if self.mapping_active.load(Ordering::SeqCst) {
            return true;
        }
        if let Some(p) = self.actionmaps_path.get("path") {
            let path = p.value();
            !path.is_empty() && std::path::Path::new(path).exists()
        } else {
            false
        }
    }

    /// Validates that the configured Star Citizen install root contains `RSI Launcher.exe`.
    pub fn is_root_valid(&self) -> bool {
        if let Some(r) = self.sc_root.get("root") {
            let root = r.value();
            if root.is_empty() {
                return false;
            }

            self.add_activity("SCAN", &format!("Validating SC Root: {}", root));
            let true_root = find_true_root(root).unwrap_or_else(|| root.clone());

            let launcher = format!(
                "{}/drive_c/Program Files/Roberts Space Industries/RSI Launcher/RSI Launcher.exe",
                true_root
            );
            if std::path::Path::new(&launcher).exists() {
                self.add_activity("SCAN", "Launcher verified in drive_c.");
                return true;
            }

            let direct_launcher = format!("{}/RSI Launcher.exe", root);
            if std::path::Path::new(&direct_launcher).exists() {
                self.add_activity("SCAN", "Launcher verified in direct folder.");
                return true;
            }

            self.add_activity("SCAN", "Launcher not found in selected path.");
            false
        } else {
            false
        }
    }

    /// Convenience wrapper that collects a fresh live system & Star Citizen telemetry snapshot.
    pub fn get_live_stats(&self) -> serde_json::Value {
        collect_live_stats(self)
    }
}

// --- Shared Button Icon & Toggle Helpers ---

/// Applies a button's custom default icon, or restores its bundled PNG fallback if unset.
pub async fn apply_action_icon(i: &Instance, uuid: &str, img_default: &str) {
    if !img_default.is_empty() {
        let _ = i.set_image(Some(img_default.to_string()), Some(0)).await;
    } else {
        let def = get_default_icon_for_action(uuid);
        if !def.is_empty() {
            let _ = i.set_image(Some(def), Some(0)).await;
        }
    }
}

/// Handles `key_up` / `dial_up` icon restoration, flipping toggle state when `img_toggle` is set.
pub async fn handle_toggle_release(
    engine: &PluginEngine,
    i: &Instance,
    uuid: &str,
    img_default: &str,
    img_toggle: &str,
) {
    let mut toggled = engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
    if !img_toggle.is_empty() {
        *toggled = !*toggled;
    }
    if *toggled && !img_toggle.is_empty() {
        let _ = i.set_image(Some(img_toggle.to_string()), Some(0)).await;
    } else {
        apply_action_icon(i, uuid, img_default).await;
    }
}

// --- Shared Property Inspector Event Router ---

/// Handles messages sent from the shared Settings Overlay tabs (Logs, Permissions, Dependencies,
/// Key Map, Global path pickers) for any action.
pub async fn common_events(
    i: &Instance,
    p: &serde_json::Value,
    e: &Arc<PluginEngine>,
) -> OpenActionResult<()> {
    if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
        if event == "logMessage" {
            if let Some(msg) =
                p.get("payload").and_then(|v| v.get("message")).and_then(|v| v.as_str())
            {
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
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "didReceiveSettings",
                                "payload": { "settings": s }
                            }))
                            .await;
                    }
                }
            }
            "requestGlobalActivity" => {
                let logs = e.global_activity.get("logs").map(|r| r.value().clone()).unwrap_or_default();
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateGlobalActivity",
                        "payload": { "logs": logs }
                    }))
                    .await;
            }
            "requestAllResolvedBinds" => {
                let mut map = serde_json::Map::new();
                for r in e.resolved_binds.iter() {
                    map.insert(r.key().clone(), serde_json::Value::String(r.value().clone()));
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateAllResolvedBinds",
                        "payload": { "binds": map }
                    }))
                    .await;
            }
            "requestLogs" => {
                let log_path = get_log_path();
                let log_size = if let Ok(meta) = std::fs::metadata(&log_path) {
                    let b = meta.len() as f64;
                    if b < 1024.0 {
                        format!("{:.2} B", b)
                    } else if b < 1_048_576.0 {
                        format!("{:.2} KB", b / 1024.0)
                    } else {
                        format!("{:.2} MB", b / 1_048_576.0)
                    }
                } else {
                    "0.00 B".to_string()
                };
                let out = Command::new("tail").arg("-n").arg("2000").arg(&log_path).output().await;
                let logs = match out {
                    Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                    Ok(o) => format!("tail failed: {}", String::from_utf8_lossy(&o.stderr)),
                    Err(err) => format!("Command spawn error: {}", err),
                };
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "sendLogsToUI",
                        "payload": { "logs": logs, "size": log_size }
                    }))
                    .await;
            }
            "deleteLog" => {
                let log_path = get_log_path();
                let _ = std::fs::remove_file(&log_path);
                let _ = std::fs::File::create(&log_path);
                e.add_activity("FILE", "Plugin log cleared and remade by user.");
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "sendLogsToUI",
                        "payload": { "logs": "", "size": "0.00 B" }
                    }))
                    .await;
            }
            "requestReloadBinds" => {
                e.reload_binds(false);
                let mut map = serde_json::Map::new();
                for r in e.resolved_binds.iter() {
                    map.insert(r.key().clone(), serde_json::Value::String(r.value().clone()));
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateAllResolvedBinds",
                        "payload": { "binds": map }
                    }))
                    .await;
            }
            "requestPermissionsStatus" => {
                let force = p
                    .get("payload")
                    .and_then(|v| v.get("force"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let s = e.get_scan(force).await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updatePermissionsUI",
                        "payload": s["permissions"]
                    }))
                    .await;
            }
            "requestPermissionsDetails" => {
                let target = p
                    .get("payload")
                    .and_then(|v| v.get("target"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let (output, explanation, found) = match target {
                    "uinput_mod" => {
                        let out = Command::new("ls").arg("/dev/uinput").output().await;
                        let out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let found = out_str.contains("/dev/uinput");
                        let exp = if found {
                            "/dev/uinput found. Module is loaded."
                        } else {
                            "/dev/uinput not found. Run modprobe command."
                        };
                        (out_str, exp, found)
                    }
                    "input_group" => {
                        let out = Command::new("groups").output().await;
                        let out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let found = out_str.contains("input");
                        let exp = if found {
                            "User is in the 'input' group."
                        } else {
                            "User is missing from 'input' group. Run usermod command."
                        };
                        (out_str, exp, found)
                    }
                    "udev_rules" => {
                        let out = Command::new("ls")
                            .arg("-l")
                            .arg("/etc/udev/rules.d/99-uinput.rules")
                            .output()
                            .await;
                        let mut out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        if out_str.is_empty() {
                            out_str = "ls: cannot access '/etc/udev/rules.d/99-uinput.rules': No such file or directory".to_string();
                        }
                        let found = out_str.contains("99-uinput.rules");
                        let exp = if found {
                            "udev rules file found. Permissions will persist."
                        } else {
                            "udev rules missing. Device permissions will reset on reboot."
                        };
                        (out_str, exp, found)
                    }
                    "executable" => {
                        if let Ok(exe) = std::env::current_exe() {
                            if let Ok(meta) = std::fs::metadata(&exe) {
                                use std::os::unix::fs::PermissionsExt;
                                let mode = meta.permissions().mode();
                                let out_str = format!("Permissions: {:o}", mode);
                                let found = mode & 0o111 != 0;
                                let exp = if found {
                                    "Plugin binary is marked as executable."
                                } else {
                                    "Plugin binary is not executable. Run chmod command."
                                };
                                (out_str, exp, found)
                            } else {
                                (String::new(), "Could not read file metadata.", false)
                            }
                        } else {
                            (String::new(), "Could not determine plugin path.", false)
                        }
                    }
                    _ => (String::new(), "Unknown target.", false),
                };
                e.add_activity("PERM", &format!("Check {}: {}", target, output));
                e.add_activity("PERM", explanation);
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "permissionsDetailsResult",
                        "payload": {
                            "target": target,
                            "output": output,
                            "explanation": explanation,
                            "found": found
                        }
                    }))
                    .await;
            }
            "requestDependencyStatus" => {
                let force = p
                    .get("payload")
                    .and_then(|v| v.get("force"))
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let s = e.get_scan(force).await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateDependencyStatus",
                        "payload": s["dependencies"]
                    }))
                    .await;
            }
            "requestDependencyDetails" => {
                let target = p
                    .get("payload")
                    .and_then(|v| v.get("target"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let (output, explanation, found) = match target {
                    "kdialog" => {
                        let k_out = Command::new("which").arg("kdialog").output().await;
                        let z_out = Command::new("which").arg("zenity").output().await;
                        let k_str = k_out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let z_str = z_out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let out_str = if !k_str.is_empty() { k_str } else { z_str };
                        let found = !out_str.is_empty();
                        let exp = if found {
                            "File dialog tool found. The plugin can open file/folder pickers."
                        } else {
                            "Neither kdialog nor zenity found. Install one via your distro's package manager."
                        };
                        (out_str, exp, found)
                    }
                    "imagemagick" => {
                        let out = Command::new("which").arg("convert").output().await;
                        let out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let found = !out_str.is_empty();
                        let exp = if found {
                            "ImageMagick found. Icon resizing and processing is enabled."
                        } else {
                            "ImageMagick not found. Install 'imagemagick' via your distro's package manager."
                        };
                        (out_str, exp, found)
                    }
                    "uinput" => {
                        let out = Command::new("ls").arg("-l").arg("/dev/uinput").output().await;
                        let mut out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        if out_str.is_empty() {
                            out_str =
                                "ls: cannot access '/dev/uinput': No such file or directory".to_string();
                        }
                        let found = out_str.contains("/dev/uinput");
                        let exp = if found {
                            "/dev/uinput exists. Keyboard driver is active and ready to simulate keys."
                        } else {
                            "/dev/uinput missing. The plugin cannot type. Verify module loading."
                        };
                        (out_str, exp, found)
                    }
                    _ => (String::new(), "Unknown target.", false),
                };
                e.add_activity("DEPS", &format!("Check {}: {}", target, output));
                e.add_activity("DEPS", explanation);
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "dependencyDetailsResult",
                        "payload": {
                            "target": target,
                            "output": output,
                            "explanation": explanation,
                            "found": found
                        }
                    }))
                    .await;
            }
            "requestPathStatus" => {
                let valid = e.is_path_valid();
                let root_valid = e.is_root_valid();
                let path = e.actionmaps_path.get("path").map(|r| r.value().clone()).unwrap_or_default();
                let root = e.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                let wine_bin = resolve_wine_command(&root);
                if valid
                    && p.get("payload")
                        .and_then(|v| v.get("manual"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                {
                    e.add_activity("FILE", &format!("Path validated: {}", path));
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updatePathStatus",
                        "payload": {
                            "valid": valid,
                            "root_valid": root_valid,
                            "path": path,
                            "root": root,
                            "wine_bin": wine_bin
                        }
                    }))
                    .await;
            }
            "openFilePicker" => {
                e.add_activity("FILE", "Opening system file picker...");
                let picker = if Command::new("which")
                    .arg("kdialog")
                    .output()
                    .await
                    .map(|o| o.status.success())
                    .unwrap_or(false)
                {
                    Some(
                        Command::new("kdialog")
                            .arg("--getopenfilename")
                            .arg(".")
                            .arg("actionmaps.xml")
                            .output()
                            .await,
                    )
                } else if Command::new("which")
                    .arg("zenity")
                    .output()
                    .await
                    .map(|o| o.status.success())
                    .unwrap_or(false)
                {
                    Some(
                        Command::new("zenity")
                            .arg("--file-selection")
                            .arg("--title=Select actionmaps.xml")
                            .output()
                            .await,
                    )
                } else {
                    None
                };
                if let Some(Ok(out)) = picker {
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !path.is_empty() {
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "filePickerResult",
                                "payload": { "path": path }
                            }))
                            .await;
                    }
                }
            }
            "openFolderPicker" => {
                e.add_activity("FILE", "Opening system folder picker...");
                let picker = if Command::new("which")
                    .arg("kdialog")
                    .output()
                    .await
                    .map(|o| o.status.success())
                    .unwrap_or(false)
                {
                    Some(Command::new("kdialog").arg("--getexistingdirectory").arg(".").output().await)
                } else if Command::new("which")
                    .arg("zenity")
                    .output()
                    .await
                    .map(|o| o.status.success())
                    .unwrap_or(false)
                {
                    Some(
                        Command::new("zenity")
                            .arg("--file-selection")
                            .arg("--directory")
                            .arg("--title=Select Star Citizen Root")
                            .output()
                            .await,
                    )
                } else {
                    None
                };
                if let Some(Ok(out)) = picker {
                    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    if !path.is_empty() {
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "folderPickerResult",
                                "payload": { "path": path }
                            }))
                            .await;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}
