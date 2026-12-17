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
//!     `kdialog`/`zenity`/XDG Portal, `pactl`) and caches the result for 5 seconds so opening the
//!     settings menu doesn't spam your PC with duplicate checks.
//!   - It contains ONE shared icon/toggle helper used by all buttons so icons behave identically.
//!   - `common_events()` answers every message sent by the Settings gear overlay (Debug Log,
//!     Key Map, Permissions, Dependencies, Global file/folder pickers).
//!
//! FOR FUTURE AIs:
//! - `PluginEngine` is wrapped in `Arc<PluginEngine>` and shared across all 9 registered
//!   `Action` structs, `GlobalHandler`, and the background `actionmaps.xml` watcher task.
//! - Every `Action::send_to_plugin` MUST fall through to `common_events(i, p, &self.engine)`
//!   so the shared Settings gear overlay works identically on every button and dial.
//! - Use `apply_action_icon()` and `handle_toggle_release()` instead of duplicating image logic.

use crate::audio_control::AppInfo;
use crate::input::InputWorker;
use crate::keybinds::{get_sc_defaults, parse_actionmaps};
use crate::models::{
    AppVolumeSettings, CitizenKeySettings, CustomKeySettings, GroupSettings, PageNavSettings,
    ScrollWheelSettings, StartGameSettings, StatisticsSettings, TaskKillSettings, WorkJob,
};
use crate::pages::{
    apply_deck_preset, build_deck_map_snapshot, clear_slot_on_active_page, compute_step_preview,
    copy_virtual_slot_to_page, create_linux_citizen_profile, deck_map_clear_slot,
    deck_map_toggle_pin, delete_section, delete_single_page, detect_device_hardware_counts,
    export_device_deck_json, extract_profile_name_from_instance_id, fill_empty_opendeck_keys,
    get_active_page, get_device_deck_snapshot, get_section_page_count, get_yielded_pinned_arrow,
    import_device_deck_json, parse_device_and_slot, render_empty_virtual_slot_svg,
    render_page_dial_svg, render_page_step_icon_svg, resolve_universal_slot_for_page,
    save_slot_settings_for_active_page, set_active_page, set_home_pages, set_section_icon,
    set_slot_pinned_live, swap_virtual_slots, upsert_section,
};
use crate::paths::{
    auto_discover_sc_root, build_channel_actionmaps_path, clear_log_file, detect_install_commands,
    detect_linux_distro, detect_sc_channels, find_in_path, find_running_sc_process, find_true_root,
    get_default_icon_for_action, get_oled_icon_for_action, get_plugin_version, host_command_exists,
    infer_channel_from_path,
    load_channel_from_cache, load_path_from_cache, load_root_from_cache, log_event, log_to_file,
    prune_log_file, read_log_tail, redact_home_path, resolve_wine_command, save_channel_to_cache,
    save_path_to_cache, save_root_to_cache, STANDARD_SC_CHANNELS,
};
use crate::picker::{
    check_xdg_portal_available, open_native_picker, read_image_as_data_uri, PickerKind,
    PickerOutcome,
};
use crate::stats::{collect_live_stats_async, update_stat_button_ui};
use dashmap::DashMap;
use openaction::{Instance, OpenActionResult};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tokio::process::Command;
use tokio::sync::RwLock;

// --- System Permissions & Dependencies Scanning ---
// Each helper returns true if that Linux prerequisite is ready for the plugin to work.

/// Checks if the Linux kernel's virtual keyboard/mouse device (`/dev/uinput`) exists.
fn check_uinput_module() -> bool {
    std::path::Path::new("/dev/uinput").exists()
}

/// Checks if the current Linux user belongs to the `input` group OR already has direct RW access
/// to `/dev/uinput` (e.g. via `TAG+="uaccess"` ACLs on Fedora, Bazzite, Ubuntu, or NixOS).
fn check_input_group() -> bool {
    if std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/uinput")
        .is_ok()
    {
        return true;
    }
    if let Ok(out) = std::process::Command::new("groups").output() {
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .any(|g| g == "input")
    } else {
        false
    }
}

/// Reads the current plugin's parent PID (OpenDeck) from `/proc/self/stat`.
fn get_parent_pid() -> Option<u32> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let after_comm = stat.rsplit_once(')')?.1;
    // Fields after `)`: state (0), ppid (1)
    after_comm.split_whitespace().nth(1)?.parse::<u32>().ok()
}

/// Resolves a verified relaunchable OpenDeck executable (`$APPIMAGE` -> `/proc/<ppid>/exe` -> `PATH`)
/// plus the exact parent PID so AppImage, `/usr/bin/opendeck`, and custom installs reload cleanly
/// without ever killing OpenDeck if no relaunch binary can be verified!
fn resolve_opendeck_relaunch() -> Option<(String, Option<u32>)> {
    let ppid = get_parent_pid().filter(|&p| p > 1);
    if let Ok(appimage) = std::env::var("APPIMAGE") {
        let trimmed = appimage.trim();
        if !trimmed.is_empty() && std::path::Path::new(trimmed).is_file() {
            return Some((trimmed.to_string(), ppid));
        }
    }
    if let Some(p) = ppid {
        if let Ok(exe) = std::fs::read_link(format!("/proc/{}/exe", p)) {
            let s = exe.to_string_lossy().into_owned();
            // Skip ephemeral AppImage FUSE mountpoints (`/tmp/.mount_*`) and deleted binaries
            if !s.starts_with("/tmp/.mount_")
                && !s.ends_with(" (deleted)")
                && s.to_lowercase().contains("opendeck")
                && std::path::Path::new(&s).is_file()
            {
                return Some((s, Some(p)));
            }
        }
    }
    find_in_path("opendeck").map(|bin| (bin, ppid))
}

/// Checks if a persistent udev rule exists OR if `/dev/uinput` is already readable & writable by
/// the current user (covers Fedora/Bazzite/Ubuntu setups using `uaccess` ACLs or custom rule names).
fn check_udev_rules() -> bool {
    if std::path::Path::new("/etc/udev/rules.d/99-uinput.rules").exists() {
        return true;
    }
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/uinput")
        .is_ok()
}

/// Detects whether OpenDeck/this plugin is running inside a Flatpak sandbox by checking
/// `/.flatpak-info`, returning the exact Flatpak application ID (e.g. `"me.amankhanna.opendeck"`).
///
/// FOR HUMANS:
/// Flatpak sandboxes block `/dev/uinput` and host game launchers by default, so detecting Flatpak
/// lets the Permissions tab display tailored override instructions and troubleshooting tips.
fn detect_flatpak_app_id() -> Option<String> {
    let info_path = std::path::Path::new("/.flatpak-info");
    if !info_path.exists() {
        return None;
    }
    if let Ok(content) = std::fs::read_to_string(info_path) {
        let mut in_app_section = false;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                in_app_section = trimmed == "[Application]";
                continue;
            }
            if in_app_section {
                if let Some(name) = trimmed.strip_prefix("name=") {
                    let clean = name.trim();
                    if !clean.is_empty() {
                        return Some(clean.to_string());
                    }
                }
            }
        }
    }
    Some("me.amankhanna.opendeck".to_string())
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

/// Executes a full Linux system check for file pickers (XDG Desktop Portal, kdialog, zenity, yad),
/// audio control (`pactl`), `/dev/uinput`, user groups, udev rules, executable bit, Flatpak sandbox
/// overrides, and distro-appropriate install commands.
pub async fn perform_scan() -> serde_json::Value {
    let portal_ok = check_xdg_portal_available().await;
    let k_path = find_in_path("kdialog");
    let z_path = find_in_path("zenity");
    let y_path = find_in_path("yad");
    let pactl_path = find_in_path("pactl");
    let pactl_host_ok = pactl_path.is_some() || host_command_exists("pactl");

    let uinput_mod = check_uinput_module();
    let input_grp = check_input_group();
    let udev_r = check_udev_rules();
    let exec_b = check_executable_bit();
    let flatpak_app_id = detect_flatpak_app_id();
    let is_flatpak = flatpak_app_id.is_some();
    let flatpak_device_ok = if is_flatpak {
        std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/uinput")
            .is_ok()
    } else {
        true
    };
    let flatpak_host_ok = if is_flatpak {
        Command::new("flatpak-spawn")
            .args(["--host", "true"])
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false)
    } else {
        true
    };
    let distro = detect_linux_distro();
    let (pkg_mgr, cmd_kdialog, cmd_pactl) = detect_install_commands();

    let kdialog = k_path.is_some();
    let zenity = z_path.is_some();
    let yad = y_path.is_some();
    let pactl = pactl_host_ok;

    let mut dep_logs = Vec::new();
    dep_logs.push(serde_json::json!({"text": format!("[DEP] Detected OS: {} (pkg: {})", distro, pkg_mgr)}));
    dep_logs.push(serde_json::json!({"text": format!("[DEP] File pickers -> xdg-portal: {}, kdialog: {}, zenity: {}, yad: {}", portal_ok, kdialog, zenity, yad)}));
    if let Some(p) = &k_path {
        dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", p)}));
    }
    if let Some(p) = &z_path {
        dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", p)}));
    }

    dep_logs.push(serde_json::json!({"text": format!("[DEP] Scanning audio control (pactl)... ({})", pactl)}));
    if let Some(p) = &pactl_path {
        dep_logs.push(serde_json::json!({"text": format!("[DEP] Output: {}", p)}));
    }

    let mut perm_logs = Vec::new();
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking user groups for 'input'... ({})", input_grp)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking udev rules at /etc/udev/rules.d/99-uinput.rules... ({})", udev_r)}));
    perm_logs.push(serde_json::json!({"text": format!("[PERM] Checking executable bit for plugin... ({})", exec_b)}));
    if let Some(ref fp_id) = flatpak_app_id {
        perm_logs.push(serde_json::json!({
            "text": format!(
                "[PERM] Flatpak sandbox detected ({}) -> device_uinput={}, host_bridge={}. See Flatpak tab.",
                fp_id, flatpak_device_ok, flatpak_host_ok
            )
        }));
    }

    serde_json::json!({
        "permissions": {
            "uinput_module": uinput_mod,
            "input_group": input_grp,
            "udev_rules": udev_r,
            "executable": exec_b,
            "is_flatpak": is_flatpak,
            "flatpak_app_id": flatpak_app_id.unwrap_or_else(|| "me.amankhanna.opendeck".to_string()),
            "flatpak_device_ok": flatpak_device_ok,
            "flatpak_host_ok": flatpak_host_ok,
            "logs": perm_logs
        },
        "dependencies": {
            "kdialog": portal_ok || kdialog || zenity || yad,
            "xdg_portal": portal_ok,
            "pactl": pactl,
            "distro": distro,
            "pkg_manager": pkg_mgr,
            "install_cmds": { "kdialog": cmd_kdialog, "pactl": cmd_pactl },
            "logs": dep_logs
        }
    })
}

/// Tracks live hardware slot appearance/disappearance per device so switching OpenDeck profiles
/// (e.g. `Default` -> `Linux Citizen`) or launching OpenDeck fresh ALWAYS lands cleanly on Home!
///
/// FOR FUTURE AIs:
/// Guarded by a single `std::sync::Mutex` so concurrent `will_appear` bursts on profile switch
/// serialize cleanly and never race `register_or_load_slot` before `set_active_page(..., "home")`.
#[derive(Default)]
struct ProfileLifecycleState {
    live_slots: std::collections::HashMap<String, std::collections::HashSet<String>>,
    last_profile: std::collections::HashMap<String, String>,
    reset_armed: std::collections::HashSet<String>,
}

// --- Shared Plugin State ---

pub struct PluginEngine {
    pub worker: Arc<InputWorker>,
    pub actionmaps_path: DashMap<String, String>,
    pub sc_root: DashMap<String, String>,
    /// Active Star Citizen release channel (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`, etc.).
    pub sc_channel: DashMap<String, String>,
    /// Monotonic counter used to tag Timed Hold releases so an older timer never cancels a newer hold.
    pub hold_token_counter: AtomicU64,
    pub resolved_binds: Arc<DashMap<String, String>>,
    pub default_binds: DashMap<String, String>,
    pub last_press: DashMap<String, SystemTime>,
    pub citizen_ids: DashMap<String, String>,
    pub custom_ids: DashMap<String, String>,
    pub group_ids: DashMap<String, String>,
    pub task_kill_ids: DashMap<String, String>,
    pub start_game_ids: DashMap<String, String>,
    pub page_nav_ids: DashMap<String, String>,
    pub stats_ids: DashMap<String, String>,
    pub avol_ids: DashMap<String, String>,
    pub swd_ids: DashMap<String, String>,
    pub toggle_states: DashMap<String, bool>,
    /// Tracks independent press/toggle alternation & latch state for Custom Dial Control (`CDC-##`).
    pub dial_toggle_states: DashMap<String, bool>,
    pub cached_nickname: Arc<DashMap<String, String>>,
    pub last_net_bytes: Arc<DashMap<String, (u64, u64, SystemTime)>>,
    pub global_activity: Arc<DashMap<String, Vec<String>>>,
    pub mapping_active: Arc<AtomicBool>,
    pub cached_scan: RwLock<Option<(SystemTime, serde_json::Value)>>,
    /// Tracks last-modified timestamp of `actionmaps.xml` so idle watcher ticks skip parsing.
    pub actionmaps_mtime: DashMap<String, SystemTime>,
    /// Shared telemetry snapshot (1.5s TTL) so multiple Statistics buttons share one async sample.
    pub cached_stats: RwLock<Option<(SystemTime, serde_json::Value)>>,
    /// Tracks last rendered SVG key per Statistics button to skip redundant base64 sends.
    pub last_stat_renders: DashMap<String, String>,
    /// Short-lived (2s) cache of matched PipeWire/PulseAudio streams per dial for fast spinning.
    pub cached_audio_apps: DashMap<String, (SystemTime, Vec<AppInfo>)>,
    /// Live `AppVolumeSettings` per active Volume Dial instance so our 2.5s background monitor can
    /// automatically detect closed/reopened apps (e.g. Firefox) and grey out / reconnect live!
    pub avol_settings: DashMap<String, AppVolumeSettings>,
    /// Deduplication key per Volume Dial instance (`(connected, vol, muted, preset, title, vol_vis, img_len)`)
    /// so idle background audio polls send ZERO redundant `setImage` frames.
    pub last_avol_renders: DashMap<String, (bool, i32, bool, String, bool, bool, usize)>,
    /// Tracks `(root_path, is_valid)` so `is_root_valid()` only logs when status actually changes.
    pub last_validated_root: DashMap<String, (String, bool)>,
    /// Tracks the last Start Star Citizen launch timestamp to enforce a 10-second duplicate-launch cooldown.
    pub last_game_launch: DashMap<String, SystemTime>,
    /// Short-lived guard preventing echoed `did_receive_settings` during virtual page swaps from
    /// overwriting the target page's saved settings.
    pub page_swap_guard: DashMap<String, SystemTime>,
    /// Per-dial signed detent accumulator `(accumulated_ticks, last_tick_time)` for Page Dial
    /// Control sensitivity so turning a dial requires `page_dial_sensitivity` (1–6) clicks per page.
    pub page_dial_accum: DashMap<String, (i32, SystemTime)>,
    /// Tracks last painted auto-end mode (`true` = End Star Citizen, `false` = Start Star Citizen)
    /// per active Start Game key so the 2.5s background monitor sends zero redundant `setImage` frames.
    pub last_start_game_mode: DashMap<String, bool>,
    /// Records the timestamp when a `key_down` flipped the active virtual page on `instance_id`.
    /// Checked on `key_up` so releasing the button does NOT trigger the NEW page's button or
    /// flip its `img_toggle` state!
    pub page_flipped_on_down: DashMap<String, SystemTime>,
    /// Records when a `StartGame` key executed its Auto-End branch on `key_down` so `key_up`
    /// won't flip `img_toggle` if Star Citizen exits in <80ms before the finger lifts.
    pub auto_end_pressed: DashMap<String, SystemTime>,
    /// Serialized per-device profile lifecycle tracker ensuring profile switches & startup always
    /// open on `"home"` (Home Page 1) with zero async `will_appear` races.
    profile_lifecycle: std::sync::Mutex<ProfileLifecycleState>,
}

impl PluginEngine {
    /// Initializes shared state, enforces 7-day / 100 MB log retention, loads default keybinds,
    /// restores cached SC root/XML paths (or auto-discovers standard Linux SC installs on first run),
    /// and starts the persistent `/dev/uinput` worker thread.
    pub fn new() -> Self {
        prune_log_file();
        log_to_file(&format!("Plugin Engine initializing (v{})...", get_plugin_version()), "INFO");
        let resolved = Arc::new(DashMap::new());
        let defaults = get_sc_defaults();
        for r in defaults.iter() {
            resolved.insert(r.key().clone(), r.value().clone());
        }
        let activity = Arc::new(DashMap::new());
        activity.insert("logs".into(), Vec::new());

        let mut cached_path = load_path_from_cache();
        let mut cached_root = load_root_from_cache();
        let mut auto_discovered_root = false;
        if cached_root.is_empty() {
            if let Some(found_root) = auto_discover_sc_root() {
                cached_root = found_root.clone();
                save_root_to_cache(&found_root);
                auto_discovered_root = true;
            }
        }
        let cached_channel = infer_channel_from_path(&cached_path)
            .unwrap_or_else(load_channel_from_cache);

        let engine = Self {
            worker: Arc::new(InputWorker::new(resolved.clone())),
            actionmaps_path: DashMap::new(),
            sc_root: DashMap::new(),
            sc_channel: DashMap::new(),
            hold_token_counter: AtomicU64::new(1),
            resolved_binds: resolved,
            default_binds: defaults,
            last_press: DashMap::new(),
            citizen_ids: DashMap::new(),
            custom_ids: DashMap::new(),
            group_ids: DashMap::new(),
            task_kill_ids: DashMap::new(),
            start_game_ids: DashMap::new(),
            page_nav_ids: DashMap::new(),
            stats_ids: DashMap::new(),
            avol_ids: DashMap::new(),
            swd_ids: DashMap::new(),
            toggle_states: DashMap::new(),
            dial_toggle_states: DashMap::new(),
            cached_nickname: Arc::new(DashMap::new()),
            last_net_bytes: Arc::new(DashMap::new()),
            global_activity: activity,
            mapping_active: Arc::new(AtomicBool::new(false)),
            cached_scan: RwLock::new(None),
            actionmaps_mtime: DashMap::new(),
            cached_stats: RwLock::new(None),
            last_stat_renders: DashMap::new(),
            cached_audio_apps: DashMap::new(),
            avol_settings: DashMap::new(),
            last_avol_renders: DashMap::new(),
            last_validated_root: DashMap::new(),
            last_game_launch: DashMap::new(),
            page_swap_guard: DashMap::new(),
            page_dial_accum: DashMap::new(),
            last_start_game_mode: DashMap::new(),
            page_flipped_on_down: DashMap::new(),
            auto_end_pressed: DashMap::new(),
            profile_lifecycle: std::sync::Mutex::new(ProfileLifecycleState::default()),
        };

        engine.sc_channel.insert("channel".into(), cached_channel.clone());

        if !cached_root.is_empty() {
            engine.sc_root.insert("root".into(), cached_root.clone());
            if auto_discovered_root {
                engine.add_activity("FILE", &format!("Auto-discovered Star Citizen install root: {} (channel={})", cached_root, cached_channel));
            } else {
                engine.add_activity("FILE", &format!("Loaded SC root from cache: {} (channel={})", cached_root, cached_channel));
            }
        }

        if cached_path.is_empty() || !std::path::Path::new(&cached_path).exists() {
            if let Some(detected) = engine.auto_detect_actionmaps() {
                cached_path = detected;
                save_path_to_cache(&cached_path);
                if let Some(ch) = infer_channel_from_path(&cached_path) {
                    engine.sc_channel.insert("channel".into(), ch.clone());
                    save_channel_to_cache(&ch);
                }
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

    /// Records that `instance_id` appeared on hardware (`will_appear`).
    ///
    /// FOR HUMANS:
    /// Whenever OpenDeck boots or you switch profiles (e.g. from `Default` into `Linux Citizen`,
    /// even if `Default` has zero Linux Citizen buttons), this resets the virtual deck straight to
    /// **Home Page 1 (`"home"`)** before any key or dial loads — so you never land mid-category!
    /// Editing/adding a single key while already inside a category keeps your current page intact.
    pub fn note_slot_appeared(&self, instance_id: &str) {
        let (device_id, _) = parse_device_and_slot(instance_id);
        let profile_name = extract_profile_name_from_instance_id(instance_id);
        let mut st = self.profile_lifecycle.lock().unwrap_or_else(|e| e.into_inner());
        let was_armed = st.reset_armed.remove(&device_id);
        let switched_profile = st
            .last_profile
            .insert(device_id.clone(), profile_name.clone())
            .as_deref()
            != Some(profile_name.as_str());
        st.live_slots
            .entry(device_id.clone())
            .or_default()
            .insert(instance_id.to_string());
        if was_armed || switched_profile {
            if get_active_page(&device_id) != "home" {
                set_active_page(&device_id, "home");
            }
            log_event(
                "BACKEND",
                "PAGE",
                "INFO",
                &format!(
                    "Profile '{}' activated on '{}' -> starting on Home ('home')",
                    profile_name, device_id
                ),
            );
        }
    }

    /// Records that `instance_id` disappeared from hardware (`will_disappear`).
    /// Once the last live Linux Citizen slot on `device_id` disappears (e.g. switching to a profile
    /// with zero Linux Citizen buttons), arms a Home reset for the next profile activation.
    pub fn note_slot_disappeared(&self, instance_id: &str) {
        let (device_id, _) = parse_device_and_slot(instance_id);
        let mut st = self.profile_lifecycle.lock().unwrap_or_else(|e| e.into_inner());
        let now_empty = if let Some(set) = st.live_slots.get_mut(&device_id) {
            set.remove(instance_id);
            set.is_empty()
        } else {
            false
        };
        if now_empty {
            st.reset_armed.insert(device_id);
        }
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

        let ok = |v: &serde_json::Value| if v.as_bool().unwrap_or(false) { "OK" } else { "MISSING" };
        let p = &fresh["permissions"];
        let d = &fresh["dependencies"];
        let perm_all = p["uinput_module"].as_bool().unwrap_or(false)
            && p["input_group"].as_bool().unwrap_or(false)
            && p["udev_rules"].as_bool().unwrap_or(false)
            && p["executable"].as_bool().unwrap_or(false);
        log_event(
            "BACKEND",
            "PERM",
            if perm_all { "INFO" } else { "WARN" },
            &format!(
                "Permissions scan -> uinput={}, input_group={}, udev_rules={}, executable={}",
                ok(&p["uinput_module"]),
                ok(&p["input_group"]),
                ok(&p["udev_rules"]),
                ok(&p["executable"]),
            ),
        );
        let deps_all = d["kdialog"].as_bool().unwrap_or(false)
            && d["pactl"].as_bool().unwrap_or(false);
        log_event(
            "BACKEND",
            "DEPS",
            if deps_all { "INFO" } else { "WARN" },
            &format!(
                "Dependencies scan ({} / {}) -> file_picker={}, pactl={}",
                d["distro"].as_str().unwrap_or("Linux"),
                d["pkg_manager"].as_str().unwrap_or("unknown"),
                ok(&d["kdialog"]),
                ok(&d["pactl"]),
            ),
        );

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

        log_event("BACKEND", cat, "INFO", msg);
    }

    /// Searches standard portable Wine / LUG Helper / Lutris paths under `$HOME` (and the
    /// configured `sc_root` if present) for Star Citizen's `actionmaps.xml`, checking the active
    /// release channel first and then falling back through `LIVE`, `PTU`, `EPTU`, and `TECH-PREVIEW`.
    pub fn auto_detect_actionmaps(&self) -> Option<String> {
        self.add_activity("SCAN", "Automatic file search initiated.");
        let active_ch = self.get_active_channel();
        let mut channels = vec![active_ch];
        for ch in STANDARD_SC_CHANNELS {
            if !channels.iter().any(|c| c.eq_ignore_ascii_case(ch)) {
                channels.push(ch.to_string());
            }
        }

        let mut candidate_roots: Vec<String> = Vec::new();
        if let Some(root) = self.sc_root.get("root") {
            let r = root.value();
            if !r.is_empty() {
                candidate_roots.push(r.clone());
            }
        }
        if let Some(home) = dirs::home_dir() {
            let h = home.to_string_lossy();
            candidate_roots.push(format!("{}/.wine", h));
            candidate_roots.push(format!("{}/Games/star-citizen", h));
            candidate_roots.push(format!("{}/Games/star-citizen/star-citizen", h));
        }

        for r in &candidate_roots {
            for ch in &channels {
                let p = build_channel_actionmaps_path(r, ch);
                self.add_activity("SCAN", &format!("Checking location: {}", p));
                if std::path::Path::new(&p).exists() {
                    self.add_activity("SCAN", &format!("Found mapping file at {}", p));
                    return Some(p);
                }
            }
        }
        self.add_activity("SCAN", "Auto-detect found no files. Set Install Root in Global Settings.");
        None
    }

    /// Returns the currently selected Star Citizen channel (`"LIVE"`, `"PTU"`, `"EPTU"`, etc.).
    pub fn get_active_channel(&self) -> String {
        self.sc_channel
            .get("channel")
            .map(|r| r.value().clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "LIVE".to_string())
    }

    /// Switches the active Star Citizen channel (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`, etc.),
    /// updates the derived `actionmaps.xml` path from `sc_root`, clears cached `Game.log` nickname
    /// and mtime, and immediately re-parses keybinds for the new channel.
    ///
    /// FOR HUMANS:
    /// Lets you flip between LIVE and PTU/EPTU in one click from Global Settings without
    /// having to browse through `drive_c` folders every patch cycle.
    pub fn switch_channel(&self, channel: &str) -> (String, bool) {
        let clean = if channel.trim().is_empty() { "LIVE" } else { channel.trim() };
        self.sc_channel.insert("channel".into(), clean.to_string());
        save_channel_to_cache(clean);

        let root = self.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
        if root.is_empty() {
            self.add_activity(
                "CONFIG",
                &format!("Channel set to {} (set Install Root to auto-link actionmaps.xml).", clean),
            );
            return (String::new(), false);
        }

        let new_xml = build_channel_actionmaps_path(&root, clean);
        let exists = std::path::Path::new(&new_xml).exists();
        self.actionmaps_path.insert("path".into(), new_xml.clone());
        save_path_to_cache(&new_xml);
        self.actionmaps_mtime.clear();
        self.cached_nickname.clear();

        if exists {
            self.add_activity("CONFIG", &format!("Switched SC channel -> {} (linked {})", clean, new_xml));
        } else {
            self.add_activity(
                "CONFIG",
                &format!("Switched SC channel -> {} (actionmaps.xml not found yet; using SC defaults)", clean),
            );
        }
        self.reload_binds(false);
        (new_xml, exists)
    }

    /// Executes a button press according to its configured `hold_mode`:
    /// - `"tap"` (default): Standard 50ms press + release via `WorkJob::Single`.
    /// - `"hold"`: Presses and holds `/dev/uinput` down until `release_live_hold()` is called on `key_up`.
    /// - `"timed"`: Presses `/dev/uinput` down and spawns a non-blocking async timer to release after
    ///   `hold_duration_ms` (clamped 50..=30000ms), so other buttons stay responsive during the hold!
    pub fn dispatch_key_press(
        &self,
        instance_id: &str,
        identifier: &str,
        sequence: &str,
        hold_mode: &str,
        hold_duration_ms: u64,
    ) {
        match hold_mode {
            "hold" => {
                let tok = self.hold_token_counter.fetch_add(1, Ordering::Relaxed);
                let hold_key = format!("live:{}", instance_id);
                log_event(
                    "BACKEND",
                    "KEY",
                    "INFO",
                    &format!("{} LIVE HOLD DOWN -> seq='{}'", identifier, sequence),
                );
                let _ = self.worker.tx.send(WorkJob::PressDown {
                    hold_key,
                    token: tok,
                    sequence: sequence.to_string(),
                });
            }
            "timed" => {
                let dur_ms = hold_duration_ms.clamp(50, 30_000);
                let tok = self.hold_token_counter.fetch_add(1, Ordering::Relaxed);
                let hold_key = format!("timed:{}", instance_id);
                log_event(
                    "BACKEND",
                    "KEY",
                    "INFO",
                    &format!("{} TIMED HOLD ({}ms) -> seq='{}'", identifier, dur_ms, sequence),
                );
                let _ = self.worker.tx.send(WorkJob::PressDown {
                    hold_key: hold_key.clone(),
                    token: tok,
                    sequence: sequence.to_string(),
                });
                let tx = self.worker.tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(dur_ms)).await;
                    let _ = tx.send(WorkJob::ReleaseUp {
                        hold_key,
                        token: Some(tok),
                    });
                });
            }
            _ => {
                let _ = self.worker.tx.send(WorkJob::Single(sequence.to_string()));
            }
        }
    }

    /// Releases any active real-time `"hold"` keys owned by `instance_id` (safe no-op if none held).
    /// Always called on `key_up`, `dial_up`, and `will_disappear` so keys can never get stuck down!
    pub fn release_live_hold(&self, instance_id: &str) {
        let hold_key = format!("live:{}", instance_id);
        let _ = self.worker.tx.send(WorkJob::ReleaseUp {
            hold_key,
            token: None,
        });
    }

    /// Holds a key continuously across rapid dial rotation ticks without stuttering, releasing it
    /// automatically `release_after_ms` after the last rotation tick stops.
    pub fn dispatch_continuous_hold(
        &self,
        hold_key: &str,
        identifier: &str,
        sequence: &str,
        release_after_ms: u64,
    ) {
        let tok = self.hold_token_counter.fetch_add(1, Ordering::Relaxed);
        let hk = hold_key.to_string();
        let _ = self.worker.tx.send(WorkJob::PressDown {
            hold_key: hk.clone(),
            token: tok,
            sequence: sequence.to_string(),
        });
        let _ = identifier;
        let tx = self.worker.tx.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(release_after_ms)).await;
            let _ = tx.send(WorkJob::ReleaseUp {
                hold_key: hk,
                token: Some(tok),
            });
        });
    }

    /// Releases an arbitrary named hold key (used for dial rotation/latch cleanup on `will_disappear`).
    pub fn release_named_hold(&self, hold_key: &str) {
        let _ = self.worker.tx.send(WorkJob::ReleaseUp {
            hold_key: hold_key.to_string(),
            token: None,
        });
    }

    /// Re-parses `actionmaps.xml` and merges overrides over `default_binds`.
    /// Checks the file's `modified()` timestamp first so idle watcher ticks cost a single
    /// `stat()` syscall with zero file reads or XML parsing when nothing changed.
    pub fn reload_binds(&self, is_startup: bool) {
        if let Some(p) = self.actionmaps_path.get("path") {
            let path = p.value();
            if !is_startup {
                if let Ok(meta) = std::fs::metadata(path) {
                    if let Ok(mtime) = meta.modified() {
                        if self
                            .actionmaps_mtime
                            .get(path)
                            .map(|prev| *prev.value() == mtime)
                            .unwrap_or(false)
                        {
                            return; // File hasn't changed on disk — skip parsing completely!
                        }
                        self.actionmaps_mtime.insert(path.clone(), mtime);
                    }
                }
            } else if let Ok(meta) = std::fs::metadata(path) {
                if let Ok(mtime) = meta.modified() {
                    self.actionmaps_mtime.insert(path.clone(), mtime);
                }
            }

            let overrides = parse_actionmaps(path);

            // Build the full expected resolved map (defaults + overrides) and diff against
            // `resolved_binds` so BOTH new overrides AND deleted/reverted overrides are applied
            // in-place without ever calling `resolved_binds.clear()` (eliminating any transient
            // empty window for concurrent key presses!).
            let mut expected: std::collections::HashMap<String, String> =
                std::collections::HashMap::with_capacity(self.default_binds.len() + overrides.len());
            for r in self.default_binds.iter() {
                expected.insert(r.key().clone(), r.value().clone());
            }
            for r in overrides.iter() {
                expected.insert(r.key().clone(), r.value().clone());
            }

            let mut changed_binds = Vec::new();
            for (id, key) in &expected {
                let prev = self.resolved_binds.get(id).map(|r| r.value().clone());
                if prev.as_deref() != Some(key.as_str()) {
                    changed_binds.push(format!("{} -> {}", id, key));
                }
            }
            let stale_keys: Vec<String> = self
                .resolved_binds
                .iter()
                .filter(|r| !expected.contains_key(r.key()))
                .map(|r| r.key().clone())
                .collect();
            for id in &stale_keys {
                changed_binds.push(format!("{} -> (removed)", id));
            }

            if is_startup {
                self.add_activity("FILE", &format!("Mapping file location: {}", path));
            } else if !changed_binds.is_empty() {
                self.add_activity(
                    "WATCHER",
                    &format!("Detected {} updates in {}: {}", changed_binds.len(), path, changed_binds.join(", ")),
                );
                self.add_activity("FILE", &format!("Mapping file location: {}", path));
            }

            if is_startup || !changed_binds.is_empty() {
                for id in stale_keys {
                    self.resolved_binds.remove(&id);
                }
                for (id, key) in expected {
                    self.resolved_binds.insert(id, key);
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

    /// Assigns or preserves a real action-set ID (`CZB-##`, `CKB-##`, `CGB-##`, `STA-##`,
    /// `STR-##`, `FKG-##`, or `PGN-##`) for a hosted real action or virtual override slot.
    ///
    /// FOR HUMANS:
    /// Whenever you plug a real action (like Citizen Key Bind or Custom Group Bind) into a
    /// Page Navigator slot, it receives an ID in THAT action's real numbering set (`CZB-##`,
    /// `CGB-##`, etc.) instead of sharing `PGN-00` across every page!
    ///
    /// FOR FUTURE AIs:
    /// - Hosted entries are keyed under `"hosted:<instance_id>|<page_id>|<hosted_action>"` in
    ///   the real action's ID DashMap so they share the sequential pool with standalone dragged
    ///   buttons without colliding with real OpenDeck `instance_id` keys.
    pub fn assign_hosted_action_id(
        &self,
        instance_id: &str,
        page_id: &str,
        hosted_action: &str,
        existing_id: &str,
    ) -> String {
        let (prefix, map): (&str, &DashMap<String, String>) = match hosted_action {
            "citizen" => ("CZB", &self.citizen_ids),
            "custom" => ("CKB", &self.custom_ids),
            "group" => ("CGB", &self.group_ids),
            "stats" => ("STA", &self.stats_ids),
            "start_game" => ("STR", &self.start_game_ids),
            "task_kill" => ("FKG", &self.task_kill_ids),
            _ => ("PGN", &self.page_nav_ids),
        };
        let key = format!("hosted:{}|{}|{}", instance_id, page_id, hosted_action);
        if let Some(id) = map.get(&key) {
            return id.value().clone();
        }
        let expected_prefix = format!("{}-", prefix);
        if existing_id.starts_with(&expected_prefix) {
            let taken_by_other = map
                .iter()
                .any(|r| r.key() != &key && r.value() == existing_id);
            if !taken_by_other {
                map.insert(key, existing_id.to_string());
                return existing_id.to_string();
            }
        }
        let mut idx = 0;
        loop {
            let candidate = format!("{}-{:02}", prefix, idx);
            let found = map.iter().any(|r| r.value() == &candidate);
            if !found {
                map.insert(key, candidate.clone());
                return candidate;
            }
            idx += 1;
        }
    }

    /// Normalizes `pgn.identifier` (and `pgn.hosted_settings["identifier"]`) so:
    /// - Hosted real actions carry a real ID from that action's set (`CZB-##`, `CKB-##`,
    ///   `CGB-##`, `STA-##`, `STR-##`, `FKG-##`).
    /// - Page Navigator modes (`home`, `next`, `prev`, `category`, blank) carry a `PGN-##` ID.
    /// Returns `true` when any identifier field changed.
    pub fn normalize_page_nav_identifier(
        &self,
        instance_id: &str,
        page_id: &str,
        pgn: &mut PageNavSettings,
    ) -> bool {
        let mut changed = false;
        if pgn.nav_mode == "hosted" && !pgn.hosted_action.is_empty() {
            let existing = pgn
                .hosted_settings
                .get("identifier")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&pgn.identifier)
                .to_string();
            let real_id = self.assign_hosted_action_id(instance_id, page_id, &pgn.hosted_action, &existing);
            if pgn.identifier != real_id {
                pgn.identifier = real_id.clone();
                changed = true;
            }
            if !pgn.hosted_settings.is_object() {
                pgn.hosted_settings = serde_json::json!({});
            }
            if let Some(obj) = pgn.hosted_settings.as_object_mut() {
                if obj.get("identifier").and_then(|v| v.as_str()) != Some(real_id.as_str()) {
                    obj.insert("identifier".into(), serde_json::Value::String(real_id));
                    changed = true;
                }
                if obj.get("instance_id").and_then(|v| v.as_str()) != Some(instance_id) {
                    obj.insert("instance_id".into(), serde_json::Value::String(instance_id.to_string()));
                    changed = true;
                }
            }
        } else {
            let pgn_id = if self.page_nav_ids.contains_key(instance_id) {
                self.assign_id(instance_id, "PGN", &self.page_nav_ids)
            } else {
                self.assign_hosted_action_id(instance_id, page_id, "page_nav", &pgn.identifier)
            };
            if pgn.identifier != pgn_id {
                pgn.identifier = pgn_id;
                changed = true;
            }
        }
        changed
    }

    /// Detects and deserializes a Page Navigator / hosted-action virtual override saved onto a
    /// standalone click-and-dragged button slot on a virtual page (`"__lc_virtual_nav": true`).
    pub fn extract_virtual_nav_override(val: &serde_json::Value) -> Option<PageNavSettings> {
        if val.get("__lc_virtual_nav").and_then(|v| v.as_bool()) == Some(true) {
            serde_json::from_value::<PageNavSettings>(val.clone()).ok()
        } else {
            None
        }
    }

    /// Returns the active Page Navigator / hosted-action virtual override for `instance_id` on
    /// its device's current virtual page, if this standalone dragged slot was morphed on this page.
    pub fn get_active_virtual_override(&self, instance_id: &str) -> Option<PageNavSettings> {
        let (device_id, _) = parse_device_and_slot(instance_id);
        let active = get_active_page(&device_id);
        let (pinned, visible, saved_opt) = resolve_universal_slot_for_page(&device_id, instance_id, &active);
        if !(pinned || visible) {
            return None;
        }
        let val = saved_opt?;
        let mut pgn = Self::extract_virtual_nav_override(&val)?;
        self.normalize_page_nav_identifier(instance_id, &active, &mut pgn);
        Some(pgn)
    }

    /// Maps an OpenDeck action UUID to its short hosted-action key (`"citizen"`, `"custom"`, etc.).
    pub fn native_action_key_for_uuid(uuid: &str) -> &'static str {
        match uuid {
            "com.linuxcitizen.starcitizen.CitizenKey" => "citizen",
            "com.linuxcitizen.starcitizen.CustomKey" => "custom",
            "com.linuxcitizen.starcitizen.CustomGroupBind" => "group",
            "com.linuxcitizen.starcitizen.Statistics" => "stats",
            "com.linuxcitizen.starcitizen.StartGame" => "start_game",
            "com.linuxcitizen.starcitizen.TaskKill" => "task_kill",
            "com.linuxcitizen.starcitizen.PageNav" => "page_nav",
            _ => "",
        }
    }

    /// Debounces duplicate hardware switch bounce within 60ms per button instance while keeping
    /// fast intentional double-taps (e.g. quick countermeasures or shield taps) responsive.
    pub fn should_debounce(&self, button_id: &String) -> bool {
        let now = SystemTime::now();
        if let Some(last) = self.last_press.get(button_id) {
            if now.duration_since(*last).unwrap_or(Duration::from_secs(0)) < Duration::from_millis(60) {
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

            let true_root = find_true_root(root).unwrap_or_else(|| root.clone());
            let launcher = format!(
                "{}/drive_c/Program Files/Roberts Space Industries/RSI Launcher/RSI Launcher.exe",
                true_root
            );
            let direct_launcher = format!("{}/RSI Launcher.exe", root);

            let (valid, detail) = if std::path::Path::new(&launcher).exists() {
                (true, "Launcher verified in drive_c.")
            } else if std::path::Path::new(&direct_launcher).exists() {
                (true, "Launcher verified in direct folder.")
            } else {
                (false, "Launcher not found in selected path.")
            };

            let unchanged = self
                .last_validated_root
                .get("state")
                .map(|prev| prev.value().0 == *root && prev.value().1 == valid)
                .unwrap_or(false);
            if !unchanged {
                self.last_validated_root.insert("state".into(), (root.clone(), valid));
                self.add_activity("SCAN", &format!("Validating SC Root: {} -> {}", root, detail));
            }
            valid
        } else {
            false
        }
    }

    /// Returns a shared non-blocking telemetry snapshot (cached for 1.5s so multiple Statistics
    /// buttons on the same deck share one parallel sample instead of spawning duplicate probes).
    pub async fn get_live_stats_cached(&self, force: bool) -> serde_json::Value {
        if !force {
            let guard = self.cached_stats.read().await;
            if let Some((ts, val)) = guard.as_ref() {
                if ts.elapsed().unwrap_or(Duration::from_secs(999)) < Duration::from_millis(1500) {
                    return val.clone();
                }
            }
        }
        let fresh = collect_live_stats_async(self).await;
        let mut guard = self.cached_stats.write().await;
        *guard = Some((SystemTime::now(), fresh.clone()));
        fresh
    }

    /// Returns `Some(seconds_remaining)` if Start Star Citizen was already triggered within the
    /// last `cooldown_secs` seconds, preventing double-taps from spawning duplicate Wine launchers
    /// while the first instance is still warming up.
    pub fn check_launch_cooldown(&self, cooldown_secs: u64) -> Option<u64> {
        if let Some(prev) = self.last_game_launch.get("launch") {
            if let Ok(elapsed) = prev.value().elapsed() {
                if elapsed.as_secs() < cooldown_secs {
                    return Some(cooldown_secs - elapsed.as_secs());
                }
            }
        }
        None
    }

    /// Marks that Start Star Citizen just launched a new process (starts the cooldown window).
    pub fn mark_game_launched(&self) {
        self.last_game_launch.insert("launch".into(), SystemTime::now());
    }

    /// Returns `true` if `instance_id` was just swapped by `broadcast_virtual_page_change`
    /// within the last 1200ms (so echoed `did_receive_settings` skips re-saving to the store).
    pub fn is_in_page_swap(&self, instance_id: &str) -> bool {
        if let Some(ts) = self.page_swap_guard.get(instance_id) {
            if ts.value().elapsed().unwrap_or(Duration::from_secs(9)) < Duration::from_millis(1200) {
                return true;
            }
        }
        false
    }

    /// Builds a clean blank settings JSON for an unpinned action on a virtual page where it
    /// hasn't been configured yet, preserving its `identifier`, `instance_id`, and `default_icons_initialized`.
    pub fn blank_settings_for_uuid(uuid: &str, identifier: &str, instance_id: &str) -> Option<serde_json::Value> {
        match uuid {
            "com.linuxcitizen.starcitizen.CitizenKey" => serde_json::to_value(CitizenKeySettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.CustomKey" => serde_json::to_value(CustomKeySettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.CustomGroupBind" => serde_json::to_value(GroupSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.Statistics" => serde_json::to_value(StatisticsSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                display_stat: "None".to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.AppVolumeControl" => serde_json::to_value(AppVolumeSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                show_title: true,
                show_vol: true,
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.ScrollWheelDial" => serde_json::to_value(ScrollWheelSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.StartGame" => serde_json::to_value(StartGameSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.TaskKill" => serde_json::to_value(TaskKillSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            "com.linuxcitizen.starcitizen.PageNav" => serde_json::to_value(PageNavSettings {
                identifier: identifier.to_string(),
                instance_id: instance_id.to_string(),
                nav_mode: String::new(),
                default_icons_initialized: true,
                ..Default::default()
            })
            .ok(),
            _ => None,
        }
    }

    /// Builds the `updateActiveVirtualPage` payload sent to every Property Inspector so every
    /// action displays the live active page badge and Page Navigator refreshes its page list.
    pub fn build_active_page_payload(&self, instance_id: &str) -> serde_json::Value {
        let (device_id, slot_label) = parse_device_and_slot(instance_id);
        let (active_page, active_display, home_pages, sections, pages) =
            get_device_deck_snapshot(&device_id);
        let (pinned, visible, saved_opt) = resolve_universal_slot_for_page(&device_id, instance_id, &active_page);
        let yielded_arrow = get_yielded_pinned_arrow(&device_id, instance_id, &active_page).unwrap_or("");
        let uuid = self.resolve_uuid_for_instance(instance_id).unwrap_or("");
        let native_action_key = Self::native_action_key_for_uuid(uuid);
        let virtual_override = if uuid != "com.linuxcitizen.starcitizen.PageNav" {
            saved_opt
                .as_ref()
                .and_then(Self::extract_virtual_nav_override)
                .map(|mut pgn| {
                    self.normalize_page_nav_identifier(instance_id, &active_page, &mut pgn);
                    serde_json::to_value(pgn).unwrap_or(serde_json::Value::Null)
                })
                .unwrap_or(serde_json::Value::Null)
        } else {
            serde_json::Value::Null
        };
        serde_json::json!({
            "event": "updateActiveVirtualPage",
            "payload": {
                "device_id": device_id,
                "slot_label": slot_label,
                "active_page": active_page,
                "active_page_display": active_display,
                "home_pages": home_pages,
                "sections": sections,
                "pages": pages,
                "pinned": pinned,
                "slot_pinned": pinned || !yielded_arrow.is_empty(),
                "visible": visible,
                "is_blank_on_page": !pinned && !visible,
                "native_action_key": native_action_key,
                "virtual_override": virtual_override,
                "yielded_pinned_arrow": yielded_arrow
            }
        })
    }

    /// Collects every live hardware `(instance_id, uuid)` currently mounted on `device_id`
    /// across all 9 action ID registries (skipping synthetic `"hosted:"` sub-action keys).
    ///
    /// FOR HUMANS:
    /// Feeds the exact list of real physical buttons and dials currently on your deck into the
    /// visual Deck Map so deleted old slots never clutter the grid.
    pub fn collect_live_instances_for_device(&self, device_id: &str) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        let registries: [(&str, &DashMap<String, String>); 9] = [
            ("com.linuxcitizen.starcitizen.PageNav", &self.page_nav_ids),
            ("com.linuxcitizen.starcitizen.CitizenKey", &self.citizen_ids),
            ("com.linuxcitizen.starcitizen.CustomKey", &self.custom_ids),
            ("com.linuxcitizen.starcitizen.CustomGroupBind", &self.group_ids),
            ("com.linuxcitizen.starcitizen.Statistics", &self.stats_ids),
            ("com.linuxcitizen.starcitizen.StartGame", &self.start_game_ids),
            ("com.linuxcitizen.starcitizen.TaskKill", &self.task_kill_ids),
            ("com.linuxcitizen.starcitizen.AppVolumeControl", &self.avol_ids),
            ("com.linuxcitizen.starcitizen.ScrollWheelDial", &self.swd_ids),
        ];
        for (uuid, map) in registries {
            for r in map.iter() {
                let k = r.key();
                if k.starts_with("hosted:") {
                    continue;
                }
                let (dev, _) = parse_device_and_slot(k);
                if dev == device_id {
                    out.push((k.clone(), uuid.to_string()));
                }
            }
        }
        out
    }

    /// Maps a hosted real-action key inside `PageNavSettings` (`"citizen"`, `"custom"`, `"group"`,
    /// `"stats"`, `"start_game"`, `"task_kill"`) to its real OpenDeck Action UUID so bundled OLED
    /// icons and fallback rendering stay 100% unified with standalone actions.
    pub fn hosted_action_uuid(hosted_action: &str) -> &'static str {
        match hosted_action {
            "citizen" => "com.linuxcitizen.starcitizen.CitizenKey",
            "custom" => "com.linuxcitizen.starcitizen.CustomKey",
            "group" => "com.linuxcitizen.starcitizen.CustomGroupBind",
            "stats" => "com.linuxcitizen.starcitizen.Statistics",
            "start_game" => "com.linuxcitizen.starcitizen.StartGame",
            "task_kill" => "com.linuxcitizen.starcitizen.TaskKill",
            _ => "com.linuxcitizen.starcitizen.PageNav",
        }
    }

    /// Paints the live icon for any `PageNav` button:
    /// - `"hosted"`: delegates straight to the real hosted action's renderer (live SVG for
    ///   Statistics, or real action OLED / custom icon for Citizen, Custom, Group, Start/End SC).
    /// - `"next"` / `"prev"`: paints our live zero-text OLED indicator (`1/N` or `⌂` + cyan arrow).
    /// - blank (`nav_mode == ""` & no icon): paints `render_empty_virtual_slot_svg()`.
    /// - all other modes (`category`, `home`): paints `img_default`.
    pub async fn apply_page_nav_icon(
        &self,
        inst: &Instance,
        device_id: &str,
        s: &PageNavSettings,
        is_pressed: bool,
    ) {
        if s.nav_mode == "hosted" {
            if s.hosted_action == "stats" {
                let mut st: StatisticsSettings = serde_json::from_value(s.hosted_settings.clone())
                    .unwrap_or_default();
                if st.display_stat.is_empty() {
                    st.display_stat = "None".into();
                }
                st.identifier = s.identifier.clone();
                st.instance_id = inst.instance_id.clone();
                st.img_default.clear();
                st.img_pressed.clear();
                st.img_toggle.clear();
                let stats = self.get_live_stats_cached(false).await;
                let _ = update_stat_button_ui(self, inst, &st, &stats).await;
                return;
            }
            if s.hosted_action == "start_game" {
                let hs: StartGameSettings = serde_json::from_value(s.hosted_settings.clone())
                    .unwrap_or_default();
                let end_mode = hs.auto_end_when_running && crate::paths::is_sc_game_running();
                self.last_start_game_mode.insert(inst.instance_id.clone(), end_mode);
                if end_mode {
                    let end_ico = get_oled_icon_for_action("com.linuxcitizen.starcitizen.TaskKill", is_pressed);
                    if !end_ico.is_empty() {
                        let _ = inst.set_image(Some(end_ico), None).await;
                        return;
                    }
                }
            }
            let hosted_uuid = Self::hosted_action_uuid(&s.hosted_action);
            let h_def = s
                .hosted_settings
                .get("img_default")
                .and_then(|v| v.as_str())
                .filter(|v| !v.is_empty())
                .unwrap_or(&s.img_default);
            let h_prs = s
                .hosted_settings
                .get("img_pressed")
                .and_then(|v| v.as_str())
                .filter(|v| !v.is_empty())
                .unwrap_or(&s.img_pressed);
            if is_pressed && !h_prs.is_empty() {
                let _ = inst.set_image(Some(h_prs.to_string()), Some(0)).await;
            } else {
                apply_action_icon(inst, hosted_uuid, h_def).await;
            }
            return;
        }
        if s.nav_mode.is_empty() && s.img_default.is_empty() {
            let _ = inst.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
            return;
        }
        if s.nav_mode == "next" || s.nav_mode == "prev" {
            if is_pressed && !s.img_pressed.is_empty() && !s.auto_pressed_icon {
                let _ = inst.set_image(Some(s.img_pressed.clone()), Some(0)).await;
                return;
            }
            let forward = s.nav_mode == "next";
            let (cur_lbl, tgt_lbl, is_noop, cat_icon_key) = compute_step_preview(
                device_id,
                forward,
                s.wrap_around,
                s.back_to_home_on_first,
                s.go_home_on_last,
            );
            let custom_bg = if !s.img_default.is_empty() && !s.auto_default_icon {
                Some(s.img_default.as_str())
            } else {
                None
            };
            let svg_uri = render_page_step_icon_svg(
                forward,
                &s.label,
                &cur_lbl,
                &tgt_lbl,
                is_noop,
                custom_bg,
                is_pressed,
                &cat_icon_key,
            );
            // FOR FUTURE AIs: Pass `None` (not `Some(0)`) for the target state on dynamic
            // Next/Prev SVGs — matching `AppVolumeControl` & `Statistics` so OpenDeck always
            // repaints the active hardware key immediately even from background/peer triggers!
            let _ = inst.set_image(Some(svg_uri), None).await;
            if !is_pressed {
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!(
                        "Step key {} ({}) repainted -> '[{}] {}' (noop={})",
                        if s.identifier.is_empty() { &inst.instance_id } else { &s.identifier },
                        s.nav_mode,
                        cat_icon_key,
                        cur_lbl,
                        is_noop
                    ),
                );
            }
            return;
        }
        if is_pressed && !s.img_pressed.is_empty() {
            let _ = inst.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        } else {
            apply_action_icon(inst, "com.linuxcitizen.starcitizen.PageNav", &s.img_default).await;
        }
    }

    /// Sends the latest `updateActiveVirtualPage` snapshot (active page, home page count,
    /// sections map, and full page list) to every live Property Inspector on `device_id`.
    pub async fn broadcast_active_page_state_to_pis(&self, device_id: &str) {
        let registries: [&DashMap<String, String>; 9] = [
            &self.page_nav_ids,
            &self.citizen_ids,
            &self.custom_ids,
            &self.group_ids,
            &self.task_kill_ids,
            &self.start_game_ids,
            &self.stats_ids,
            &self.avol_ids,
            &self.swd_ids,
        ];
        let mut ids: Vec<String> = Vec::new();
        for map in registries {
            for r in map.iter() {
                if !r.key().starts_with("hosted:") && parse_device_and_slot(r.key()).0 == device_id {
                    ids.push(r.key().clone());
                }
            }
        }
        for inst_id in ids {
            if let Some(inst) = openaction::get_instance(inst_id.clone()).await {
                let pi_msg = self.build_active_page_payload(&inst_id);
                let _ = inst.send_to_property_inspector(&pi_msg).await;
            }
        }
    }

    /// Paints a `Custom Dial Control` (`ScrollWheelDial`) icon:
    /// - When `dial_mode == "page_dial"` and the user hasn't uploaded a custom override image,
    ///   paints our live Style 5 OLED **Page Dial Control** SVG (active category glyph + name +
    ///   page/category counter + directional chevrons).
    /// - Otherwise paints the standard custom or bundled Penguin Dial icon.
    pub async fn apply_custom_dial_icon(
        &self,
        inst: &Instance,
        device_id: &str,
        s: &ScrollWheelSettings,
        is_pressed: bool,
    ) {
        if s.dial_mode == "page_dial" {
            let bundled_def = get_oled_icon_for_action("com.linuxcitizen.starcitizen.ScrollWheelDial", false);
            let bundled_prs = get_oled_icon_for_action("com.linuxcitizen.starcitizen.ScrollWheelDial", true);
            let has_custom_pressed =
                !s.img_pressed.is_empty() && !s.auto_pressed_icon && s.img_pressed != bundled_prs;
            let has_custom_default =
                !s.img_default.is_empty() && !s.auto_default_icon && s.img_default != bundled_def;
            if is_pressed && has_custom_pressed {
                let _ = inst.set_image(Some(s.img_pressed.clone()), Some(0)).await;
                return;
            }
            if !has_custom_default {
                let svg = render_page_dial_svg(
                    device_id,
                    &s.page_turn_mode,
                    s.page_wrap_around,
                    is_pressed,
                );
                let _ = inst.set_image(Some(svg), None).await;
                return;
            }
        }
        if is_pressed && !s.img_pressed.is_empty() {
            let _ = inst.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        } else {
            apply_action_icon(inst, "com.linuxcitizen.starcitizen.ScrollWheelDial", &s.img_default).await;
        }
    }

    /// Refreshes live page counters (`1/N` or `⌂`) on ALL active `Next` / `Prev` keys AND all
    /// `Page Dial Control` dials on `device_id` immediately (called on every category/page change
    /// AND every page-count edit!).
    pub async fn refresh_page_step_icons(&self, device_id: &str) {
        let active = get_active_page(device_id);
        let keypad_maps: [&DashMap<String, String>; 7] = [
            &self.page_nav_ids,
            &self.citizen_ids,
            &self.custom_ids,
            &self.group_ids,
            &self.task_kill_ids,
            &self.start_game_ids,
            &self.stats_ids,
        ];
        let mut slot_ids: Vec<String> = Vec::new();
        for map in keypad_maps {
            for r in map.iter() {
                if !r.key().starts_with("hosted:")
                    && parse_device_and_slot(r.key()).0 == device_id
                    && !slot_ids.contains(r.key())
                {
                    slot_ids.push(r.key().clone());
                }
            }
        }
        for vis in openaction::visible_instances("com.linuxcitizen.starcitizen.PageNav").await {
            if parse_device_and_slot(&vis.instance_id).0 == device_id
                && !slot_ids.contains(&vis.instance_id)
            {
                slot_ids.push(vis.instance_id.clone());
            }
        }
        for inst_id in slot_ids {
            let (pinned, visible, saved_opt) = resolve_universal_slot_for_page(device_id, &inst_id, &active);
            if !(pinned || visible) {
                continue;
            }
            if let Some(saved_val) = saved_opt {
                let pgn_opt = if self.page_nav_ids.contains_key(&inst_id) {
                    serde_json::from_value::<PageNavSettings>(saved_val).ok()
                } else {
                    Self::extract_virtual_nav_override(&saved_val)
                };
                if let Some(pgn) = pgn_opt {
                    if pgn.nav_mode == "next" || pgn.nav_mode == "prev" {
                        if let Some(inst) = openaction::get_instance(inst_id).await {
                            self.apply_page_nav_icon(&inst, device_id, &pgn, false).await;
                        }
                    }
                }
            }
        }

        // Also repaint any live Page Dial Control encoders (`ScrollWheelDial` with `dial_mode == "page_dial"`)!
        let dial_ids: Vec<String> = self
            .swd_ids
            .iter()
            .filter(|r| !r.key().starts_with("hosted:") && parse_device_and_slot(r.key()).0 == device_id)
            .map(|r| r.key().clone())
            .collect();
        for inst_id in dial_ids {
            let (pinned, visible, saved_opt) = resolve_universal_slot_for_page(device_id, &inst_id, &active);
            if !(pinned || visible) {
                continue;
            }
            if let Some(saved_val) = saved_opt {
                if let Ok(swd) = serde_json::from_value::<ScrollWheelSettings>(saved_val) {
                    if swd.dial_mode == "page_dial" {
                        if let Some(inst) = openaction::get_instance(inst_id).await {
                            self.apply_custom_dial_icon(&inst, device_id, &swd, false).await;
                        }
                    }
                }
            }
        }
    }

    /// Switches `device_id` to `new_page_id` completely in memory (<2ms, ZERO OpenDeck restarts!)
    /// across ALL 9 Linux Citizen action types:
    /// - Any button or dial with title-bar `📌` Pin ON stays untouched & locked in place.
    /// - Any unpinned button or dial swaps live to its saved config for `new_page_id` (or a clean
    ///   pitch-black empty OLED tile ready to configure on `new_page_id`).
    /// Switches the active virtual page on `device_id` and updates every live hardware slot
    /// (keeping pinned slots locked during normal page flips, except Next/Prev arrows that adapt
    /// dynamically to 1-page vs 2+ page pools).
    pub async fn broadcast_virtual_page_change(&self, device_id: &str, new_page_id: &str) {
        self.broadcast_virtual_page_change_inner(device_id, new_page_id, false, None)
            .await;
    }

    /// Full deck re-sync used after full layout imports so BOTH pinned AND unpinned keys & dials
    /// immediately repaint on physical hardware.
    pub async fn broadcast_virtual_page_change_full(&self, device_id: &str, new_page_id: &str) {
        self.broadcast_virtual_page_change_inner(device_id, new_page_id, true, None)
            .await;
    }

    /// Surgical slot-only re-sync used by Deck Map swaps, copies, pin toggles, and clears:
    /// ONLY updates the 1 or 2 physical keys/dials that actually changed so untouched keys and
    /// dials never get redundant `setSettings` echoes from OpenDeck!
    pub async fn sync_specific_slots_live(&self, device_id: &str, target_ids: &[&str]) {
        let active_now = get_active_page(device_id);
        let filter: Vec<String> = target_ids.iter().map(|s| s.to_string()).collect();
        self.broadcast_virtual_page_change_inner(device_id, &active_now, true, Some(&filter))
            .await;
    }

    async fn broadcast_virtual_page_change_inner(
        &self,
        device_id: &str,
        new_page_id: &str,
        force_sync_pinned: bool,
        only_ids: Option<&[String]>,
    ) {
        // Collect every live action instance on this device across all 9 registries FIRST and arm
        // `page_swap_guard` BEFORE changing `active_page` so no in-flight `setSettings` from the
        // previous page can accidentally save onto the newly opened destination page!
        let mut all_instances: Vec<(String, String, &'static str)> = Vec::new();
        let registries: [(&DashMap<String, String>, &'static str); 9] = [
            (&self.page_nav_ids, "com.linuxcitizen.starcitizen.PageNav"),
            (&self.citizen_ids, "com.linuxcitizen.starcitizen.CitizenKey"),
            (&self.custom_ids, "com.linuxcitizen.starcitizen.CustomKey"),
            (&self.group_ids, "com.linuxcitizen.starcitizen.CustomGroupBind"),
            (&self.task_kill_ids, "com.linuxcitizen.starcitizen.TaskKill"),
            (&self.start_game_ids, "com.linuxcitizen.starcitizen.StartGame"),
            (&self.stats_ids, "com.linuxcitizen.starcitizen.Statistics"),
            (&self.avol_ids, "com.linuxcitizen.starcitizen.AppVolumeControl"),
            (&self.swd_ids, "com.linuxcitizen.starcitizen.ScrollWheelDial"),
        ];
        for (map, uuid) in registries {
            for r in map.iter() {
                if !r.key().starts_with("hosted:") && parse_device_and_slot(r.key()).0 == device_id {
                    let is_selected = only_ids
                        .map(|f| f.iter().any(|x| x == r.key()))
                        .unwrap_or(true);
                    if is_selected {
                        self.page_swap_guard.insert(r.key().clone(), SystemTime::now());
                    }
                    all_instances.push((r.key().clone(), r.value().clone(), uuid));
                }
            }
        }
        // Defensive fallback: also include any live visible PageNav instance on `device_id`
        // so pinned or unpinned Next/Prev arrows are guaranteed to repaint on every page change.
        for vis in openaction::visible_instances("com.linuxcitizen.starcitizen.PageNav").await {
            if parse_device_and_slot(&vis.instance_id).0 == device_id
                && !all_instances.iter().any(|(id, _, _)| id == &vis.instance_id)
            {
                let is_selected = only_ids
                    .map(|f| f.iter().any(|x| x == &vis.instance_id))
                    .unwrap_or(true);
                if is_selected {
                    self.page_swap_guard.insert(vis.instance_id.clone(), SystemTime::now());
                }
                let ident = self.resolve_ident_for_instance(&vis.instance_id);
                all_instances.push((vis.instance_id.clone(), ident, "com.linuxcitizen.starcitizen.PageNav"));
            }
        }

        let target = if only_ids.is_some() {
            new_page_id.to_string()
        } else {
            set_active_page(device_id, new_page_id)
        };

        for (inst_id, ident, uuid) in all_instances {
            if let Some(filter) = only_ids {
                if !filter.iter().any(|f| f == &inst_id) {
                    continue;
                }
            }
            let (pinned, visible, saved_opt) = resolve_universal_slot_for_page(device_id, &inst_id, &target);
            let pi_msg = self.build_active_page_payload(&inst_id);

            let Some(inst) = openaction::get_instance(inst_id.clone()).await else {
                continue;
            };
            let _ = inst.send_to_property_inspector(&pi_msg).await;

            // Pinned buttons & dials stay 100% locked across normal page flips (except Next/Prev
            // arrows whose `X/Y` counters change per pool). When `force_sync_pinned == true` (after
            // a Deck Map drag-swap, pin toggle, or import), we fall through so moved pinned keys
            // (like Home) and moved pinned dials (like Master Volume / Spotify) repaint immediately!
            if pinned && !force_sync_pinned {
                if let Some(saved_val) = saved_opt {
                    if uuid == "com.linuxcitizen.starcitizen.ScrollWheelDial" {
                        if let Ok(swd) = serde_json::from_value::<ScrollWheelSettings>(saved_val) {
                            if swd.dial_mode == "page_dial" {
                                self.apply_custom_dial_icon(&inst, device_id, &swd, false).await;
                            }
                        }
                    } else {
                        let pgn_opt = if uuid == "com.linuxcitizen.starcitizen.PageNav" {
                            serde_json::from_value::<PageNavSettings>(saved_val.clone()).ok()
                        } else {
                            Self::extract_virtual_nav_override(&saved_val)
                        };
                        if let Some(mut pgn) = pgn_opt {
                            if pgn.nav_mode == "next" || pgn.nav_mode == "prev" {
                                if uuid == "com.linuxcitizen.starcitizen.PageNav" {
                                    self.normalize_page_nav_identifier(&inst_id, &target, &mut pgn);
                                    let norm_val = serde_json::to_value(&pgn).unwrap_or(saved_val);
                                    self.page_swap_guard.insert(inst_id.clone(), SystemTime::now());
                                    let _ = inst.set_settings(&norm_val).await;
                                    let _ = inst.send_to_property_inspector(&norm_val).await;
                                }
                                self.apply_page_nav_icon(&inst, device_id, &pgn, false).await;
                            }
                        }
                    }
                }
                continue;
            }

            // Release ALL active holds (live key hold, macro hold, dial latch, continuous dial spin)
            // when leaving a page so no virtual key can ever stick down across page flips!
            self.release_live_hold(&inst_id);
            self.release_named_hold(&format!("macro:{}", inst_id));
            self.release_named_hold(&format!("latch:{}", inst_id));
            self.release_named_hold(&format!("rot:{}:left", inst_id));
            self.release_named_hold(&format!("rot:{}:right", inst_id));
            self.last_stat_renders.remove(&inst_id);
            self.last_avol_renders.remove(&inst_id);
            self.last_start_game_mode.remove(&inst_id);
            self.page_dial_accum.remove(&inst_id);

            if visible || pinned {
                if let Some(saved_val) = saved_opt {
                    if uuid == "com.linuxcitizen.starcitizen.PageNav" {
                        if let Ok(mut pgn) = serde_json::from_value::<PageNavSettings>(saved_val.clone()) {
                            self.normalize_page_nav_identifier(&inst_id, &target, &mut pgn);
                            let norm_val = serde_json::to_value(&pgn).unwrap_or(saved_val);
                            self.page_swap_guard.insert(inst_id.clone(), SystemTime::now());
                            let _ = inst.set_settings(&norm_val).await;
                            let _ = inst.send_to_property_inspector(&norm_val).await;
                            self.apply_page_nav_icon(&inst, device_id, &pgn, false).await;
                        }
                    } else if let Some(mut pgn) = Self::extract_virtual_nav_override(&saved_val) {
                        self.normalize_page_nav_identifier(&inst_id, &target, &mut pgn);
                        self.apply_page_nav_icon(&inst, device_id, &pgn, false).await;
                    } else {
                        let mut norm_val = saved_val.clone();
                        if let Some(obj) = norm_val.as_object_mut() {
                            obj.insert("instance_id".into(), serde_json::Value::String(inst_id.clone()));
                            obj.insert("identifier".into(), serde_json::Value::String(ident.clone()));
                            obj.insert("pinned_to_slot".into(), serde_json::Value::Bool(pinned));
                        }
                        self.page_swap_guard.insert(inst_id.clone(), SystemTime::now());
                        let _ = inst.set_settings(&norm_val).await;
                        let _ = inst.send_to_property_inspector(&norm_val).await;
                        if uuid == "com.linuxcitizen.starcitizen.AppVolumeControl" {
                            if let Ok(mut av) = serde_json::from_value::<AppVolumeSettings>(norm_val.clone()) {
                                av.instance_id = inst_id.clone();
                                av.identifier = ident.clone();
                                av.pinned_to_slot = pinned;
                                self.avol_settings.insert(inst_id.clone(), av.clone());
                                crate::actions::AppVolumeAction::refresh_single_dial_live(self, &inst, &av).await;
                            }
                        } else if uuid == "com.linuxcitizen.starcitizen.Statistics" {
                            if let Ok(mut st) = serde_json::from_value::<StatisticsSettings>(norm_val.clone()) {
                                st.instance_id = inst_id.clone();
                                st.identifier = ident.clone();
                                st.pinned_to_slot = pinned;
                                let stats = self.get_live_stats_cached(false).await;
                                let _ = update_stat_button_ui(self, &inst, &st, &stats).await;
                            }
                        } else if uuid == "com.linuxcitizen.starcitizen.ScrollWheelDial" {
                            if let Ok(swd) = serde_json::from_value::<ScrollWheelSettings>(norm_val.clone()) {
                                self.apply_custom_dial_icon(&inst, device_id, &swd, false).await;
                            }
                        } else if uuid == "com.linuxcitizen.starcitizen.StartGame" {
                            if let Ok(sg) = serde_json::from_value::<StartGameSettings>(norm_val.clone()) {
                                crate::actions::apply_start_game_icon(self, &inst, &sg, false).await;
                            }
                        } else {
                            let img_def = norm_val
                                .get("img_default")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            apply_action_icon(&inst, uuid, img_def).await;
                        }
                    }
                }
            } else {
                // Unpinned & unset on `target` page -> blank out cleanly until user configures it here
                if uuid == "com.linuxcitizen.starcitizen.AppVolumeControl" {
                    self.avol_settings.remove(&inst_id);
                }
                if let Some(blank) = Self::blank_settings_for_uuid(uuid, &ident, &inst_id) {
                    self.page_swap_guard.insert(inst_id.clone(), SystemTime::now());
                    let _ = inst.set_settings(&blank).await;
                    let _ = inst.send_to_property_inspector(&blank).await;
                }
                let _ = inst.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
            }
        }
    }

    /// Swaps the runtime slot IDs (`PGN-##`, `AVC-##`, `CZB-##`, etc.) between `slot_a` and `slot_b`
    /// in the live ID DashMaps when the user drags an action onto another slot in Deck Map, so each
    /// moved action carries its exact ID with it (including hosted sub-actions!).
    pub fn swap_slot_ids(&self, slot_a: &str, slot_b: &str, page_id: &str) {
        let registries: [&DashMap<String, String>; 9] = [
            &self.page_nav_ids,
            &self.citizen_ids,
            &self.custom_ids,
            &self.group_ids,
            &self.task_kill_ids,
            &self.start_game_ids,
            &self.stats_ids,
            &self.avol_ids,
            &self.swd_ids,
        ];
        for map in registries {
            // 1. Swap top-level slot IDs when both physical slots share the same registry
            //    (e.g. PageNav <-> PageNav, or AppVolumeControl <-> AppVolumeControl)
            let id_a = map.get(slot_a).map(|r| r.value().clone());
            let id_b = map.get(slot_b).map(|r| r.value().clone());
            if let (Some(va), Some(vb)) = (id_a, id_b) {
                map.insert(slot_a.to_string(), vb);
                map.insert(slot_b.to_string(), va);
            }

            // 2. Also swap any hosted action ID entries (`"hosted:<slot>|<page>|<action>"`)
            let pref_a = format!("hosted:{}|{}|", slot_a, page_id);
            let pref_b = format!("hosted:{}|{}|", slot_b, page_id);
            let hosted_a: Vec<(String, String)> = map
                .iter()
                .filter(|r| r.key().starts_with(&pref_a))
                .map(|r| (r.key()[pref_a.len()..].to_string(), r.value().clone()))
                .collect();
            let hosted_b: Vec<(String, String)> = map
                .iter()
                .filter(|r| r.key().starts_with(&pref_b))
                .map(|r| (r.key()[pref_b.len()..].to_string(), r.value().clone()))
                .collect();
            for (act, _) in &hosted_a {
                map.remove(&format!("{}{}", pref_a, act));
            }
            for (act, _) in &hosted_b {
                map.remove(&format!("{}{}", pref_b, act));
            }
            for (act, val) in hosted_a {
                map.insert(format!("{}{}", pref_b, act), val);
            }
            for (act, val) in hosted_b {
                map.insert(format!("{}{}", pref_a, act), val);
            }
        }
    }

    /// Maps any live OpenDeck hardware `instance_id` back to its short slot identifier (`CZB-00`, `PGN-01`, etc.).
    pub fn resolve_ident_for_instance(&self, instance_id: &str) -> String {
        for map in [
            &self.start_game_ids,
            &self.page_nav_ids,
            &self.task_kill_ids,
            &self.custom_ids,
            &self.citizen_ids,
            &self.group_ids,
            &self.stats_ids,
            &self.avol_ids,
            &self.swd_ids,
        ] {
            if let Some(r) = map.get(instance_id) {
                return r.value().clone();
            }
        }
        String::new()
    }

    /// Maps any live OpenDeck hardware `instance_id` back to its Action UUID via our active ID
    /// registries (used by `restoreDefaultIcon` so any action can fetch its bundled Style 5 OLED
    /// Penguin icon in 1 click from the right-click context menu).
    pub fn resolve_uuid_for_instance(&self, instance_id: &str) -> Option<&'static str> {
        if self.start_game_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.StartGame");
        }
        if self.page_nav_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.PageNav");
        }
        if self.task_kill_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.TaskKill");
        }
        if self.custom_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.CustomKey");
        }
        if self.citizen_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.CitizenKey");
        }
        if self.group_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.CustomGroupBind");
        }
        if self.stats_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.Statistics");
        }
        if self.avol_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.AppVolumeControl");
        }
        if self.swd_ids.contains_key(instance_id) {
            return Some("com.linuxcitizen.starcitizen.ScrollWheelDial");
        }
        None
    }
}

// --- Shared Button Icon & Toggle Helpers ---

/// Formats a short human-readable summary of which custom icon slots are populated on a button.
pub fn summarize_icons(img_default: &str, img_pressed: &str, img_toggle: &str) -> String {
    format!(
        "icons(def={}, prs={}, tog={})",
        if img_default.is_empty() { "default".to_string() } else { format!("{}KB", img_default.len() / 1024) },
        if img_pressed.is_empty() { "none".to_string() } else { format!("{}KB", img_pressed.len() / 1024) },
        if img_toggle.is_empty() { "none".to_string() } else { format!("{}KB", img_toggle.len() / 1024) },
    )
}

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
///
/// FOR FUTURE AIs:
/// Always release the `DashMap` `RefMut` shard lock BEFORE any `.await`! Holding a DashMap guard
/// across `.await` can deadlock Tokio workers if another task touches the same shard.
pub async fn handle_toggle_release(
    engine: &PluginEngine,
    i: &Instance,
    uuid: &str,
    identifier: &str,
    img_default: &str,
    img_toggle: &str,
) {
    let is_toggled = {
        let mut toggled = engine.toggle_states.entry(i.instance_id.clone()).or_insert(false);
        if !img_toggle.is_empty() {
            *toggled = !*toggled;
            log_event(
                "BACKEND",
                "ICON",
                "INFO",
                &format!("{} toggle icon state -> {}", identifier, if *toggled { "ON (toggle)" } else { "OFF (default)" }),
            );
        }
        *toggled
    };
    if is_toggled && !img_toggle.is_empty() {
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
            if let Some(pl) = p.get("payload") {
                if let Some(msg) = pl.get("message").and_then(|v| v.as_str()) {
                    let cat = pl.get("category").and_then(|v| v.as_str()).unwrap_or("UI");
                    let level = pl.get("level").and_then(|v| v.as_str()).unwrap_or("INFO");
                    log_event("UI", cat, level, msg);
                }
            }
            return Ok(());
        }
        match event {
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
                let (logs, log_size) = read_log_tail(2000);
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "sendLogsToUI",
                        "payload": { "logs": logs, "size": log_size }
                    }))
                    .await;
            }
            "requestSupportBundle" => {
                let scan = e.get_scan(false).await;
                let version = get_plugin_version();
                let distro = detect_linux_distro();
                let kernel = Command::new("uname")
                    .arg("-r")
                    .output()
                    .await
                    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .unwrap_or_else(|_| "unknown".to_string());
                let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".to_string());
                let root = e.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                let xml_path = e.actionmaps_path.get("path").map(|r| r.value().clone()).unwrap_or_default();
                let channel = e.get_active_channel();
                let wine_bin = resolve_wine_command(&root);
                let (tail_logs, log_size) = read_log_tail(250);
                let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");

                // Use filtered lines from Debug Log UI when filters are active, otherwise newest 250 lines
                let filter_summary = p
                    .get("payload")
                    .and_then(|v| v.get("filter_summary"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let filtered_text = p
                    .get("payload")
                    .and_then(|v| v.get("filtered_text"))
                    .and_then(|v| v.as_str());

                let (log_heading, log_body) = match filtered_text {
                    Some(ft) if !filter_summary.is_empty() => (
                        format!("Filtered Debug Log ({}, $HOME redacted)", filter_summary),
                        if ft.trim().is_empty() {
                            "(no matching log entries)".to_string()
                        } else {
                            redact_home_path(ft)
                        },
                    ),
                    _ => (
                        "Recent Debug Log (last 250 lines, $HOME redacted)".to_string(),
                        redact_home_path(&tail_logs),
                    ),
                };

                let perms = &scan["permissions"];
                let deps = &scan["dependencies"];
                let ok_mark = |b: bool| if b { "OK" } else { "MISSING" };

                let bundle = format!(
                    "### Linux Citizen Support Bundle\n\
                     - **Generated:** {}\n\
                     - **Plugin Version:** v{}\n\
                     - **OS / Kernel / Session:** {} | Linux {} | {} (flatpak={})\n\
                     - **Permissions:** uinput={}, input_group={}, udev_rules={}, executable={}\n\
                     - **Dependencies:** file_picker={}, pactl={}, pkg_manager={}\n\
                     - **Star Citizen Setup:** channel={}, root_valid={} (`{}`), xml_valid={} (`{}`)\n\
                     - **Wine Runner:** `{}`\n\
                     - **Binds & Sync:** resolved_binds={}, auto_sync=5s (mtime), log_size={}\n\
                     - **Active Instances:** PGN={}, CZB={}, CKB={}, CGB={}, FKG={}, STR={}, STA={}, AVC={}, SWD={}\n\n\
                     #### {}\n\
                     ```text\n{}\n```",
                    now,
                    version,
                    distro,
                    kernel,
                    session_type,
                    if perms["is_flatpak"].as_bool().unwrap_or(false) { "YES" } else { "NO" },
                    ok_mark(perms["uinput_module"].as_bool().unwrap_or(false)),
                    ok_mark(perms["input_group"].as_bool().unwrap_or(false)),
                    ok_mark(perms["udev_rules"].as_bool().unwrap_or(false)),
                    ok_mark(perms["executable"].as_bool().unwrap_or(false)),
                    ok_mark(deps["kdialog"].as_bool().unwrap_or(false)),
                    ok_mark(deps["pactl"].as_bool().unwrap_or(false)),
                    deps["pkg_manager"].as_str().unwrap_or("unknown"),
                    channel,
                    e.is_root_valid(),
                    redact_home_path(&root),
                    e.is_path_valid(),
                    redact_home_path(&xml_path),
                    redact_home_path(&wine_bin),
                    e.resolved_binds.len(),
                    log_size,
                    e.page_nav_ids.len(),
                    e.citizen_ids.len(),
                    e.custom_ids.len(),
                    e.group_ids.len(),
                    e.task_kill_ids.len(),
                    e.start_game_ids.len(),
                    e.stats_ids.len(),
                    e.avol_ids.len(),
                    e.swd_ids.len(),
                    log_heading,
                    log_body
                );

                log_event("BACKEND", "SYS", "INFO", "Generated privacy-safe Support Bundle for user.");
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "supportBundleReady",
                        "payload": { "bundle": bundle, "version": version }
                    }))
                    .await;
            }
            "deleteLog" => {
                clear_log_file();
                e.add_activity("FILE", "Plugin log cleared and remade by user.");
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "sendLogsToUI",
                        "payload": { "logs": "", "size": "0.00 B" }
                    }))
                    .await;
            }
            "requestReloadBinds" => {
                // Clear mtime cache so manual Reload button always forces a fresh XML parse
                e.actionmaps_mtime.clear();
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
                let mut s = e.get_scan(force).await;
                s["permissions"]["uinput_driver_live"] = serde_json::json!(e.worker.is_ready());
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updatePermissionsUI",
                        "payload": s["permissions"]
                    }))
                    .await;
            }
            "testUinputDriver" => {
                let (tx, rx) = tokio::sync::oneshot::channel();
                let _ = e.worker.tx.send(WorkJob::ProbeDriver(tx));
                let probe_res = tokio::time::timeout(Duration::from_secs(2), rx).await;
                let (ok, message) = match probe_res {
                    Ok(Ok(Ok(()))) => (
                        true,
                        "Virtual keyboard/mouse driver (/dev/uinput) is LIVE and ready to fire keys!".to_string(),
                    ),
                    Ok(Ok(Err(err))) => (
                        false,
                        format!(
                            "Driver test failed ({}). Run All-in-One Fix and log out/in (or grant Flatpak --device=all).",
                            err
                        ),
                    ),
                    _ => (false, "Driver probe timed out — check plugin.log.".to_string()),
                };
                log_event(
                    "BACKEND",
                    "PERM",
                    if ok { "INFO" } else { "WARN" },
                    &format!("Live /dev/uinput driver test -> {}", message),
                );
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "uinputTestResult",
                        "payload": { "ok": ok, "message": message }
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
                        let found = std::path::Path::new("/dev/uinput").exists();
                        let out_str = if let Ok(meta) = std::fs::metadata("/dev/uinput") {
                            use std::os::unix::fs::PermissionsExt;
                            format!("/dev/uinput (mode {:o})", meta.permissions().mode() & 0o7777)
                        } else {
                            "/dev/uinput: No such file or directory".to_string()
                        };
                        let exp = if found {
                            "/dev/uinput found. Kernel module is loaded."
                        } else {
                            "/dev/uinput not found. Run modprobe uinput (or grant Flatpak --device=all)."
                        };
                        (out_str, exp, found)
                    }
                    "input_group" => {
                        let out = Command::new("groups").output().await;
                        let mut out_str = out
                            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                            .unwrap_or_default();
                        let in_group = out_str.split_whitespace().any(|g| g == "input");
                        let can_rw_uinput = std::fs::OpenOptions::new()
                            .read(true)
                            .write(true)
                            .open("/dev/uinput")
                            .is_ok();
                        let found = in_group || can_rw_uinput;
                        if !in_group && can_rw_uinput {
                            out_str = format!("{} (direct /dev/uinput access granted via uaccess ACL)", out_str);
                        }
                        let exp = if in_group {
                            "User is in the 'input' group."
                        } else if can_rw_uinput {
                            "/dev/uinput is already readable & writable via uaccess ACL (no input group required)."
                        } else {
                            "User is missing from 'input' group. Run the All-in-One Fix command and re-login."
                        };
                        (out_str, exp, found)
                    }
                    "udev_rules" => {
                        let rule_path = std::path::Path::new("/etc/udev/rules.d/99-uinput.rules");
                        let has_rule_file = rule_path.exists();
                        let can_rw_uinput = std::fs::OpenOptions::new()
                            .read(true)
                            .write(true)
                            .open("/dev/uinput")
                            .is_ok();
                        let found = has_rule_file || can_rw_uinput;
                        let out_str = if has_rule_file {
                            std::fs::read_to_string(rule_path)
                                .map(|s| format!("/etc/udev/rules.d/99-uinput.rules -> {}", s.trim()))
                                .unwrap_or_else(|_| "/etc/udev/rules.d/99-uinput.rules (present)".to_string())
                        } else if can_rw_uinput {
                            "/dev/uinput is readable & writable by current user (uaccess ACL / distro rule active)".to_string()
                        } else {
                            "/etc/udev/rules.d/99-uinput.rules: No such file or directory".to_string()
                        };
                        let exp = if has_rule_file {
                            "udev rules file found. Permissions will persist across reboots."
                        } else if can_rw_uinput {
                            "/dev/uinput is already accessible via distro uaccess ACLs."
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
                let lvl = if found { "INFO" } else { "WARN" };
                log_event("BACKEND", "PERM", lvl, &format!("Check {}: {} — {}", target, output, explanation));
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
                        let portal_ok = check_xdg_portal_available().await;
                        let mut found_list: Vec<String> = Vec::new();
                        if portal_ok {
                            found_list.push("xdg-desktop-portal (D-Bus)".to_string());
                        }
                        for bin in ["kdialog", "zenity", "yad"] {
                            if let Some(p) = find_in_path(bin) {
                                found_list.push(p);
                            }
                        }
                        let found = !found_list.is_empty();
                        let out_str = if found {
                            found_list.join(", ")
                        } else {
                            "No xdg-desktop-portal, kdialog, zenity, or yad found".to_string()
                        };
                        let exp = if found {
                            "Native Linux file dialog available. BROWSE, XML, and Icon pickers are ready."
                        } else {
                            "No file dialog tool found. Install xdg-desktop-portal or zenity, or paste paths directly in Global."
                        };
                        (out_str, exp, found)
                    }
                    "pactl" => {
                        let out_str = find_in_path("pactl").unwrap_or_else(|| {
                            if host_command_exists("pactl") {
                                "pactl (via flatpak-spawn --host)".to_string()
                            } else {
                                String::new()
                            }
                        });
                        let found = !out_str.is_empty();
                        let exp = if found {
                            "pactl found. Volume Dial Control can read and adjust PipeWire/PulseAudio app volumes."
                        } else {
                            "pactl not found. Install pulseaudio-utils (Fedora/Ubuntu/openSUSE) or libpulse (Arch) for Volume Dial Control."
                        };
                        (out_str, exp, found)
                    }
                    _ => (String::new(), "Unknown target.", false),
                };
                let lvl = if found { "INFO" } else { "WARN" };
                log_event("BACKEND", "DEPS", lvl, &format!("Check {}: {} — {}", target, output, explanation));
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
                let channel = e.get_active_channel();
                let channels = detect_sc_channels(&root);
                let wine_bin = resolve_wine_command(&root);
                if valid
                    && p.get("payload")
                        .and_then(|v| v.get("manual"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false)
                {
                    e.add_activity("FILE", &format!("Path validated: {} (channel={})", path, channel));
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updatePathStatus",
                        "payload": {
                            "valid": valid,
                            "root_valid": root_valid,
                            "path": path,
                            "root": root,
                            "channel": channel,
                            "channels": channels,
                            "wine_bin": wine_bin
                        }
                    }))
                    .await;
            }
            "switchScChannel" => {
                let channel = p
                    .get("payload")
                    .and_then(|v| v.get("channel"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("LIVE");
                let (new_xml, xml_exists) = e.switch_channel(channel);
                let root = e.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                let active_ch = e.get_active_channel();
                let channels = detect_sc_channels(&root);
                let wine_bin = resolve_wine_command(&root);

                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updatePathStatus",
                        "payload": {
                            "valid": xml_exists,
                            "root_valid": e.is_root_valid(),
                            "path": new_xml,
                            "root": root,
                            "channel": active_ch,
                            "channels": channels,
                            "wine_bin": wine_bin
                        }
                    }))
                    .await;

                // Immediately push updated resolved binds so Citizen Key & Key Map refresh live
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
            "autoDiscoverScRoot" => {
                e.add_activity("SCAN", "Running on-demand Star Citizen auto-discovery (LUG / Lutris / Bottles / Wine)...");
                if let Some(found_root) = auto_discover_sc_root() {
                    e.sc_root.insert("root".into(), found_root.clone());
                    save_root_to_cache(&found_root);

                    // Pick the first channel with an existing actionmaps.xml (preferring current channel)
                    let cur_ch = e.get_active_channel();
                    let mut chosen_ch = cur_ch.clone();
                    let mut chosen_xml = build_channel_actionmaps_path(&found_root, &chosen_ch);
                    if !std::path::Path::new(&chosen_xml).exists() {
                        for ch in STANDARD_SC_CHANNELS {
                            let cand = build_channel_actionmaps_path(&found_root, ch);
                            if std::path::Path::new(&cand).exists() {
                                chosen_ch = ch.to_string();
                                chosen_xml = cand;
                                break;
                            }
                        }
                    }

                    e.sc_channel.insert("channel".into(), chosen_ch.clone());
                    save_channel_to_cache(&chosen_ch);
                    e.actionmaps_path.insert("path".into(), chosen_xml.clone());
                    save_path_to_cache(&chosen_xml);
                    e.actionmaps_mtime.clear();
                    e.cached_nickname.clear();
                    e.last_validated_root.clear();
                    e.reload_binds(false);

                    let xml_exists = std::path::Path::new(&chosen_xml).exists();
                    let root_valid = e.is_root_valid();
                    let channels = detect_sc_channels(&found_root);
                    let wine_bin = resolve_wine_command(&found_root);

                    e.add_activity(
                        "FILE",
                        &format!("Auto-discovered Star Citizen root: {} (channel={})", found_root, chosen_ch),
                    );

                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "updatePathStatus",
                            "payload": {
                                "valid": xml_exists,
                                "root_valid": root_valid,
                                "path": chosen_xml,
                                "root": found_root,
                                "channel": chosen_ch,
                                "channels": channels,
                                "wine_bin": wine_bin
                            }
                        }))
                        .await;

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

                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "autoDiscoverResult",
                            "payload": {
                                "found": true,
                                "root": found_root,
                                "path": chosen_xml,
                                "channel": chosen_ch
                            }
                        }))
                        .await;
                } else {
                    e.add_activity(
                        "SCAN",
                        "Auto-detect found no install in ~/Games, Lutris, Bottles, or ~/.wine — click BROWSE for custom drives.",
                    );
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "autoDiscoverResult",
                            "payload": {
                                "found": false,
                                "message": "Not found in default folders — click BROWSE to select your custom drive."
                            }
                        }))
                        .await;
                }
            }
            "openFilePicker" => {
                e.add_activity("FILE", "Opening native file picker for actionmaps.xml...");
                let inst_id = i.instance_id.clone();
                tokio::spawn(async move {
                    let msg = match open_native_picker(PickerKind::XmlFile).await {
                        PickerOutcome::Selected(path) => Some(serde_json::json!({
                            "event": "filePickerResult",
                            "payload": { "path": path }
                        })),
                        PickerOutcome::Cancelled => None,
                        PickerOutcome::Unavailable => Some(serde_json::json!({
                            "event": "pickerUnavailable",
                            "payload": { "kind": "file" }
                        })),
                    };
                    if let Some(payload) = msg {
                        if let Some(inst) = openaction::get_instance(inst_id).await {
                            let _ = inst.send_to_property_inspector(&payload).await;
                        }
                    }
                });
            }
            "openFolderPicker" => {
                e.add_activity("FILE", "Opening native folder picker for Star Citizen Root...");
                let inst_id = i.instance_id.clone();
                tokio::spawn(async move {
                    let msg = match open_native_picker(PickerKind::Folder).await {
                        PickerOutcome::Selected(path) => Some(serde_json::json!({
                            "event": "folderPickerResult",
                            "payload": { "path": path }
                        })),
                        PickerOutcome::Cancelled => None,
                        PickerOutcome::Unavailable => Some(serde_json::json!({
                            "event": "pickerUnavailable",
                            "payload": { "kind": "folder" }
                        })),
                    };
                    if let Some(payload) = msg {
                        if let Some(inst) = openaction::get_instance(inst_id).await {
                            let _ = inst.send_to_property_inspector(&payload).await;
                        }
                    }
                });
            }
            "openImagePicker" => {
                let icon_type = p
                    .get("payload")
                    .and_then(|v| v.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("img_default")
                    .to_string();
                log_event("BACKEND", "ICON", "INFO", &format!("Opening native image picker for '{}'...", icon_type));
                let inst_id = i.instance_id.clone();
                tokio::spawn(async move {
                    let msg = match open_native_picker(PickerKind::ImageFile).await {
                        PickerOutcome::Selected(path) => match read_image_as_data_uri(&path) {
                            Ok((filename, data_uri)) => Some(serde_json::json!({
                                "event": "imagePickerResult",
                                "payload": {
                                    "type": icon_type,
                                    "filename": filename,
                                    "data_uri": data_uri
                                }
                            })),
                            Err(err) => {
                                log_event("BACKEND", "ICON", "ERROR", &format!("Failed reading image '{}': {}", path, err));
                                Some(serde_json::json!({
                                    "event": "imagePickerError",
                                    "payload": {
                                        "type": icon_type,
                                        "message": err
                                    }
                                }))
                            }
                        },
                        PickerOutcome::Cancelled => Some(serde_json::json!({
                            "event": "imagePickerCancelled",
                            "payload": { "type": icon_type }
                        })),
                        PickerOutcome::Unavailable => Some(serde_json::json!({
                            "event": "imagePickerUnavailable",
                            "payload": { "type": icon_type }
                        })),
                    };
                    if let Some(payload) = msg {
                        if let Some(inst) = openaction::get_instance(inst_id).await {
                            let _ = inst.send_to_property_inspector(&payload).await;
                        }
                    }
                });
            }
            "restoreDefaultIcon" => {
                let icon_type = p
                    .get("payload")
                    .and_then(|v| v.get("type"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("img_default");
                let is_pressed = icon_type == "img_pressed";
                let override_uuid = p
                    .get("payload")
                    .and_then(|v| v.get("action_uuid"))
                    .and_then(|v| v.as_str())
                    .filter(|v| !v.is_empty());
                let uuid = override_uuid
                    .or_else(|| e.resolve_uuid_for_instance(&i.instance_id))
                    .unwrap_or("");
                let data_uri = get_oled_icon_for_action(uuid, is_pressed);
                log_event(
                    "BACKEND",
                    "ICON",
                    "INFO",
                    &format!(
                        "Restore default OLED icon requested for '{}' (slot='{}', found={})",
                        if uuid.is_empty() { "unknown" } else { uuid },
                        icon_type,
                        !data_uri.is_empty()
                    ),
                );
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "restoreDefaultIconResult",
                        "payload": {
                            "type": icon_type,
                            "data_uri": data_uri
                        }
                    }))
                    .await;
            }
            "requestVirtualPageState" => {
                let payload = e.build_active_page_payload(&i.instance_id);
                let _ = i.send_to_property_inspector(&payload).await;
            }
            "switchVirtualPage" => {
                let target_page = p
                    .get("payload")
                    .and_then(|v| v.get("page_id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("home");
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!("UI switched active virtual page on '{}' -> '{}'", device_id, target_page),
                );
                e.broadcast_virtual_page_change(&device_id, target_page).await;
            }
            "togglePinSlot" => {
                let pl = p.get("payload");
                let want_pin = pl.and_then(|v| v.get("pinned")).and_then(|v| v.as_bool()).unwrap_or(false);
                let live_settings = pl.and_then(|v| v.get("settings")).cloned().unwrap_or(serde_json::Value::Null);
                let uuid = e.resolve_uuid_for_instance(&i.instance_id).unwrap_or("");
                let (slot_label, active_page, pinned) = set_slot_pinned_live(
                    &i.instance_id,
                    uuid,
                    want_pin,
                    &live_settings,
                );
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let yielded_now = get_yielded_pinned_arrow(&device_id, &i.instance_id, &active_page);
                let msg = if pinned && yielded_now.is_some() {
                    format!("PINNED: {} locked across all 2+ page screens (auto-frees on 1-page screens)", slot_label)
                } else if pinned {
                    format!("PINNED: {} locked across ALL pages", slot_label)
                } else {
                    format!("UNPINNED: {} unlocked — saved to current page ({})", slot_label, active_page)
                };
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "pinSlotResult",
                        "payload": {
                            "ok": true,
                            "pinned": pinned,
                            "slot_label": slot_label,
                            "message": msg
                        }
                    }))
                    .await;
                let page_payload = e.build_active_page_payload(&i.instance_id);
                let _ = i.send_to_property_inspector(&page_payload).await;
            }
            "setVirtualSlotOverride" => {
                if let Some(pl) = p.get("payload") {
                    if let Ok(mut pgn) = serde_json::from_value::<PageNavSettings>(pl.clone()) {
                        let (device_id, _) = parse_device_and_slot(&i.instance_id);
                        let active_page = get_active_page(&device_id);
                        pgn.instance_id = i.instance_id.clone();
                        if pgn.nav_mode == "hosted" {
                            crate::actions::PageNavAction::ensure_hosted_oled_icons(&mut pgn);
                            if pgn.hosted_action == "stats" {
                                e.last_stat_renders.remove(&i.instance_id);
                            }
                        }
                        e.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut pgn);

                        let uuid = e.resolve_uuid_for_instance(&i.instance_id).unwrap_or("");
                        let mut val = serde_json::to_value(&pgn).unwrap_or(serde_json::Value::Null);
                        if let Some(obj) = val.as_object_mut() {
                            obj.insert("__lc_virtual_nav".into(), serde_json::Value::Bool(true));
                        }
                        save_slot_settings_for_active_page(&i.instance_id, uuid, &val, pgn.pinned_to_slot);

                        log_event(
                            "BACKEND",
                            "PAGE",
                            "INFO",
                            &format!(
                                "{} [{}] virtual override -> mode='{}' hosted='{}'",
                                pgn.identifier,
                                active_page,
                                if pgn.nav_mode.is_empty() { "blank" } else { &pgn.nav_mode },
                                pgn.hosted_action
                            ),
                        );

                        if pgn.nav_mode == "category" {
                            let clean_sec = crate::pages::sanitize_section_name(&pgn.section_name);
                            let desired = pgn.page_count.clamp(1, 20);
                            let existing_cnt = get_section_page_count(&device_id, &clean_sec);
                            if existing_cnt != Some(desired) && (existing_cnt.is_some() || desired > 1) {
                                let _ = upsert_section(&device_id, &clean_sec, desired);
                            }
                            if !pgn.icon_key.trim().is_empty() {
                                set_section_icon(&device_id, &clean_sec, &pgn.icon_key);
                            }
                            let active_now = get_active_page(&device_id);
                            let in_edited_sec = crate::pages::parse_section_page_id(&active_now)
                                .map(|(s, _)| s.eq_ignore_ascii_case(&clean_sec))
                                .unwrap_or(false);
                            if in_edited_sec {
                                e.broadcast_virtual_page_change(&device_id, &active_now).await;
                            } else {
                                e.refresh_page_step_icons(&device_id).await;
                                e.broadcast_active_page_state_to_pis(&device_id).await;
                            }
                        } else {
                            let page_payload = e.build_active_page_payload(&i.instance_id);
                            let _ = i.send_to_property_inspector(&page_payload).await;
                        }
                        e.apply_page_nav_icon(i, &device_id, &pgn, false).await;
                    }
                }
            }
            "requestLiveStats" => {
                let stats = e.get_live_stats_cached(false).await;
                if let Some(pgn) = e.get_active_virtual_override(&i.instance_id) {
                    if pgn.nav_mode == "hosted" && pgn.hosted_action == "stats" {
                        let mut st: StatisticsSettings =
                            serde_json::from_value(pgn.hosted_settings).unwrap_or_default();
                        if st.display_stat.is_empty() { st.display_stat = "None".into(); }
                        st.identifier = pgn.identifier;
                        st.instance_id = i.instance_id.clone();
                        st.img_default.clear();
                        st.img_pressed.clear();
                        st.img_toggle.clear();
                        let _ = update_stat_button_ui(e, i, &st, &stats).await;
                    }
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateLiveStats",
                        "payload": stats
                    }))
                    .await;
            }
            "requestGameStatus" => {
                let proc_state = find_running_sc_process();
                let running = matches!(proc_state, Some(("StarCitizen.exe", _)));
                let launcher_running = matches!(proc_state, Some(("RSI Launcher.exe", _)));
                let os = detect_linux_distro();
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateGameStatus",
                        "payload": { "running": running, "launcher_running": launcher_running }
                    }))
                    .await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateSystemOS",
                        "payload": { "os": os }
                    }))
                    .await;
            }
            "clearVirtualSlot" => {
                let active_now = clear_slot_on_active_page(&i.instance_id);
                let uuid = e.resolve_uuid_for_instance(&i.instance_id).unwrap_or("");
                let ident = e.resolve_ident_for_instance(&i.instance_id);
                if let Some(blank) = PluginEngine::blank_settings_for_uuid(uuid, &ident, &i.instance_id) {
                    e.page_swap_guard.insert(i.instance_id.clone(), SystemTime::now());
                    let _ = i.set_settings(&blank).await;
                    let _ = i.send_to_property_inspector(&blank).await;
                }
                let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
                log_event("BACKEND", "PAGE", "INFO", &format!("Cleared virtual slot on page '{}'", active_now));
                let payload = e.build_active_page_payload(&i.instance_id);
                let _ = i.send_to_property_inspector(&payload).await;
            }
            "setHomePages" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let cnt = pl.get("page_count").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                    let _final_cnt = set_home_pages(&device_id, cnt);
                    let after = get_active_page(&device_id);
                    // Always re-broadcast on Home page-count edits so pinned Next/Prev arrows
                    // immediately yield on 1-page Home OR snap right back on 2+ page Home!
                    e.broadcast_virtual_page_change(&device_id, &after).await;
                }
            }
            "upsertVirtualSection" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let sec = pl.get("section_name").and_then(|v| v.as_str()).unwrap_or("Custom");
                    let cnt = pl.get("page_count").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                    let (clean_sec, final_cnt) = upsert_section(&device_id, sec, cnt);
                    if let Some(icon_key) = pl.get("icon_key").and_then(|v| v.as_str()) {
                        set_section_icon(&device_id, &clean_sec, icon_key);
                    }
                    let active_now = get_active_page(&device_id);
                    let editing_active_section = crate::pages::parse_section_page_id(&active_now)
                        .map(|(cur_sec, _)| cur_sec.eq_ignore_ascii_case(&clean_sec))
                        .unwrap_or(false);
                    if editing_active_section {
                        e.broadcast_virtual_page_change(&device_id, &active_now).await;
                    } else {
                        e.refresh_page_step_icons(&device_id).await;
                        e.broadcast_active_page_state_to_pis(&device_id).await;
                    }
                    log_event(
                        "BACKEND",
                        "PAGE",
                        "INFO",
                        &format!("Upserted virtual section '{}' ({} page(s)) on '{}'", clean_sec, final_cnt, device_id),
                    );
                }
            }
            "deleteVirtualPage" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let page_id = pl
                        .get("page_id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if !page_id.is_empty() {
                        let active_after = delete_single_page(&device_id, page_id);
                        e.broadcast_virtual_page_change(&device_id, &active_after).await;
                    }
                }
            }
            "deleteVirtualSection" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    if let Some(sec) = pl.get("section_name").and_then(|v| v.as_str()) {
                        delete_section(&device_id, sec);
                        let active_now = crate::pages::get_active_page(&device_id);
                        e.broadcast_virtual_page_change(&device_id, &active_now).await;
                    }
                }
            }
            "requestDeckMapSnapshot" => {
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let preview_page = p
                    .get("payload")
                    .and_then(|v| v.get("preview_page"))
                    .and_then(|v| v.as_str());
                let live = e.collect_live_instances_for_device(&device_id);
                let snap = build_deck_map_snapshot(&device_id, preview_page, &i.instance_id, &live);
                let _ = i.send_to_property_inspector(&snap).await;
            }
            "swapVirtualSlots" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let page_id = pl.get("page_id").and_then(|v| v.as_str()).unwrap_or("home");
                    let slot_a = pl.get("slot_a").and_then(|v| v.as_str()).unwrap_or("");
                    let slot_b = pl.get("slot_b").and_then(|v| v.as_str()).unwrap_or("");
                    let live = e.collect_live_instances_for_device(&device_id);
                    let live_a = live.iter().any(|(id, _)| id == slot_a);
                    let live_b = live.iter().any(|(id, _)| id == slot_b);
                    let res = swap_virtual_slots(&device_id, page_id, slot_a, slot_b, live_a, live_b);
                    let (ok, msg) = match res {
                        Ok(m) => {
                            e.swap_slot_ids(slot_a, slot_b, page_id);
                            let active_now = get_active_page(&device_id);
                            if page_id == active_now {
                                e.sync_specific_slots_live(&device_id, &[slot_a, slot_b]).await;
                            } else {
                                e.broadcast_active_page_state_to_pis(&device_id).await;
                            }
                            (true, m)
                        }
                        Err(err) => (false, err),
                    };
                    let snap = build_deck_map_snapshot(&device_id, Some(page_id), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "copyVirtualSlotToPage" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let from_page = pl.get("from_page").and_then(|v| v.as_str()).unwrap_or("home");
                    let to_page = pl.get("to_page").and_then(|v| v.as_str()).unwrap_or("home");
                    let from_slot = pl.get("from_slot").and_then(|v| v.as_str()).unwrap_or("");
                    let to_slot = pl.get("to_slot").and_then(|v| v.as_str()).unwrap_or(from_slot);
                    let preview_page = pl.get("preview_page").and_then(|v| v.as_str()).unwrap_or(from_page);
                    let live = e.collect_live_instances_for_device(&device_id);
                    let to_live = live.iter().any(|(id, _)| id == to_slot);
                    let res = copy_virtual_slot_to_page(&device_id, from_page, to_page, from_slot, to_slot, to_live);
                    let (ok, msg) = match res {
                        Ok(m) => {
                            let active_now = get_active_page(&device_id);
                            if to_page == active_now {
                                e.sync_specific_slots_live(&device_id, &[to_slot]).await;
                            } else {
                                e.broadcast_active_page_state_to_pis(&device_id).await;
                            }
                            (true, m)
                        }
                        Err(err) => (false, err),
                    };
                    let snap = build_deck_map_snapshot(&device_id, Some(preview_page), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "deckMapTogglePin" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let target_id = pl.get("target_id").and_then(|v| v.as_str()).unwrap_or("");
                    let page_id = pl.get("page_id").and_then(|v| v.as_str()).unwrap_or("home");
                    let (ok, msg) = match deck_map_toggle_pin(&device_id, target_id, page_id) {
                        Ok((_, m)) => {
                            e.sync_specific_slots_live(&device_id, &[target_id]).await;
                            (true, m)
                        }
                        Err(err) => (false, err),
                    };
                    let live = e.collect_live_instances_for_device(&device_id);
                    let snap = build_deck_map_snapshot(&device_id, Some(page_id), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "deckMapClearSlot" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let target_id = pl.get("target_id").and_then(|v| v.as_str()).unwrap_or("");
                    let page_id = pl.get("page_id").and_then(|v| v.as_str()).unwrap_or("home");
                    let msg = deck_map_clear_slot(&device_id, target_id, page_id);
                    let active_now = get_active_page(&device_id);
                    if page_id == active_now {
                        e.sync_specific_slots_live(&device_id, &[target_id]).await;
                    } else {
                        e.broadcast_active_page_state_to_pis(&device_id).await;
                    }
                    let ok = true;
                    let live = e.collect_live_instances_for_device(&device_id);
                    let snap = build_deck_map_snapshot(&device_id, Some(page_id), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "exportVirtualLayout" => {
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let profile_name = extract_profile_name_from_instance_id(&i.instance_id);
                let json = export_device_deck_json(&device_id, &profile_name);
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!("Exported virtual deck layout for '{}' ({}, {} bytes)", device_id, profile_name, json.len()),
                );
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "virtualLayoutExported",
                        "payload": {
                            "device_id": device_id,
                            "profile_name": profile_name,
                            "json": json
                        }
                    }))
                    .await;
            }
            "importVirtualLayout" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let target_profile = extract_profile_name_from_instance_id(&i.instance_id);
                    let raw = pl.get("json").and_then(|v| v.as_str()).unwrap_or("");
                    let (ok, msg, preview_after) =
                        match import_device_deck_json(&device_id, &target_profile, raw) {
                            Ok(active_after) => {
                                e.broadcast_virtual_page_change_full(&device_id, &active_after).await;
                                (
                                    true,
                                    format!("Restored virtual deck layout (active: {})", active_after),
                                    active_after,
                                )
                            }
                            Err(err) => (false, err, get_active_page(&device_id)),
                        };
                    let live = e.collect_live_instances_for_device(&device_id);
                    let snap = build_deck_map_snapshot(&device_id, Some(&preview_after), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "fillEmptyOpenDeckKeys" => {
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let profile_name = extract_profile_name_from_instance_id(&i.instance_id);
                let is_flatpak = detect_flatpak_app_id().is_some();
                let relaunch = if is_flatpak { None } else { resolve_opendeck_relaunch() };
                let write_direct = is_flatpak || relaunch.is_none();
                match fill_empty_opendeck_keys(&device_id, &profile_name, write_direct) {
                    Ok((0, _, _)) => {
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "deckMapResult",
                                "payload": { "ok": true, "message": "Every key on this deck already has an action!" }
                            }))
                            .await;
                    }
                    Ok((added, pending_path, target_path)) => {
                        if let Some((opendeck_bin, ppid_opt)) = relaunch {
                            let _ = i
                                .send_to_property_inspector(&serde_json::json!({
                                    "event": "deckMapResult",
                                    "payload": {
                                        "ok": true,
                                        "message": format!("Added Page Navigator to {} empty key(s) — reloading OpenDeck...", added)
                                    }
                                }))
                                .await;
                            // Perform a clean stop (targeting exact parent PID when known, supporting
                            // AppImage, native installs, and NixOS!) -> atomic swap -> relaunch.
                            let ppid_str = ppid_opt.map(|p| p.to_string()).unwrap_or_default();
                            {
                                use std::os::unix::process::CommandExt;
                                let mut cmd = std::process::Command::new("sh");
                                cmd.arg("-c")
                                    .arg("sleep 0.25; if [ -n \"$4\" ]; then kill -TERM \"$4\" 2>/dev/null || true; i=0; while kill -0 \"$4\" 2>/dev/null && [ $i -lt 30 ]; do sleep 0.1; i=$((i+1)); done; kill -0 \"$4\" 2>/dev/null && exit 1; else pkill -x opendeck 2>/dev/null || true; i=0; while pgrep -x opendeck >/dev/null 2>&1 && [ $i -lt 30 ]; do sleep 0.1; i=$((i+1)); done; pgrep -x opendeck >/dev/null 2>&1 && exit 1; fi; mv -f \"$1\" \"$2\"; exec env -u APPIMAGE -u APPDIR -u ARGV0 -u OWD \"$3\" >/dev/null 2>&1")
                                    .arg("lc_reload")
                                    .arg(&pending_path)
                                    .arg(&target_path)
                                    .arg(&opendeck_bin)
                                    .arg(&ppid_str)
                                    .stdin(std::process::Stdio::null())
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .process_group(0);
                                let _ = cmd.spawn();
                            }
                        } else {
                            let _ = i
                                .send_to_property_inspector(&serde_json::json!({
                                    "event": "deckMapResult",
                                    "payload": {
                                        "ok": true,
                                        "message": format!("Added Page Navigator to {} empty key(s) — restart OpenDeck once to activate!", added)
                                    }
                                }))
                                .await;
                        }
                    }
                    Err(err) => {
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "deckMapResult",
                                "payload": { "ok": false, "message": err }
                            }))
                            .await;
                    }
                }
            }
            "applyDeckPreset" => {
                if let Some(pl) = p.get("payload") {
                    let (device_id, _) = parse_device_and_slot(&i.instance_id);
                    let profile_name = extract_profile_name_from_instance_id(&i.instance_id);
                    let preset = pl.get("preset").and_then(|v| v.as_str()).unwrap_or("starter");
                    let (k_cnt, d_cnt) = detect_device_hardware_counts(&device_id);
                    let (ok, msg) = match apply_deck_preset(&device_id, &profile_name, preset, k_cnt, d_cnt) {
                        Ok(m) => {
                            e.broadcast_virtual_page_change_full(&device_id, "home").await;
                            (true, m)
                        }
                        Err(err) => (false, err),
                    };
                    let live = e.collect_live_instances_for_device(&device_id);
                    let snap = build_deck_map_snapshot(&device_id, Some("home"), &i.instance_id, &live);
                    let _ = i.send_to_property_inspector(&snap).await;
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "deckMapResult",
                            "payload": { "ok": ok, "message": msg }
                        }))
                        .await;
                }
            }
            "createLinuxCitizenProfile" => {
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let pl = p.get("payload");
                let preset = pl
                    .and_then(|v| v.get("preset"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("starter");
                let is_flatpak = detect_flatpak_app_id().is_some();
                let relaunch = if is_flatpak { None } else { resolve_opendeck_relaunch() };
                match create_linux_citizen_profile(&device_id, preset) {
                    Ok((k_cnt, d_cnt, pending_prof, target_prof, pending_ptr, target_ptr)) => {
                        let hw_summary = if d_cnt > 0 {
                            format!("{} keys + {} dials", k_cnt, d_cnt)
                        } else {
                            format!("{} keys", k_cnt)
                        };
                        if let Some((opendeck_bin, ppid_opt)) = relaunch {
                            let _ = i
                                .send_to_property_inspector(&serde_json::json!({
                                    "event": "deckMapResult",
                                    "payload": {
                                        "ok": true,
                                        "message": format!("Created 'Linux Citizen' profile ({}) — reloading into 'Linux Citizen'...", hw_summary)
                                    }
                                }))
                                .await;
                            // Detached reloader (new process group!) stops the exact OpenDeck parent
                            // PID (AppImage / native / NixOS safe!), installs `Linux Citizen.json` +
                            // selects it in `<device>.json` (leaving `Default.json` untouched!), then relaunches.
                            let ppid_str = ppid_opt.map(|p| p.to_string()).unwrap_or_default();
                            {
                                use std::os::unix::process::CommandExt;
                                let mut cmd = std::process::Command::new("sh");
                                cmd.arg("-c")
                                    .arg("sleep 0.25; if [ -n \"$6\" ]; then kill -TERM \"$6\" 2>/dev/null || true; i=0; while kill -0 \"$6\" 2>/dev/null && [ $i -lt 30 ]; do sleep 0.1; i=$((i+1)); done; kill -0 \"$6\" 2>/dev/null && exit 1; else pkill -x opendeck 2>/dev/null || true; i=0; while pgrep -x opendeck >/dev/null 2>&1 && [ $i -lt 30 ]; do sleep 0.1; i=$((i+1)); done; pgrep -x opendeck >/dev/null 2>&1 && exit 1; fi; mv -f \"$1\" \"$2\"; mv -f \"$3\" \"$4\"; exec env -u APPIMAGE -u APPDIR -u ARGV0 -u OWD \"$5\" >/dev/null 2>&1")
                                    .arg("lc_create_profile")
                                    .arg(&pending_prof)
                                    .arg(&target_prof)
                                    .arg(&pending_ptr)
                                    .arg(&target_ptr)
                                    .arg(&opendeck_bin)
                                    .arg(&ppid_str)
                                    .stdin(std::process::Stdio::null())
                                    .stdout(std::process::Stdio::null())
                                    .stderr(std::process::Stdio::null())
                                    .process_group(0);
                                let _ = cmd.spawn();
                            }
                        } else {
                            let _ = std::fs::rename(&pending_prof, &target_prof);
                            let _ = std::fs::rename(&pending_ptr, &target_ptr);
                            let live = e.collect_live_instances_for_device(&device_id);
                            let snap = build_deck_map_snapshot(&device_id, Some("home"), &i.instance_id, &live);
                            let _ = i.send_to_property_inspector(&snap).await;
                            let _ = i
                                .send_to_property_inspector(&serde_json::json!({
                                    "event": "deckMapResult",
                                    "payload": {
                                        "ok": true,
                                        "message": format!("Created 'Linux Citizen' profile ({}) — restart OpenDeck once to switch!", hw_summary)
                                    }
                                }))
                                .await;
                        }
                    }
                    Err(err) => {
                        let _ = i
                            .send_to_property_inspector(&serde_json::json!({
                                "event": "deckMapResult",
                                "payload": { "ok": false, "message": err }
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
