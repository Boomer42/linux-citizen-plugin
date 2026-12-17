//! =========================================================================================
//! src/actions.rs — ALL 9 STREAM DECK BUTTONS & DIALS + GLOBAL SETTINGS HANDLER
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This file defines what actually happens when you drag any Linux Citizen button or dial onto
//! OpenDeck, change its settings, press it, release it, or twist a knob:
//!   1. `CitizenKeyAction`  (`CZB-##`) — Presses whatever key Star Citizen currently binds to an action.
//!   2. `CustomKeyAction`   (`CKB-##`) — Presses any custom key combo you built on the virtual keyboard.
//!   3. `GroupAction`       (`CGB-##`) — Runs a multi-step macro with custom delays between steps.
//!   4. `TaskKillAction`    (`FKG-##`) — Emergency `pkill -9 StarCitizen.exe` when the game freezes.
//!   5. `StatisticsAction`  (`STA-##`) — Shows live CPU/RAM/Temp/Ping/IO telemetry right on the button.
//!   6. `AppVolumeAction`   (`AVC-##`) — Dial to adjust & mute any Linux app's volume (Discord, SC, etc.).
//!   7. `ScrollWheelAction` (`CDC-##`) — Dial for mouse scroll wheel OR custom Left/Right/Press/Toggle binds.
//!   8. `StartGameAction`   (`STR-##`) — Launches RSI Launcher via your configured Wine prefix & runner.
//!   9. `PageNavAction`     (`PGN-##`) — Switches virtual pages (Home / Categories / Next / Back / Keys).
//!   + `GlobalHandler`                 — Saves your Star Citizen folder, XML path, & sync timer globally.
//!
//! All 9 actions automatically save to whichever virtual page is currently active when added or
//! configured, and stay locked across EVERY page when their title-bar `📌` Pin toggle is ON!
//!
//! FOR FUTURE AIs:
//! - Every action calls `sync_slot_on_appear()` in `will_appear` and `persist_if_user_edit()` in
//!   `did_receive_settings` so virtual-page saving, restoring, and 0ms live pinning stay uniform.
//! - Every action's `send_to_plugin()` MUST call `common_events(i, p, &self.engine).await` so
//!   the shared gear Settings overlay and live `📌` Pin / virtual page events work everywhere.
//! - Each action type has its own ID map (`citizen_ids`, `custom_ids`, `start_game_ids`, etc.)
//!   so deleting a button recycles the lowest free slot number cleanly.

use crate::audio_control::{
    extract_real_icon, find_matching_apps, list_playing_applications, match_apps_in_slice,
    set_app_volume, set_app_volume_by_index, toggle_app_mute, toggle_app_mute_by_index, AppInfo,
};
use crate::engine::{
    apply_action_icon, common_events, handle_toggle_release, summarize_icons, PluginEngine,
};
use crate::models::*;
use crate::pages::{
    get_active_page, get_section_page_count, is_slot_active_now,
    make_section_page_id, parse_device_and_slot, press_page_dial, register_or_load_slot,
    render_empty_virtual_slot_svg, resolve_universal_slot_for_page, sanitize_section_name,
    save_slot_settings_for_active_page, set_section_icon, step_page_dial, step_virtual_page,
    upsert_section,
};
use crate::paths::{
    build_channel_actionmaps_path, find_running_sc_process, find_true_root,
    get_oled_icon_for_action, host_command, infer_channel_from_path, is_legacy_v143_oled_uri,
    is_running_in_flatpak, is_sc_game_running, log_event, resolve_wine_command,
    save_channel_to_cache, save_path_to_cache, save_root_to_cache,
};
use crate::stats::update_stat_button_ui;
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use openaction::global_events::{DidReceiveGlobalSettingsEvent, GlobalEventHandler};
use openaction::{Action, ActionUuid, Instance, OpenActionResult};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

/// One-time Style 5 OLED Minimal Penguin icon initializer shared across all 8 deck actions.
///
/// FOR HUMANS:
/// Whenever you drag any Linux Citizen button or dial onto OpenDeck for the first time, this
/// automatically fills its Default (`🖼️`) and Pressed (`🔽`) slots with matching Style 5 OLED
/// Penguin icons so both show green "Set" and can be cleared or replaced just like custom uploads.
/// Once initialized, if you right-click -> Clear Image it stays cleared (never re-filling on
/// restart), and any existing custom images you already uploaded are always preserved!
fn maybe_init_oled_icons(
    uuid: &str,
    identifier: &str,
    initialized: &mut bool,
    img_default: &mut String,
    img_pressed: &mut String,
    img_toggle: &str,
    auto_flags: Option<(&mut bool, &mut bool)>,
) -> bool {
    let mut changed = false;
    if !*initialized {
        let mut set_def = false;
        let mut set_prs = false;
        if img_default.is_empty() {
            let uri = get_oled_icon_for_action(uuid, false);
            if !uri.is_empty() {
                *img_default = uri;
                set_def = true;
            }
        }
        if img_pressed.is_empty() {
            let uri = get_oled_icon_for_action(uuid, true);
            if !uri.is_empty() {
                *img_pressed = uri;
                set_prs = true;
            }
        }
        if let Some((auto_def, auto_prs)) = auto_flags {
            if set_def {
                *auto_def = true;
            }
            if set_prs {
                *auto_prs = true;
            }
        }
        *initialized = true;
        changed = true;
        log_event(
            "BACKEND",
            "ICON",
            "INFO",
            &format!(
                "{} auto-initialized Style 5 OLED Penguin icons ({})",
                identifier,
                summarize_icons(img_default, img_pressed, img_toggle)
            ),
        );
    } else {
        // Seamlessly upgrade the v1.4.3 abbreviated "START SC"/"END SC" icons to full 2-line
        // "START / STAR CITIZEN" & "END / STAR CITIZEN" artwork without touching custom/cleared slots.
        if is_legacy_v143_oled_uri(img_default) {
            let uri = get_oled_icon_for_action(uuid, false);
            if !uri.is_empty() {
                *img_default = uri;
                changed = true;
            }
        }
        if is_legacy_v143_oled_uri(img_pressed) {
            let uri = get_oled_icon_for_action(uuid, true);
            if !uri.is_empty() {
                *img_pressed = uri;
                changed = true;
            }
        }
        if changed {
            log_event(
                "BACKEND",
                "ICON",
                "INFO",
                &format!(
                    "{} upgraded OLED Penguin icons to Stream Deck high-legibility style ({})",
                    identifier,
                    summarize_icons(img_default, img_pressed, img_toggle)
                ),
            );
        }
    }
    changed
}

/// Synchronizes ANY action with our universal virtual-page store (`linux_citizen_pages.json`)
/// during `will_appear`:
/// - Brand-new action dropped onto the deck -> automatically saves onto the CURRENT active page!
/// - Existing pinned action -> loads its locked `pinned_settings` and stays visible everywhere.
/// - Existing unpinned action -> loads its saved settings for the current active page, OR blanks
///   out cleanly (`render_empty_virtual_slot_svg()`) if not configured on this page yet.
/// Returns `true` when the slot is active/visible on the current page (caller should paint its icon).
async fn sync_slot_on_appear<T: Serialize + DeserializeOwned>(
    engine: &PluginEngine,
    i: &Instance,
    uuid: &str,
    identifier: &str,
    cur: &mut T,
    incoming_pinned: bool,
    force_push_settings: bool,
    is_brand_new: bool,
) -> bool {
    // Ensure fresh OpenDeck startup or switching into a profile (e.g. `Default` -> `Linux Citizen`)
    // ALWAYS starts cleanly on Home Page 1 before any key/dial resolves its virtual page slot!
    engine.note_slot_appeared(&i.instance_id);

    let incoming_val = serde_json::to_value(&*cur).unwrap_or(serde_json::Value::Null);
    let (_active, pinned, visible, saved_opt) =
        register_or_load_slot(&i.instance_id, uuid, &incoming_val, incoming_pinned, is_brand_new);

    if !visible {
        if let Some(blank) = PluginEngine::blank_settings_for_uuid(uuid, identifier, &i.instance_id) {
            engine.page_swap_guard.insert(i.instance_id.clone(), SystemTime::now());
            let _ = i.set_settings(&blank).await;
            let _ = i.send_to_property_inspector(&blank).await;
        } else {
            let _ = i.send_to_property_inspector(&*cur).await;
        }
        let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        let page_payload = engine.build_active_page_payload(&i.instance_id);
        let _ = i.send_to_property_inspector(&page_payload).await;
        return false;
    }

    let mut restored_diff = false;
    let (device_id, _) = parse_device_and_slot(&i.instance_id);
    let active_page = get_active_page(&device_id);

    if let Some(mut saved_val) = saved_opt {
        // Standalone dragged key morphed into Page Navigator / hosted action on this virtual page!
        if uuid != PageNavAction::UUID {
            if let Some(mut pgn) = PluginEngine::extract_virtual_nav_override(&saved_val) {
                engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut pgn);
                engine.apply_page_nav_icon(i, &device_id, &pgn, false).await;
                let page_payload = engine.build_active_page_payload(&i.instance_id);
                let _ = i.send_to_property_inspector(&page_payload).await;
                return false;
            }
        }

        if let Some(obj) = saved_val.as_object_mut() {
            obj.insert("instance_id".into(), serde_json::Value::String(i.instance_id.clone()));
            obj.insert("pinned_to_slot".into(), serde_json::Value::Bool(pinned));
            let is_hosted_pgn = uuid == PageNavAction::UUID
                && obj.get("nav_mode").and_then(|v| v.as_str()) == Some("hosted");
            if is_hosted_pgn {
                if let Ok(mut pgn) = serde_json::from_value::<PageNavSettings>(serde_json::Value::Object(obj.clone())) {
                    engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut pgn);
                    if let Ok(norm) = serde_json::to_value(&pgn) {
                        saved_val = norm;
                    }
                }
            } else {
                obj.insert("identifier".into(), serde_json::Value::String(identifier.to_string()));
            }
        }
        if saved_val != incoming_val {
            if let Ok(loaded) = serde_json::from_value::<T>(saved_val) {
                *cur = loaded;
                restored_diff = true;
            }
        }
    }

    if force_push_settings || restored_diff {
        engine.page_swap_guard.insert(i.instance_id.clone(), SystemTime::now());
        let _ = i.set_settings(&*cur).await;
    }
    let _ = i.send_to_property_inspector(&*cur).await;
    let page_payload = engine.build_active_page_payload(&i.instance_id);
    let _ = i.send_to_property_inspector(&page_payload).await;
    true
}

/// Persists user-initiated `did_receive_settings` updates onto the currently active virtual page
/// (or `pinned_settings` if `pinned == true`), while ignoring 500ms echoes from `broadcast_virtual_page_change`.
/// Returns `true` when the slot is active/visible on the current page.
fn persist_if_user_edit<T: Serialize>(
    engine: &PluginEngine,
    i: &Instance,
    uuid: &str,
    s: &T,
    pinned: bool,
) -> bool {
    if !engine.is_in_page_swap(&i.instance_id) {
        if let Ok(val) = serde_json::to_value(s) {
            save_slot_settings_for_active_page(&i.instance_id, uuid, &val, pinned);
        }
        return true;
    }
    is_slot_active_now(&i.instance_id)
}

// --- Shared Key Execution Helpers (Zero-Duplication between Standalone Actions & Hosted Virtual Slots) ---
//
// FOR HUMANS:
// Whether you place a Citizen Keybind, Custom Keybind, Macro, Live Statistics, Start SC, or End SC
// directly on OpenDeck OR plug it into a Page Navigator virtual page slot, both paths run the
// EXACT SAME code below — zero duplicate "fake" action copies!

async fn execute_citizen_key_up(engine: &PluginEngine, i: &Instance, s: &CitizenKeySettings) {
    engine.release_live_hold(&i.instance_id);
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    log_event("BACKEND", "KEY", "INFO", &format!("{} key_up (action='{}', mode='{}')", s.identifier, s.action_id, s.hold_mode));
    handle_toggle_release(engine, i, CitizenKeyAction::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
}

async fn execute_citizen_key_down(engine: &PluginEngine, i: &Instance, s: &CitizenKeySettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    if !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    }
    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "KEY", "WARN", &format!("{} key_down ignored (60ms debounce)", s.identifier));
        return;
    }
    if s.action_id.is_empty() {
        log_event("BACKEND", "KEY", "WARN", &format!("{} key_down: no Star Citizen action assigned.", s.identifier));
        return;
    }
    if let Some(seq) = engine.resolved_binds.get(&s.action_id) {
        if seq.value().is_empty() {
            log_event("BACKEND", "KEY", "WARN", &format!("{} key_down: action='{}' is UNBOUND in actionmaps.xml.", s.identifier, s.action_id));
        } else {
            log_event(
                "BACKEND",
                "KEY",
                "INFO",
                &format!(
                    "{} key_down -> action='{}' resolved='{}' mode='{}'",
                    s.identifier, s.action_id, seq.value(), s.hold_mode
                ),
            );
            engine.dispatch_key_press(
                &i.instance_id,
                &s.identifier,
                seq.value(),
                &s.hold_mode,
                s.hold_duration_ms,
            );
        }
    } else {
        log_event("BACKEND", "KEY", "WARN", &format!("{} key_down: action='{}' has no keybind (NONE).", s.identifier, s.action_id));
    }
}

async fn execute_custom_key_up(engine: &PluginEngine, i: &Instance, s: &CustomKeySettings) {
    engine.release_live_hold(&i.instance_id);
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    log_event("BACKEND", "KEY", "INFO", &format!("{} key_up (key='{}', mode='{}')", s.identifier, s.key, s.hold_mode));
    handle_toggle_release(engine, i, CustomKeyAction::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
}

async fn execute_custom_key_down(engine: &PluginEngine, i: &Instance, s: &CustomKeySettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    if !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    }
    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "KEY", "WARN", &format!("{} key_down ignored (60ms debounce)", s.identifier));
        return;
    }
    if s.key.is_empty() {
        log_event("BACKEND", "KEY", "WARN", &format!("{} key_down: no custom key sequence set.", s.identifier));
        return;
    }
    log_event(
        "BACKEND",
        "KEY",
        "INFO",
        &format!("{} key_down -> custom_key='{}' mode='{}'", s.identifier, s.key, s.hold_mode),
    );
    engine.dispatch_key_press(
        &i.instance_id,
        &s.identifier,
        &s.key,
        &s.hold_mode,
        s.hold_duration_ms,
    );
}

async fn execute_group_key_up(engine: &PluginEngine, i: &Instance, s: &GroupSettings) {
    engine.release_named_hold(&format!("macro:{}", i.instance_id));
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    handle_toggle_release(engine, i, GroupAction::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
}

async fn execute_group_key_down(engine: &PluginEngine, i: &Instance, s: &GroupSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    if !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    }
    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "MACRO", "WARN", &format!("{} key_down ignored (60ms debounce)", s.identifier));
        return;
    }
    if s.entries.is_empty() {
        log_event("BACKEND", "MACRO", "WARN", &format!("{} key_down: macro has 0 steps.", s.identifier));
        return;
    }

    let tok = engine.hold_token_counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    log_event(
        "BACKEND",
        "MACRO",
        "INFO",
        &format!("{} key_down -> queuing {} macro step(s)", s.identifier, s.entries.len()),
    );
    let _ = engine.worker.tx.send(WorkJob::Sequence {
        hold_key: format!("macro:{}", i.instance_id),
        token: tok,
        entries: s.entries.clone(),
    });
}

async fn execute_task_kill_key_up(engine: &PluginEngine, i: &Instance, s: &TaskKillSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    handle_toggle_release(engine, i, TaskKillAction::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
}

async fn execute_task_kill_key_down(engine: &PluginEngine, i: &Instance, s: &TaskKillSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    if !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    }
    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "KILL", "WARN", &format!("{} key_down ignored (60ms debounce)", s.identifier));
        return;
    }
    let custom_cmd = s.custom_command.trim();
    if !custom_cmd.is_empty() {
        log_event("BACKEND", "KILL", "WARN", &format!("{} key_down -> executing custom command `{}`", s.identifier, custom_cmd));
        let mut cmd = if is_running_in_flatpak() && !custom_cmd.starts_with("flatpak-spawn") {
            host_command("sh")
        } else {
            std::process::Command::new("sh")
        };
        match cmd.arg("-c").arg(custom_cmd).spawn() {
            Ok(mut child) => {
                tokio::task::spawn_blocking(move || {
                    let _ = child.wait();
                });
            }
            Err(err) => {
                log_event("BACKEND", "KILL", "ERROR", &format!("{} failed to spawn custom kill command: {}", s.identifier, err));
            }
        }
    } else {
        log_event("BACKEND", "KILL", "WARN", &format!("{} key_down -> executing `pkill -9 -if 'StarCitizen\\.exe'`", s.identifier));
        match host_command("pkill").arg("-9").arg("-if").arg("StarCitizen\\.exe").spawn() {
            Ok(mut child) => {
                tokio::task::spawn_blocking(move || {
                    let _ = child.wait();
                });
            }
            Err(err) => {
                log_event("BACKEND", "KILL", "ERROR", &format!("{} failed to spawn pkill: {}", s.identifier, err));
            }
        }
    }
}

async fn execute_statistics_key_up(engine: &PluginEngine, i: &Instance, s: &StatisticsSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    let stats = engine.get_live_stats_cached(false).await;
    let _ = update_stat_button_ui(engine, i, s, &stats).await;
}

async fn execute_statistics_key_down(engine: &PluginEngine, i: &Instance, s: &StatisticsSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    log_event("BACKEND", "STATS", "INFO", &format!("{} key_down -> forced telemetry refresh (stat='{}')", s.identifier, s.display_stat));
    engine.last_stat_renders.remove(&i.instance_id);
    let stats = engine.get_live_stats_cached(true).await;
    let _ = update_stat_button_ui(engine, i, s, &stats).await;
}

/// Paints the smart `Start Star Citizen` key icon: automatically shows the **End Star Citizen**
/// OLED Penguin icon whenever `auto_end_when_running` is ON and `StarCitizen.exe` is active!
pub(crate) async fn apply_start_game_icon(
    engine: &PluginEngine,
    i: &Instance,
    s: &StartGameSettings,
    is_pressed: bool,
) {
    let end_mode = s.auto_end_when_running && is_sc_game_running();
    engine.last_start_game_mode.insert(i.instance_id.clone(), end_mode);
    if end_mode {
        let end_ico = get_oled_icon_for_action(TaskKillAction::UUID, is_pressed);
        if !end_ico.is_empty() {
            let _ = i.set_image(Some(end_ico), None).await;
            return;
        }
    }
    if is_pressed && !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    } else {
        apply_action_icon(i, StartGameAction::UUID, &s.img_default).await;
    }
}

async fn execute_start_game_key_up(engine: &PluginEngine, i: &Instance, s: &StartGameSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }
    let was_auto_end = engine
        .auto_end_pressed
        .remove(&i.instance_id)
        .map(|(_, ts)| ts.elapsed().unwrap_or(Duration::from_secs(99)) < Duration::from_secs(3))
        .unwrap_or(false);
    if was_auto_end || (s.auto_end_when_running && is_sc_game_running()) {
        apply_start_game_icon(engine, i, s, false).await;
        return;
    }
    engine.last_start_game_mode.insert(i.instance_id.clone(), false);
    handle_toggle_release(engine, i, StartGameAction::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
}

/// Checks if `key_down` on `instance_id` just flipped the active virtual page (<2s ago).
/// When true, releases any holds and tells `key_up` to bail out so releasing a navigation press
/// NEVER triggers the NEW destination page's action or flips its `img_toggle` state!
fn consume_recent_page_flip(engine: &PluginEngine, instance_id: &str) -> bool {
    if let Some((_, ts)) = engine.page_flipped_on_down.remove(instance_id) {
        if ts.elapsed().unwrap_or(Duration::from_secs(99)) < Duration::from_secs(2) {
            engine.release_live_hold(instance_id);
            engine.release_named_hold(&format!("macro:{}", instance_id));
            return true;
        }
    }
    false
}

async fn execute_start_game_key_down(engine: &PluginEngine, i: &Instance, s: &StartGameSettings) {
    if !is_slot_active_now(&i.instance_id) {
        return;
    }

    // Smart Auto-End mode: when `StarCitizen.exe` is already running and `auto_end_when_running`
    // is enabled, this same key acts as **End Star Citizen** (icon + terminate action)!
    if s.auto_end_when_running && is_sc_game_running() {
        engine.auto_end_pressed.insert(i.instance_id.clone(), SystemTime::now());
        apply_start_game_icon(engine, i, s, true).await;
        if engine.should_debounce(&i.instance_id) {
            log_event("BACKEND", "KILL", "WARN", &format!("{} key_down [auto-end] ignored (60ms debounce)", s.identifier));
            return;
        }
        let end_cmd = s.end_command.trim();
        if !end_cmd.is_empty() {
            log_event("BACKEND", "KILL", "WARN", &format!("{} key_down [auto-end] -> executing custom end command `{}`", s.identifier, end_cmd));
            let mut cmd = if is_running_in_flatpak() && !end_cmd.starts_with("flatpak-spawn") {
                host_command("sh")
            } else {
                std::process::Command::new("sh")
            };
            match cmd.arg("-c").arg(end_cmd).spawn() {
                Ok(mut child) => {
                    tokio::task::spawn_blocking(move || {
                        let _ = child.wait();
                    });
                }
                Err(err) => {
                    log_event("BACKEND", "KILL", "ERROR", &format!("{} [auto-end] failed to spawn custom end command: {}", s.identifier, err));
                }
            }
        } else {
            log_event("BACKEND", "KILL", "WARN", &format!("{} key_down [auto-end] -> executing `pkill -9 -if 'StarCitizen\\.exe'`", s.identifier));
            match host_command("pkill").arg("-9").arg("-if").arg("StarCitizen\\.exe").spawn() {
                Ok(mut child) => {
                    tokio::task::spawn_blocking(move || {
                        let _ = child.wait();
                    });
                }
                Err(err) => {
                    log_event("BACKEND", "KILL", "ERROR", &format!("{} [auto-end] failed to spawn pkill: {}", s.identifier, err));
                }
            }
        }
        return;
    }

    if !s.img_pressed.is_empty() {
        let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
    }
    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "LAUNCH", "WARN", &format!("{} key_down ignored (60ms debounce)", s.identifier));
        return;
    }

    // Single-instance guard #1: never spawn a second copy if Star Citizen or RSI Launcher is already running!
    if let Some((proc_name, pid)) = find_running_sc_process() {
        let msg = format!(
            "{} launch skipped: {} is already running (PID={}).",
            s.identifier, proc_name, pid
        );
        engine.add_activity("LAUNCH", &msg);
        return;
    }

    // Single-instance guard #2: 10-second launch cooldown while Wine / Lutris / LUG warms up
    if let Some(rem) = engine.check_launch_cooldown(10) {
        let msg = format!(
            "{} launch skipped: already starting ({}s cooldown remaining).",
            s.identifier, rem
        );
        engine.add_activity("LAUNCH", &msg);
        return;
    }

    let custom_cmd = s.custom_command.trim();
    if !custom_cmd.is_empty() {
        engine.mark_game_launched();
        engine.add_activity("LAUNCH", &format!("{} running custom launch command: {}", s.identifier, custom_cmd));
        let mut cmd = if is_running_in_flatpak() && !custom_cmd.starts_with("flatpak-spawn") {
            host_command("sh")
        } else {
            std::process::Command::new("sh")
        };
        match cmd.arg("-c").arg(custom_cmd).spawn() {
            Ok(mut child) => {
                let msg = format!("{} custom launch command started (PID={})", s.identifier, child.id());
                engine.add_activity("LAUNCH", &msg);
                tokio::task::spawn_blocking(move || {
                    let _ = child.wait();
                });
            }
            Err(e) => {
                let msg = format!("{} custom launch command failed: {}", s.identifier, e);
                engine.add_activity("LAUNCH", "Critical: Failed to spawn custom launch command.");
                log_event("BACKEND", "LAUNCH", "ERROR", &msg);
            }
        }
        return;
    }

    let root = engine.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
    if root.is_empty() {
        let msg = format!("{} key_down failed: Star Citizen Install Root is not set (Settings -> Global).", s.identifier);
        engine.add_activity("LAUNCH", &msg);
        return;
    }

    let wine_bin = resolve_wine_command(&root);
    let launcher_exe = "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe";
    engine.mark_game_launched();
    engine.add_activity("LAUNCH", &format!("{} launching RSI Launcher via '{}' (WINEPREFIX='{}')", s.identifier, wine_bin, root));

    let spawn_res = if is_running_in_flatpak() {
        std::process::Command::new("flatpak-spawn")
            .arg("--host")
            .arg(format!("--env=WINEPREFIX={}", root))
            .arg(&wine_bin)
            .arg(launcher_exe)
            .spawn()
    } else {
        std::process::Command::new(&wine_bin)
            .env("WINEPREFIX", &root)
            .arg(launcher_exe)
            .spawn()
    };

    match spawn_res {
        Ok(mut child) => {
            let msg = format!("{} RSI Launcher started (PID={})", s.identifier, child.id());
            engine.add_activity("LAUNCH", &msg);
            tokio::task::spawn_blocking(move || {
                let _ = child.wait();
            });
        }
        Err(e) => {
            let msg = format!("{} direct launch failed using '{}': {}", s.identifier, wine_bin, e);
            engine.add_activity("LAUNCH", "Critical: Failed to spawn wine process.");
            log_event("BACKEND", "LAUNCH", "ERROR", &msg);
        }
    }
}

// --- 1. Citizen Key Bind (Auto-synced in-game Star Citizen keybinds) ---

/// Press a deck key -> looks up the live Star Citizen bind in `engine.resolved_binds` and types it.
pub struct CitizenKeyAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for CitizenKeyAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CitizenKey";
    type Settings = CitizenKeySettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CZB", &self.engine.citizen_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            Some((&mut cur.auto_default_icon, &mut cur.auto_pressed_icon)),
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            apply_action_icon(i, Self::UUID, &cur.img_default).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        let resolved = self
            .engine
            .resolved_binds
            .get(&s.action_id)
            .map(|r| r.value().clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "NONE".to_string());
        if !self.engine.is_in_page_swap(&i.instance_id) {
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> action_id='{}' resolved_key='{}' mode='{}' ({}ms) {}",
                    s.identifier,
                    s.action_id,
                    resolved,
                    s.hold_mode,
                    s.hold_duration_ms,
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        if visible {
            apply_action_icon(i, Self::UUID, &s.img_default).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.release_live_hold(&i.instance_id);
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.citizen_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_citizen_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_citizen_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

// --- 2. Custom Key Bind (Manual virtual keyboard combos) ---

/// Press a deck key -> types the exact custom key combo saved by `Custom_Key.html`.
pub struct CustomKeyAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for CustomKeyAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CustomKey";
    type Settings = CustomKeySettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CKB", &self.engine.custom_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            None,
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            apply_action_icon(i, Self::UUID, &cur.img_default).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> custom_key='{}' mode='{}' ({}ms) {}",
                    s.identifier,
                    if s.key.is_empty() { "NONE" } else { &s.key },
                    s.hold_mode,
                    s.hold_duration_ms,
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        if visible {
            apply_action_icon(i, Self::UUID, &s.img_default).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.release_live_hold(&i.instance_id);
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.custom_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_custom_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_custom_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

// --- 3. Custom Group Bind (Timed multi-step macros) ---

/// Press a deck key -> sends an ordered list of custom/Citizen steps with delays to `InputWorker`.
pub struct GroupAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for GroupAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.CustomGroupBind";
    type Settings = GroupSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CGB", &self.engine.group_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            None,
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            apply_action_icon(i, Self::UUID, &cur.img_default).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> macro_steps={} {}",
                    s.identifier,
                    s.entries.len(),
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        if visible {
            apply_action_icon(i, Self::UUID, &s.img_default).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.release_named_hold(&format!("macro:{}", i.instance_id));
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.group_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_group_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_group_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

// --- 4. Force Kill Game (Emergency process terminator) ---

/// Press a deck key -> immediately kills a frozen `StarCitizen.exe` process via `pkill -9`.
pub struct TaskKillAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for TaskKillAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.TaskKill";
    type Settings = TaskKillSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "FKG", &self.engine.task_kill_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            None,
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            apply_action_icon(i, Self::UUID, &cur.img_default).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            let cmd_note = if s.custom_command.trim().is_empty() {
                "cmd=default".to_string()
            } else {
                format!("cmd=custom('{}')", s.custom_command.trim())
            };
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!("{} updated -> {} {}", s.identifier, cmd_note, summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)),
            );
        }
        if visible {
            apply_action_icon(i, Self::UUID, &s.img_default).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.task_kill_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_task_kill_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_task_kill_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

// --- 5. Live Statistics (Dynamic SVG telemetry HUD button) ---

/// Displays live PC & Star Citizen metrics on the button; pressing forces an immediate refresh.
pub struct StatisticsAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for StatisticsAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.Statistics";
    type Settings = StatisticsSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STA", &self.engine.stats_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.display_stat.is_empty() {
            cur.display_stat = "None".into();
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        // Live Statistics renders live telemetry directly onto the key — keep icon slots clear
        // so nothing ever obscures or flashes over live CPU/GPU/RAM/Ping readouts.
        if !cur.img_default.is_empty() || !cur.img_pressed.is_empty() || !cur.img_toggle.is_empty() {
            cur.img_default.clear();
            cur.img_pressed.clear();
            cur.img_toggle.clear();
            cur.default_icons_initialized = true;
            dirty = true;
        }
        self.engine.last_stat_renders.remove(&i.instance_id);
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            let stats = self.engine.get_live_stats_cached(false).await;
            let _ = update_stat_button_ui(&self.engine, i, &cur, &stats).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> display_stat='{}' {}",
                    s.identifier,
                    s.display_stat,
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        self.engine.last_stat_renders.remove(&i.instance_id);
        if visible {
            let stats = self.engine.get_live_stats_cached(false).await;
            let _ = update_stat_button_ui(&self.engine, i, s, &stats).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.stats_ids.remove(&i.instance_id);
        self.engine.last_stat_renders.remove(&i.instance_id);
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_statistics_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_statistics_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        s: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestLiveStats" {
                let stats = self.engine.get_live_stats_cached(false).await;
                // If this Statistics slot is currently morphed/swapped to a virtual Page Nav or
                // hosted action on this page, NEVER paint Statistics over its icon!
                if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
                    if pgn.nav_mode == "hosted" && pgn.hosted_action == "stats" {
                        let mut st: StatisticsSettings =
                            serde_json::from_value(pgn.hosted_settings).unwrap_or_default();
                        if st.display_stat.is_empty() { st.display_stat = "None".into(); }
                        st.identifier = pgn.identifier;
                        st.instance_id = i.instance_id.clone();
                        st.img_default.clear();
                        st.img_pressed.clear();
                        st.img_toggle.clear();
                        let _ = update_stat_button_ui(&self.engine, i, &st, &stats).await;
                    }
                } else if is_slot_active_now(&i.instance_id) {
                    let _ = update_stat_button_ui(&self.engine, i, s, &stats).await;
                } else {
                    let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateLiveStats",
                        "payload": stats
                    }))
                    .await;
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await
    }
}

// --- 6. App Volume Control (Encoder Dial for PipeWire / PulseAudio) ---

/// Twist the dial -> raises/lowers that app's volume by 2% per tick; push dial -> toggles mute.
pub struct AppVolumeAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for AppVolumeAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.AppVolumeControl";
    type Settings = AppVolumeSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "AVC", &self.engine.avol_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            Some((&mut cur.auto_default_icon, &mut cur.auto_pressed_icon)),
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        self.engine.avol_settings.insert(i.instance_id.clone(), cur.clone());
        self.engine.last_avol_renders.remove(&i.instance_id);
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            self.engine.avol_settings.insert(i.instance_id.clone(), cur.clone());
            let _ = self.update_dial_ui_cached(i, &cur, true, true).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.avol_ids.remove(&i.instance_id);
        self.engine.cached_audio_apps.remove(&i.instance_id);
        self.engine.avol_settings.remove(&i.instance_id);
        self.engine.last_avol_renders.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }
        // Only repaint if connected (keep offline dials cleanly greyed out with no flash)
        let apps = self.get_cached_apps(&i.instance_id, &s.application_name, false);
        if apps.is_empty() {
            let _ = Self::render_dial_svg_static(&self.engine, i, s, None, false).await;
            return Ok(());
        }
        log_event("BACKEND", "DIAL", "INFO", &format!("{} dial_up (app='{}')", s.identifier, s.application_name));
        let _ = Self::render_dial_svg_static(&self.engine, i, s, apps.first(), true).await;
        Ok(())
    }

    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }
        if s.application_name.is_empty() {
            log_event("BACKEND", "DIAL", "WARN", &format!("{} dial_down: no audio app assigned.", s.identifier));
            return Ok(());
        }
        // Always fetch fresh stream(s) on press so reopened apps reconnect instantly, and
        // completely block pressing (including pressed icon flash) while app is offline!
        let mut apps = self.get_cached_apps(&i.instance_id, &s.application_name, true);
        if apps.is_empty() {
            log_event(
                "BACKEND",
                "DIAL",
                "WARN",
                &format!("{} dial_down ignored: '{}' is OFFLINE (waiting for app).", s.identifier, s.application_name),
            );
            let _ = Self::render_dial_svg_static(&self.engine, i, s, None, false).await;
            let _ = i
                .send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"}))
                .await;
            return Ok(());
        }

        let has_pressed_icon = !s.img_pressed.is_empty();
        if has_pressed_icon {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }

        // Compute ONE shared target mute state across all streams belonging to this app so
        // multi-stream apps (e.g. Firefox with multiple tabs) never end up out of phase!
        let all_currently_muted = apps.iter().all(|a| a.is_muted);
        let new_muted = !all_currently_muted;
        let mut any_ok = false;
        for app in &mut apps {
            if toggle_app_mute_by_index(app.index, app.is_master, app.is_source, all_currently_muted) {
                any_ok = true;
                app.is_muted = new_muted;
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!(
                        "{} dial_down -> set mute={} for '{}' (index={}, source={})",
                        s.identifier, new_muted, app.name, app.index, app.is_source
                    ),
                );
            }
        }
        if !any_ok {
            // Stream closed right before mute command — re-check cleanly
            apps = find_matching_apps(&s.application_name);
        }
        self.engine
            .cached_audio_apps
            .insert(i.instance_id.clone(), (SystemTime::now(), apps.clone()));
        if !has_pressed_icon || apps.is_empty() {
            let _ = Self::render_dial_svg_static(&self.engine, i, s, apps.first(), true).await;
        }
        let _ = i
            .send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"}))
            .await;
        Ok(())
    }

    async fn dial_rotate(
        &self,
        i: &Instance,
        s: &Self::Settings,
        delta: i16,
        _pressed: bool,
    ) -> OpenActionResult<()> {
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }
        if s.application_name.is_empty() {
            log_event("BACKEND", "DIAL", "WARN", &format!("{} dial_rotate (delta={}): no audio app assigned.", s.identifier, delta));
            return Ok(());
        }

        // Fast path: reuse cached PulseAudio/PipeWire stream index (2s TTL) when connected;
        // automatically re-queries `pactl` when empty OR if the cached stream index disappeared!
        let mut apps = self.get_cached_apps(&i.instance_id, &s.application_name, false);
        if apps.is_empty() {
            log_event(
                "BACKEND",
                "DIAL",
                "WARN",
                &format!("{} dial_rotate ignored: '{}' is OFFLINE (waiting for app).", s.identifier, s.application_name),
            );
            let _ = Self::render_dial_svg_static(&self.engine, i, s, None, false).await;
            return Ok(());
        }

        let current_vol = apps.first().map(|a| a.volume_percent).unwrap_or(s.default_volume);
        let new_vol = (current_vol + (delta as f32 * 2.0)).clamp(0.0, 100.0);

        let mut any_ok = false;
        for app in &mut apps {
            if set_app_volume_by_index(app.index, app.is_master, app.is_source, new_vol) {
                any_ok = true;
                app.volume_percent = new_vol;
            }
        }

        // Self-healing auto-reconnect: if the cached index just died (e.g. Firefox restarted),
        // immediately re-scan PipeWire for the new stream index and apply volume cleanly!
        if !any_ok {
            apps = find_matching_apps(&s.application_name);
            if apps.is_empty() {
                self.engine
                    .cached_audio_apps
                    .insert(i.instance_id.clone(), (SystemTime::now(), Vec::new()));
                let _ = Self::render_dial_svg_static(&self.engine, i, s, None, false).await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"}))
                    .await;
                return Ok(());
            }
            let fresh_vol = apps.first().map(|a| a.volume_percent).unwrap_or(new_vol);
            let retry_vol = (fresh_vol + (delta as f32 * 2.0)).clamp(0.0, 100.0);
            for app in &mut apps {
                if set_app_volume_by_index(app.index, app.is_master, app.is_source, retry_vol) {
                    app.volume_percent = retry_vol;
                }
            }
        }

        let final_vol = apps.first().map(|a| a.volume_percent).unwrap_or(new_vol);
        let first = &apps[0];
        log_event(
            "BACKEND",
            "DIAL",
            "INFO",
            &format!(
                "{} dial_rotate (delta={:+}) -> '{}' (index={}) vol {:.0}% -> {:.0}%",
                s.identifier, delta, first.name, first.index, current_vol, final_vol
            ),
        );

        self.engine
            .cached_audio_apps
            .insert(i.instance_id.clone(), (SystemTime::now(), apps.clone()));

        let mut cur = s.clone();
        cur.default_volume = final_vol;
        self.engine.avol_settings.insert(i.instance_id.clone(), cur.clone());
        let _ = Self::render_dial_svg_static(&self.engine, i, &cur, apps.first(), true).await;
        // Persist updated `default_volume` without arming `page_swap_guard` (which would drop
        // immediate PI edits); `did_receive_settings` detects volume-only echoes cleanly!
        let _ = i.set_settings(&cur).await;
        let _ = i
            .send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"}))
            .await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let is_swap = self.engine.is_in_page_swap(&i.instance_id);
        // Detect volume-only echoes from `dial_rotate` (all visual & target fields unchanged) so we
        // skip redundant `pactl` polls & disk writes WITHOUT ever dropping real PI edits!
        let only_vol_echo = self.engine.avol_settings.get(&i.instance_id).map(|prev| {
            prev.application_name == s.application_name
                && prev.show_title == s.show_title
                && prev.show_vol == s.show_vol
                && prev.icon_preset == s.icon_preset
                && prev.img_default == s.img_default
                && prev.img_pressed == s.img_pressed
                && prev.img_toggle == s.img_toggle
                && prev.auto_default_icon == s.auto_default_icon
                && prev.auto_pressed_icon == s.auto_pressed_icon
                && prev.pinned_to_slot == s.pinned_to_slot
        }).unwrap_or(false);
        if only_vol_echo && !is_swap {
            self.engine.avol_settings.insert(i.instance_id.clone(), s.clone());
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        self.engine.avol_settings.insert(i.instance_id.clone(), s.clone());
        if is_swap {
            return Ok(());
        }
        log_event(
            "BACKEND",
            "SETTINGS",
            "INFO",
            &format!(
                "{} updated -> app='{}' icon_preset='{}' show_title={} show_vol={} {}",
                s.identifier,
                if s.application_name.is_empty() { "NONE" } else { &s.application_name },
                if s.icon_preset.is_empty() { "auto" } else { &s.icon_preset },
                s.show_title,
                s.show_vol,
                summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
            ),
        );
        if visible {
            let _ = self.update_dial_ui_cached(i, s, true, true).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        s: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestPlayingApplications" {
                if let Ok(apps) = list_playing_applications() {
                    let _ = i
                        .send_to_property_inspector(&serde_json::json!({
                            "event": "playingApplications",
                            "payload": { "applications": apps }
                        }))
                        .await;
                    return Ok(());
                }
            }
            if event == "setAppVolume" {
                if let (Some(app), Some(vol)) = (
                    p.get("app").and_then(|v| v.as_str()),
                    p.get("vol").and_then(|v| v.as_f64()),
                ) {
                    log_event("BACKEND", "AUDIO", "INFO", &format!("UI slider -> set '{}' volume to {:.0}%", app, vol));
                    let _ = set_app_volume(app, vol as f32);
                    self.engine.cached_audio_apps.remove(&i.instance_id);
                    let _ = self.update_dial_ui_cached(i, s, true, true).await;
                }
                return Ok(());
            }
            if event == "toggleAppMute" {
                if let Some(app) = p.get("app").and_then(|v| v.as_str()) {
                    let muted = toggle_app_mute(app).unwrap_or(false);
                    log_event("BACKEND", "AUDIO", "INFO", &format!("UI mute button -> '{}' muted={}", app, muted));
                    let _ = self.update_dial_ui_cached(i, s, true, true).await;
                }
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await
    }
}

impl AppVolumeAction {
    /// Returns cached matching audio streams if less than 2 seconds old and non-empty; otherwise
    /// queries `pactl` once and caches the result so rapid dial turns stay smooth.
    fn get_cached_apps(&self, instance_id: &str, app_name: &str, force: bool) -> Vec<AppInfo> {
        if !force {
            if let Some(entry) = self.engine.cached_audio_apps.get(instance_id) {
                let (ts, apps) = entry.value();
                if !apps.is_empty()
                    && ts.elapsed().unwrap_or(Duration::from_secs(99)) < Duration::from_secs(2)
                {
                    return apps.clone();
                }
            }
        }
        let fresh = find_matching_apps(app_name);
        self.engine
            .cached_audio_apps
            .insert(instance_id.to_string(), (SystemTime::now(), fresh.clone()));
        fresh
    }

    async fn update_dial_ui_cached(
        &self,
        i: &Instance,
        s: &AppVolumeSettings,
        force_query: bool,
        force_redraw: bool,
    ) -> OpenActionResult<()> {
        if s.application_name.is_empty() {
            return Self::render_dial_svg_static(&self.engine, i, s, None, force_redraw).await;
        }
        let apps = self.get_cached_apps(&i.instance_id, &s.application_name, force_query);
        Self::render_dial_svg_static(&self.engine, i, s, apps.first(), force_redraw).await
    }

    /// Background monitor called every 2.5 seconds from `src/main.rs`:
    /// Runs ONE shared `pactl` query for all active Volume Dials so closed apps (like Firefox)
    /// automatically grey out to `OFFLINE` and automatically reconnect the moment they reopen!
    pub async fn refresh_all_volume_dials(engine: &PluginEngine) {
        let targets: Vec<(String, AppVolumeSettings)> = engine
            .avol_settings
            .iter()
            .filter(|r| !r.value().application_name.is_empty() && is_slot_active_now(r.key()))
            .map(|r| (r.key().clone(), r.value().clone()))
            .collect();
        if targets.is_empty() {
            return;
        }

        let all_apps = match tokio::task::spawn_blocking(list_playing_applications).await {
            Ok(Ok(list)) => list,
            _ => return,
        };

        for (inst_id, settings) in targets {
            let matched = match_apps_in_slice(&all_apps, &settings.application_name);
            engine
                .cached_audio_apps
                .insert(inst_id.clone(), (SystemTime::now(), matched.clone()));
            if let Some(inst) = openaction::get_instance(inst_id).await {
                let _ = Self::render_dial_svg_static(engine, &inst, &settings, matched.first(), false).await;
            }
        }
    }

    /// Draws a crisp high-contrast Star Citizen Cyan/White OLED vector SVG (0..100 coordinates)
    /// for any built-in audio or microphone icon preset, dynamically scaled to fit cleanly
    /// between the optional Title (top) and Vol% (bottom) overlays with zero clipping.
    ///
    /// FOR HUMANS:
    /// Gives Master Volume, Speakers, Headsets, Microphones, Voice Comms, and Game Audio
    /// unmistakable, razor-sharp Stream Deck icons instead of identical speaker emojis.
    fn render_audio_preset_svg(
        preset: &str,
        show_title: bool,
        show_vol: bool,
        opacity: &str,
    ) -> Option<String> {
        let inner = match preset {
            // 1. Master Mixer (3-band vertical faders — unmistakable Master Volume look!)
            "master_mixer" => {
                "<line x1='24' y1='14' x2='24' y2='86' stroke='#164a63' stroke-width='7' stroke-linecap='round'/>\
                 <line x1='24' y1='42' x2='24' y2='86' stroke='#00f0ff' stroke-width='7' stroke-linecap='round'/>\
                 <rect x='13' y='34' width='22' height='13' rx='4' fill='#e8fcff' stroke='#00f0ff' stroke-width='2.5'/>\
                 <line x1='50' y1='14' x2='50' y2='86' stroke='#164a63' stroke-width='7' stroke-linecap='round'/>\
                 <line x1='50' y1='26' x2='50' y2='86' stroke='#00f0ff' stroke-width='7' stroke-linecap='round'/>\
                 <rect x='39' y='19' width='22' height='13' rx='4' fill='#e8fcff' stroke='#00f0ff' stroke-width='2.5'/>\
                 <line x1='76' y1='14' x2='76' y2='86' stroke='#164a63' stroke-width='7' stroke-linecap='round'/>\
                 <line x1='76' y1='56' x2='76' y2='86' stroke='#00f0ff' stroke-width='7' stroke-linecap='round'/>\
                 <rect x='65' y='49' width='22' height='13' rx='4' fill='#e8fcff' stroke='#00f0ff' stroke-width='2.5'/>"
            }
            // 2. Master Rotary Knob (precision glowing gain dial)
            "master_knob" => {
                "<path d='M20 76 A38 38 0 1 1 80 76' fill='none' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <circle cx='50' cy='52' r='25' fill='#002436' stroke='#e8fcff' stroke-width='4.5'/>\
                 <line x1='50' y1='52' x2='66' y2='36' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <circle cx='50' cy='52' r='5' fill='#e8fcff'/>"
            }
            // 3. Classic Speaker + Sound Waves
            "speaker" => {
                "<path d='M14 38 H30 L52 19 V81 L30 62 H14 Z' fill='#e8fcff' stroke='#00f0ff' stroke-width='3' stroke-linejoin='round'/>\
                 <path d='M64 36 C71 43 71 57 64 64' fill='none' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <path d='M75 24 C88 38 88 62 75 76' fill='none' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>"
            }
            // 4. Stereo Desk Monitors (twin speakers)
            "speakers_stereo" => {
                "<rect x='11' y='15' width='33' height='70' rx='6' fill='#002436' stroke='#e8fcff' stroke-width='4'/>\
                 <circle cx='27.5' cy='32' r='6.5' fill='#00f0ff'/>\
                 <circle cx='27.5' cy='61' r='12' fill='none' stroke='#00f0ff' stroke-width='4.5'/>\
                 <circle cx='27.5' cy='61' r='4' fill='#e8fcff'/>\
                 <rect x='56' y='15' width='33' height='70' rx='6' fill='#002436' stroke='#e8fcff' stroke-width='4'/>\
                 <circle cx='72.5' cy='32' r='6.5' fill='#00f0ff'/>\
                 <circle cx='72.5' cy='61' r='12' fill='none' stroke='#00f0ff' stroke-width='4.5'/>\
                 <circle cx='72.5' cy='61' r='4' fill='#e8fcff'/>"
            }
            // 5. Subwoofer / Bass Cabinet
            "subwoofer" => {
                "<rect x='16' y='12' width='68' height='76' rx='9' fill='#002436' stroke='#e8fcff' stroke-width='4.5'/>\
                 <circle cx='50' cy='46' r='23' fill='#00121c' stroke='#00f0ff' stroke-width='5'/>\
                 <circle cx='50' cy='46' r='10' fill='#e8fcff'/>\
                 <rect x='34' y='76' width='32' height='5' rx='2.5' fill='#00f0ff'/>"
            }
            // 6. Gaming Headset with Boom Mic
            "headset" => {
                "<path d='M20 54 V46 C20 26 33 14 50 14 C67 14 80 26 80 46 V54' fill='none' stroke='#e8fcff' stroke-width='7' stroke-linecap='round'/>\
                 <rect x='12' y='46' width='16' height='30' rx='7' fill='#00f0ff'/>\
                 <rect x='72' y='46' width='16' height='30' rx='7' fill='#00f0ff'/>\
                 <path d='M78 74 C76 86 64 88 52 86' fill='none' stroke='#e8fcff' stroke-width='5' stroke-linecap='round'/>\
                 <circle cx='49' cy='86' r='5.5' fill='#00f0ff'/>"
            }
            // 7. Earbuds / In-Ear Monitors
            "earbuds" => {
                "<path d='M24 22 C14 22 12 38 22 44 L29 44 V78' fill='none' stroke='#e8fcff' stroke-width='6' stroke-linecap='round' stroke-linejoin='round'/>\
                 <circle cx='28' cy='33' r='11' fill='#00f0ff'/>\
                 <path d='M76 22 C86 22 88 38 78 44 L71 44 V78' fill='none' stroke='#e8fcff' stroke-width='6' stroke-linecap='round' stroke-linejoin='round'/>\
                 <circle cx='72' cy='33' r='11' fill='#00f0ff'/>"
            }
            // 8. Studio Condenser Microphone
            "mic_studio" => {
                "<rect x='35' y='12' width='30' height='46' rx='15' fill='#e8fcff' stroke='#00f0ff' stroke-width='3.5'/>\
                 <line x1='41' y1='26' x2='59' y2='26' stroke='#002436' stroke-width='3.5' stroke-linecap='round'/>\
                 <line x1='41' y1='35' x2='59' y2='35' stroke='#002436' stroke-width='3.5' stroke-linecap='round'/>\
                 <line x1='41' y1='44' x2='59' y2='44' stroke='#002436' stroke-width='3.5' stroke-linecap='round'/>\
                 <path d='M24 44 C24 62 35 72 50 72 C65 72 76 62 76 44' fill='none' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <line x1='50' y1='72' x2='50' y2='86' stroke='#e8fcff' stroke-width='6' stroke-linecap='round'/>\
                 <line x1='33' y1='86' x2='67' y2='86' stroke='#e8fcff' stroke-width='6' stroke-linecap='round'/>"
            }
            // 9. Handheld / Boom Mic
            "mic_boom" => {
                "<circle cx='66' cy='30' r='17' fill='#00f0ff' stroke='#e8fcff' stroke-width='3.5'/>\
                 <line x1='54' y1='19' x2='78' y2='41' stroke='#001824' stroke-width='4'/>\
                 <path d='M51 39 L20 71 L29 80 L61 49 Z' fill='#e8fcff'/>\
                 <path d='M20 76 L13 85' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>"
            }
            // 10. Voice Comms / Radio Bubble
            "voice_comms" => {
                "<path d='M14 24 C14 17 20 12 28 12 H72 C80 12 86 17 86 24 V58 C86 65 80 70 72 70 H42 L24 86 V70 H28 C20 70 14 65 14 58 Z' fill='#002436' stroke='#e8fcff' stroke-width='4.5' stroke-linejoin='round'/>\
                 <line x1='34' y1='34' x2='34' y2='48' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <line x1='50' y1='26' x2='50' y2='56' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <line x1='66' y1='34' x2='66' y2='48' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>"
            }
            // 11. Game Audio Controller
            "game_audio" => {
                "<path d='M24 30 H76 C84 30 90 38 89 49 L85 73 C84 80 76 82 71 76 L62 65 H38 L29 76 C24 82 16 80 15 73 L11 49 C10 38 16 30 24 30 Z' fill='#002436' stroke='#e8fcff' stroke-width='4.5' stroke-linejoin='round'/>\
                 <line x1='29' y1='42' x2='29' y2='56' stroke='#00f0ff' stroke-width='5' stroke-linecap='round'/>\
                 <line x1='22' y1='49' x2='36' y2='49' stroke='#00f0ff' stroke-width='5' stroke-linecap='round'/>\
                 <circle cx='66' cy='45' r='4' fill='#00f0ff'/>\
                 <circle cx='75' cy='53' r='4' fill='#00f0ff'/>"
            }
            // 12. Music / Media Double Note
            "music_note" => {
                "<path d='M38 69 V24 L80 15 V61' fill='none' stroke='#e8fcff' stroke-width='7' stroke-linecap='round' stroke-linejoin='round'/>\
                 <line x1='38' y1='36' x2='80' y2='27' stroke='#00f0ff' stroke-width='6'/>\
                 <ellipse cx='29' cy='72' rx='12' ry='9' fill='#00f0ff'/>\
                 <ellipse cx='71' cy='64' rx='12' ry='9' fill='#00f0ff'/>"
            }
            // 13. Audio Waveform / Equalizer Bars
            "sound_wave" => {
                "<line x1='16' y1='40' x2='16' y2='60' stroke='#00f0ff' stroke-width='8' stroke-linecap='round'/>\
                 <line x1='33' y1='25' x2='33' y2='75' stroke='#e8fcff' stroke-width='8' stroke-linecap='round'/>\
                 <line x1='50' y1='14' x2='50' y2='86' stroke='#00f0ff' stroke-width='8' stroke-linecap='round'/>\
                 <line x1='67' y1='25' x2='67' y2='75' stroke='#e8fcff' stroke-width='8' stroke-linecap='round'/>\
                 <line x1='84' y1='40' x2='84' y2='60' stroke='#00f0ff' stroke-width='8' stroke-linecap='round'/>"
            }
            // 14. System Alerts / Bell
            "bell_alerts" => {
                "<path d='M50 14 C33 14 25 27 25 45 V61 L16 72 H84 L75 61 V45 C75 27 67 14 50 14 Z' fill='#002436' stroke='#e8fcff' stroke-width='4.5' stroke-linejoin='round'/>\
                 <path d='M40 76 C41 83 45 87 50 87 C55 87 59 83 60 76' fill='none' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>"
            }
            // 15. Monitor / HDMI Display Audio
            "tv_monitor" => {
                "<rect x='11' y='16' width='78' height='52' rx='6' fill='#002436' stroke='#e8fcff' stroke-width='4.5'/>\
                 <line x1='50' y1='68' x2='50' y2='82' stroke='#e8fcff' stroke-width='6'/>\
                 <line x1='32' y1='82' x2='68' y2='82' stroke='#00f0ff' stroke-width='6' stroke-linecap='round'/>\
                 <path d='M36 36 H44 L54 27 V57 L44 48 H36 Z' fill='#00f0ff'/>\
                 <path d='M61 35 C66 39 66 45 61 49' fill='none' stroke='#00f0ff' stroke-width='4.5' stroke-linecap='round'/>"
            }
            _ => return None,
        };

        // Dynamically scale and center so the icon sits cleanly inside the visible area
        // without getting clipped by the top Title bar (y=0..46) or bottom Vol% bar (y=98..144).
        let (tx, ty, sc) = match (show_title, show_vol) {
            (true, true) => (44.0, 44.0, 0.56),
            (true, false) => (34.0, 52.0, 0.76),
            (false, true) => (34.0, 14.0, 0.76),
            (false, false) => (24.0, 24.0, 0.96),
        };

        Some(format!(
            "<g transform='translate({:.1},{:.1}) scale({:.2})' opacity='{}'>{}</g>",
            tx, ty, sc, opacity, inner
        ))
    }

    /// Immediately repaints one live Volume Dial slot (used by Deck Map after dial swaps/copies
    /// so physical Stream Deck+ touch strips update in <50ms without ever flashing OFFLINE!).
    pub async fn refresh_single_dial_live(
        engine: &PluginEngine,
        i: &Instance,
        s: &AppVolumeSettings,
    ) {
        engine.last_avol_renders.remove(&i.instance_id);
        if s.application_name.is_empty() {
            let _ = Self::render_dial_svg_static(engine, i, s, None, true).await;
            return;
        }
        let app_name = s.application_name.clone();
        let matched_list = tokio::task::spawn_blocking(move || find_matching_apps(&app_name))
            .await
            .unwrap_or_default();
        engine
            .cached_audio_apps
            .insert(i.instance_id.clone(), (SystemTime::now(), matched_list.clone()));
        let _ = Self::render_dial_svg_static(engine, i, s, matched_list.first(), true).await;
    }

    /// Renders the application icon (or user's custom Default/Toggle icon or chosen audio preset),
    /// name, live volume percentage, and mute/offline indicator as a 144x144 SVG directly from `AppInfo`.
    /// When `matched` is `None` (app closed or device disconnected), desaturates & dims the dial to
    /// an unmistakable greyed-out `OFFLINE` state until the app reconnects!
    async fn render_dial_svg_static(
        engine: &PluginEngine,
        i: &Instance,
        s: &AppVolumeSettings,
        matched: Option<&AppInfo>,
        force_redraw: bool,
    ) -> OpenActionResult<()> {
        if s.application_name.is_empty() {
            engine.last_avol_renders.remove(&i.instance_id);
            if s.img_default.is_empty() || s.auto_default_icon {
                let _ = i.set_image(Some(render_empty_virtual_slot_svg()), None).await;
            } else {
                apply_action_icon(i, Self::UUID, &s.img_default).await;
            }
            return Ok(());
        }

        let is_connected = matched.is_some();
        let mut current_vol = s.default_volume;
        let mut icon_data = "preset:speaker".to_string();
        let mut auto_preset: Option<&'static str> = None;
        let lower_name = s.application_name.to_lowercase();
        if s.application_name.starts_with("(Mic)") {
            icon_data = "preset:mic_studio".to_string();
            auto_preset = Some("mic_studio");
        } else if s.application_name.starts_with("(Master)")
            || s.application_name.contains("Master Volume")
        {
            icon_data = "preset:master_mixer".to_string();
            auto_preset = Some("master_mixer");
        } else if lower_name.contains("a50")
            || lower_name.contains("headset")
            || lower_name.contains("headphones")
        {
            icon_data = "preset:headset".to_string();
            auto_preset = Some("headset");
        } else if lower_name.contains("starcitizen") || lower_name.contains("star citizen") {
            icon_data = "preset:game_audio".to_string();
            auto_preset = Some("game_audio");
        } else if s.application_name.starts_with("(Device)") {
            icon_data = "preset:speaker".to_string();
            auto_preset = Some("speaker");
        }
        let mut is_preset_fallback = true;
        let mut is_muted = false;

        if let Some(app) = matched {
            current_vol = app.volume_percent;
            is_muted = app.is_muted;
            if let Some(uri) = &app.icon_uri {
                icon_data = uri.clone();
                if icon_data.starts_with("data:image") {
                    is_preset_fallback = false;
                }
            }
        }

        // Deduplicate idle background ticks so we only send `set_image` when something actually changed
        let render_key = (
            is_connected,
            if is_connected { current_vol.round() as i32 } else { -1 },
            is_muted,
            s.icon_preset.clone(),
            s.show_title,
            s.show_vol,
            s.img_default.len() + s.img_toggle.len(),
        );
        let prev_connected = engine.last_avol_renders.get(&i.instance_id).map(|r| r.value().0);
        if !force_redraw {
            if let Some(prev) = engine.last_avol_renders.get(&i.instance_id) {
                if *prev.value() == render_key {
                    return Ok(());
                }
            }
        }
        if prev_connected != Some(is_connected) {
            if is_connected {
                if let Some(app) = matched {
                    log_event(
                        "BACKEND",
                        "AUDIO",
                        "INFO",
                        &format!(
                            "{} '{}' CONNECTED (index={}, vol={:.0}%, muted={})",
                            s.identifier, app.name, app.index, app.volume_percent, app.is_muted
                        ),
                    );
                }
            } else {
                log_event(
                    "BACKEND",
                    "AUDIO",
                    "WARN",
                    &format!(
                        "{} '{}' is OFFLINE — dial greyed out & disabled until app reconnects",
                        s.identifier, s.application_name
                    ),
                );
            }
        }
        engine.last_avol_renders.insert(i.instance_id.clone(), render_key);

        // Even if the app is currently paused/closed (not actively outputting audio),
        // still resolve its real Linux desktop icon (Spotify, Firefox, Chrome, Discord, etc.)!
        let is_hardware_entry = s.application_name.starts_with("(Device)")
            || s.application_name.starts_with("(Master)")
            || s.application_name.starts_with("(Mic)");
        if is_preset_fallback && !is_hardware_entry {
            if let Some(real_uri) = extract_real_icon(&s.application_name) {
                icon_data = real_uri;
                is_preset_fallback = false;
            }
        }

        // Strip verbose prefix so hardware/mic titles read cleanly on the dial display (UTF-8 safe)
        let clean_title = if s.application_name == "(Master) Default System Output" {
            "Master Out"
        } else if s.application_name == "(Mic) Default Microphone" {
            "Default Mic"
        } else {
            s.application_name
                .strip_prefix("(Device) ")
                .or_else(|| s.application_name.strip_prefix("(Mic) "))
                .or_else(|| s.application_name.strip_prefix("(Master) "))
                .unwrap_or(&s.application_name)
        };
        let display_name: String = clean_title.chars().take(14).collect();

        let title_char_count = display_name.chars().count().max(1) as f64;
        let title_font_size = ((140.0 / (title_char_count * 0.55)).floor() as u32).clamp(12, 28);

        let title_bg = if s.show_title {
            if is_connected {
                "<rect x='0' y='0' width='144' height='46' fill='#00111a' opacity='0.85' />"
            } else {
                "<rect x='0' y='0' width='144' height='46' fill='#0b0e11' opacity='0.9' />"
            }
        } else {
            ""
        };
        let title_svg = if s.show_title {
            let t_color = if is_connected { "#e0f8ff" } else { "#76848c" };
            let escaped_title = display_name
                .to_uppercase()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
                .replace('\'', "&apos;");
            format!(
                "<text x='72' y='32' font-size='{}' fill='{}' font-weight='bold' font-family='sans-serif' text-anchor='middle'>{}</text>",
                title_font_size,
                t_color,
                escaped_title
            )
        } else {
            String::new()
        };

        let (vol_bg, vol_svg) = if !is_connected {
            // Unmistakable greyed-out OFFLINE badge whenever the bound app/device is not detected
            if s.show_vol {
                (
                    "<rect x='0' y='98' width='144' height='46' fill='#0b0e11' opacity='0.92' />",
                    "<text x='72' y='131' font-size='27' fill='#7d8b94' font-weight='900' font-family='sans-serif' text-anchor='middle'>OFFLINE</text>".to_string(),
                )
            } else {
                (
                    "<rect x='18' y='112' width='108' height='26' rx='6' fill='#0b0e11' stroke='#46525a' stroke-width='1.5' opacity='0.95' />",
                    "<text x='72' y='130' font-size='16' fill='#7d8b94' font-weight='900' font-family='sans-serif' text-anchor='middle'>OFFLINE</text>".to_string(),
                )
            }
        } else if s.show_vol {
            let vol_str = if is_muted {
                "MUTED".to_string()
            } else {
                format!("{:.0}%", current_vol)
            };
            let vol_char_count = vol_str.chars().count().max(1) as f64;
            let vol_font_size = ((140.0 / (vol_char_count * 0.55)).floor() as u32).clamp(16, 42);
            let vol_color = if is_muted { "#ff3c3c" } else { "#00f0ff" };
            (
                "<rect x='0' y='98' width='144' height='46' fill='#00111a' opacity='0.85' />",
                format!(
                    "<text x='72' y='134' font-size='{}' fill='{}' font-weight='900' font-family='sans-serif' text-anchor='middle'>{}</text>",
                    vol_font_size, vol_color, vol_str
                ),
            )
        } else {
            ("", String::new())
        };

        // Icon priority:
        //   1. Custom Toggle (Muted) image when connected & muted
        //   2. User-uploaded Custom Default image
        //   3. User-selected Audio/Mic Icon Preset dropdown (`s.icon_preset`)
        //   4. Automatic real Linux app logo (Spotify/Discord/Firefox/etc.) OR smart Style 5 OLED SVG
        //      (`master_mixer` for Master Volume, `speaker`/`headset` for Devices, `mic_studio` for Mics)
        let using_custom_toggle = is_connected && is_muted && !s.img_toggle.is_empty();
        let using_custom_default = !s.img_default.is_empty() && !s.auto_default_icon;
        let chosen_preset = s.icon_preset.trim();
        let has_explicit_preset = !chosen_preset.is_empty() && chosen_preset != "auto";
        let dim_opacity = if !is_connected {
            "0.26"
        } else if is_muted {
            "0.28"
        } else {
            "1.0"
        };
        let bg_fill = if is_connected { "#000a0f" } else { "#080a0c" };

        let (bg_svg, raw_icon_svg, mute_overlay) = if using_custom_toggle {
            (
                format!(
                    "<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />",
                    s.img_toggle
                ),
                String::new(),
                String::new(),
            )
        } else if using_custom_default {
            let opacity = if !is_connected {
                "0.26"
            } else if is_muted {
                "0.35"
            } else {
                "1.0"
            };
            let m_ov = if is_connected && is_muted {
                "<text x='72' y='74' font-size='110' fill='#ff3c3c' font-weight='bold' font-family='sans-serif' text-anchor='middle' dominant-baseline='central'>X</text>".to_string()
            } else {
                String::new()
            };
            (
                format!("<rect width='144' height='144' fill='{}' />", bg_fill),
                format!(
                    "<image x='0' y='0' width='144' height='144' href='{}' opacity='{}' preserveAspectRatio='xMidYMid slice' />",
                    s.img_default, opacity
                ),
                m_ov,
            )
        } else if has_explicit_preset {
            let preset_svg = Self::render_audio_preset_svg(
                chosen_preset,
                s.show_title,
                s.show_vol || !is_connected,
                dim_opacity,
            )
            .unwrap_or_else(|| {
                Self::render_audio_preset_svg("speaker", s.show_title, s.show_vol || !is_connected, dim_opacity)
                    .unwrap_or_default()
            });
            let m_ov = if is_connected && is_muted {
                "<text x='72' y='74' font-size='110' fill='#ff3c3c' font-weight='bold' font-family='sans-serif' text-anchor='middle' dominant-baseline='central'>X</text>".to_string()
            } else {
                String::new()
            };
            (
                format!("<rect width='144' height='144' fill='{}' />", bg_fill),
                preset_svg,
                m_ov,
            )
        } else {
            // Always render crisp vector SVG presets when no real desktop PNG icon exists (zero OS emojis!)
            let auto_icon = if !is_preset_fallback {
                format!(
                    "<image x='8' y='8' width='128' height='128' href='{}' opacity='{}' preserveAspectRatio='xMidYMid meet' />",
                    icon_data, dim_opacity
                )
            } else {
                let fallback_key = icon_data
                    .strip_prefix("preset:")
                    .or(auto_preset)
                    .unwrap_or("speaker");
                Self::render_audio_preset_svg(
                    fallback_key,
                    s.show_title,
                    s.show_vol || !is_connected,
                    dim_opacity,
                )
                .or_else(|| {
                    Self::render_audio_preset_svg(
                        "speaker",
                        s.show_title,
                        s.show_vol || !is_connected,
                        dim_opacity,
                    )
                })
                .unwrap_or_default()
            };
            let m_ov = if is_connected && is_muted {
                "<text x='72' y='74' font-size='110' fill='#ff3c3c' font-weight='bold' font-family='sans-serif' text-anchor='middle' dominant-baseline='central'>X</text>".to_string()
            } else {
                String::new()
            };
            (
                format!("<rect width='144' height='144' fill='{}' />", bg_fill),
                auto_icon,
                m_ov,
            )
        };

        // Desaturate icon to full grayscale when OFFLINE so it visibly looks greyed-out & disabled
        let (defs_svg, icon_svg) = if !is_connected && !raw_icon_svg.is_empty() {
            (
                "<defs><filter id='g'><feColorMatrix type='saturate' values='0'/></filter></defs>",
                format!("<g filter='url(#g)'>{}</g>", raw_icon_svg),
            )
        } else {
            ("", raw_icon_svg)
        };

        let svg = format!(
            "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>{}{}{}{}{}{}{}{}</svg>",
            defs_svg, bg_svg, icon_svg, mute_overlay, title_bg, title_svg, vol_bg, vol_svg
        );

        let b64 = general_purpose::STANDARD.encode(svg);
        let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await;
        Ok(())
    }
}

// --- 7. Custom Dial Control (Scroll Wheel OR Left / Right / Press / Toggle Keybinds) ---

/// Versatile encoder dial: supports classic Mouse Scroll Wheel (1x–10x sensitivity) OR independent
/// Left Turn, Right Turn, Dial Press, and Dial Toggle bindings—each selectable from Star Citizen
/// actions (`actionmaps.xml`) or Custom Virtual Keyboard combos with Tap / Hold / Timed Hold modes.
pub struct ScrollWheelAction {
    pub engine: Arc<PluginEngine>,
}

impl ScrollWheelAction {
    /// Resolves one `DialSlotBinding` into its live key sequence (`None` if unset or unbound).
    fn resolve_slot(&self, slot: &DialSlotBinding) -> Option<String> {
        match slot.bind_type.as_str() {
            "custom" => {
                let k = slot.key.trim();
                if k.is_empty() { None } else { Some(k.to_string()) }
            }
            "citizen" => {
                if slot.action_id.is_empty() {
                    return None;
                }
                self.engine
                    .resolved_binds
                    .get(&slot.action_id)
                    .map(|r| r.value().clone())
                    .filter(|s| !s.is_empty())
            }
            _ => None,
        }
    }

    fn slot_summary(slot: &DialSlotBinding) -> String {
        match slot.bind_type.as_str() {
            "custom" if !slot.key.is_empty() => format!("custom:{}({})", slot.key, slot.hold_mode),
            "citizen" if !slot.action_id.is_empty() => format!("sc:{}({})", slot.action_id, slot.hold_mode),
            _ => "none".to_string(),
        }
    }
}

#[async_trait]
impl Action for ScrollWheelAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.ScrollWheelDial";
    type Settings = ScrollWheelSettings;

    async fn dial_rotate(
        &self,
        i: &Instance,
        s: &Self::Settings,
        delta: i16,
        _pressed: bool,
    ) -> OpenActionResult<()> {
        if delta == 0 || !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }

        // Mode 3: Page Dial Control — twist to scrub virtual pages or categories live in <2ms!
        // FOR HUMANS: Supports configurable sensitivity (1–6 physical dial clicks per page flip)
        // so you can either flip instantly on every notch or require deliberate multi-click turns
        // to avoid accidental page bumps during combat.
        if s.dial_mode == "page_dial" {
            let (device_id, _) = parse_device_and_slot(&i.instance_id);
            let clicks_per_page = s.page_dial_sensitivity.clamp(1, 6);
            let signed_delta = if s.page_reverse_dir {
                -(delta as i32)
            } else {
                delta as i32
            };

            let (forward, steps) = if clicks_per_page <= 1 {
                self.engine.page_dial_accum.remove(&i.instance_id);
                (signed_delta > 0, signed_delta.unsigned_abs().clamp(1, 6) as usize)
            } else {
                let now = SystemTime::now();
                let mut acc = self
                    .engine
                    .page_dial_accum
                    .get(&i.instance_id)
                    .map(|r| {
                        let (prev_acc, prev_time) = *r.value();
                        let expired = now
                            .duration_since(prev_time)
                            .map(|d| d.as_millis() > 1500)
                            .unwrap_or(true);
                        let reversed = (prev_acc > 0 && signed_delta < 0)
                            || (prev_acc < 0 && signed_delta > 0);
                        if expired || reversed { 0 } else { prev_acc }
                    })
                    .unwrap_or(0);

                acc += signed_delta;
                if acc.abs() < clicks_per_page {
                    self.engine.page_dial_accum.insert(i.instance_id.clone(), (acc, now));
                    log_event(
                        "BACKEND",
                        "DIAL",
                        "INFO",
                        &format!(
                            "{} dial_rotate [page_dial] detent {}/{} (holding for sensitivity threshold)",
                            s.identifier,
                            acc.abs(),
                            clicks_per_page
                        ),
                    );
                    return Ok(());
                }

                let fwd = acc > 0;
                let page_steps = ((acc.abs() / clicks_per_page) as usize).clamp(1, 6);
                let rem = acc % clicks_per_page;
                if rem == 0 {
                    self.engine.page_dial_accum.remove(&i.instance_id);
                } else {
                    self.engine.page_dial_accum.insert(i.instance_id.clone(), (rem, now));
                }
                (fwd, page_steps)
            };

            let cur_page = get_active_page(&device_id);
            let target_page = step_page_dial(
                &device_id,
                &s.page_turn_mode,
                forward,
                s.page_wrap_around,
                steps,
            );
            log_event(
                "BACKEND",
                "DIAL",
                "INFO",
                &format!(
                    "{} dial_rotate [page_dial:{}, wrap={}, sens={}clk] (delta={:+}) -> '{}' -> '{}'",
                    s.identifier, s.page_turn_mode, s.page_wrap_around, clicks_per_page, delta, cur_page, target_page
                ),
            );
            if target_page != cur_page {
                self.engine.broadcast_virtual_page_change(&device_id, &target_page).await;
            } else {
                self.engine.apply_custom_dial_icon(i, &device_id, s, false).await;
            }
            return Ok(());
        }

        // Mode 1 (Default): Classic Mouse Scroll Wheel with configurable 1x–10x sensitivity
        if s.dial_mode != "custom" {
            let sens = if s.sensitivity <= 0 { 1 } else { s.sensitivity };
            let amount = delta as i32 * 120 * sens;
            log_event(
                "BACKEND",
                "DIAL",
                "INFO",
                &format!("{} dial_rotate [scroll] (delta={:+}, sens={}x -> scroll_y={})", s.identifier, delta, sens, amount),
            );
            let _ = self.engine.worker.tx.send(WorkJob::RawAction(InputAction::Scroll(amount)));
            return Ok(());
        }

        // Mode 2: Custom Left / Right Turn Keybinds (Citizen or Custom, Tap / Hold / Timed Hold)
        let (dir_label, opp_dir, slot) = if delta < 0 {
            ("left", "right", &s.left_bind)
        } else {
            ("right", "left", &s.right_bind)
        };

        let Some(seq) = self.resolve_slot(slot) else {
            log_event(
                "BACKEND",
                "DIAL",
                "WARN",
                &format!("{} dial_rotate {} skipped: no keybind assigned (or UNBOUND).", s.identifier, dir_label),
            );
            return Ok(());
        };

        // If reversing direction mid-spin, immediately release any continuous hold in the opposite direction
        self.engine.release_named_hold(&format!("rot:{}:{}", i.instance_id, opp_dir));

        match slot.hold_mode.as_str() {
            "hold" => {
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!("{} dial_rotate {} [continuous hold] -> seq='{}'", s.identifier, dir_label, seq),
                );
                self.engine.dispatch_continuous_hold(
                    &format!("rot:{}:{}", i.instance_id, dir_label),
                    &s.identifier,
                    &seq,
                    280,
                );
            }
            "timed" => {
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!(
                        "{} dial_rotate {} [timed {}ms] -> seq='{}'",
                        s.identifier, dir_label, slot.hold_duration_ms, seq
                    ),
                );
                self.engine.dispatch_key_press(
                    &format!("{}:{}", i.instance_id, dir_label),
                    &s.identifier,
                    &seq,
                    "timed",
                    slot.hold_duration_ms,
                );
            }
            _ => {
                let repeats = delta.unsigned_abs().clamp(1, 8);
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!("{} dial_rotate {} [tap x{}] -> seq='{}'", s.identifier, dir_label, repeats, seq),
                );
                for _ in 0..repeats {
                    let _ = self.engine.worker.tx.send(WorkJob::Single(seq.clone()));
                }
            }
        }
        Ok(())
    }

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "CDC", &self.engine.swd_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            Some((&mut cur.auto_default_icon, &mut cur.auto_pressed_icon)),
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            let (device_id, _) = parse_device_and_slot(&i.instance_id);
            self.engine.apply_custom_dial_icon(i, &device_id, &cur, false).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            self.engine.page_dial_accum.remove(&i.instance_id);
            let detail = if s.dial_mode == "page_dial" {
                format!(
                    "page_turn='{}' page_press='{}' sens={}clk wrap={} rev={}",
                    s.page_turn_mode,
                    s.page_press_mode,
                    s.page_dial_sensitivity.clamp(1, 6),
                    s.page_wrap_around,
                    s.page_reverse_dir
                )
            } else {
                format!(
                    "sens={}x left={} right={} press={} toggle={}",
                    if s.sensitivity <= 0 { 1 } else { s.sensitivity },
                    Self::slot_summary(&s.left_bind),
                    Self::slot_summary(&s.right_bind),
                    Self::slot_summary(&s.press_bind),
                    Self::slot_summary(&s.toggle_bind)
                )
            };
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> mode='{}' {} {}",
                    s.identifier,
                    s.dial_mode,
                    detail,
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        if visible {
            let (device_id, _) = parse_device_and_slot(&i.instance_id);
            self.engine.apply_custom_dial_icon(i, &device_id, s, false).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        // Safety cleanup: never leave any Live Hold, Latch Hold, or Continuous Rotation key stuck down!
        self.engine.release_live_hold(&i.instance_id);
        self.engine.release_named_hold(&format!("latch:{}", i.instance_id));
        self.engine.release_named_hold(&format!("rot:{}:left", i.instance_id));
        self.engine.release_named_hold(&format!("rot:{}:right", i.instance_id));
        self.engine.dial_toggle_states.remove(&i.instance_id);
        self.engine.page_dial_accum.remove(&i.instance_id);
        self.engine.swd_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }
        if s.dial_mode == "page_dial" {
            self.engine.page_dial_accum.remove(&i.instance_id);
            let (device_id, _) = parse_device_and_slot(&i.instance_id);
            self.engine.apply_custom_dial_icon(i, &device_id, s, true).await;
            if let Some(target_page) = press_page_dial(&device_id, &s.page_press_mode) {
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!(
                        "{} dial_down [page_dial press='{}'] -> '{}'",
                        s.identifier, s.page_press_mode, target_page
                    ),
                );
                self.engine.broadcast_virtual_page_change(&device_id, &target_page).await;
                // Only re-flash pressed state if this dial is pinned or still active as page_dial
                // on the destination page (never overwrite a different unpinned dial!).
                if s.pinned_to_slot {
                    self.engine.apply_custom_dial_icon(i, &device_id, s, true).await;
                }
            } else {
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!(
                        "{} dial_down [page_dial press='{}'] -> no-op (disabled or already at target)",
                        s.identifier, s.page_press_mode
                    ),
                );
            }
            return Ok(());
        }
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }

        let press_seq = self.resolve_slot(&s.press_bind);
        let toggle_seq = self.resolve_slot(&s.toggle_bind);

        match (press_seq, toggle_seq) {
            // Case A: Both Press & Toggle set -> alternate cleanly (State A = press_bind, State B = toggle_bind)
            (Some(p_seq), Some(t_seq)) => {
                let mut state = self.engine.dial_toggle_states.entry(i.instance_id.clone()).or_insert(false);
                let is_second_state = *state;
                *state = !*state;
                drop(state);

                let (label, slot, seq) = if !is_second_state {
                    ("PRESS (State A)", &s.press_bind, p_seq)
                } else {
                    ("TOGGLE (State B)", &s.toggle_bind, t_seq)
                };
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!("{} dial_down {} -> seq='{}' mode='{}'", s.identifier, label, seq, slot.hold_mode),
                );
                self.engine.dispatch_key_press(
                    &i.instance_id,
                    &s.identifier,
                    &seq,
                    &slot.hold_mode,
                    slot.hold_duration_ms,
                );
            }
            // Case B: Only Press set -> fire press_bind on every dial press
            (Some(p_seq), None) => {
                log_event(
                    "BACKEND",
                    "DIAL",
                    "INFO",
                    &format!("{} dial_down PRESS -> seq='{}' mode='{}'", s.identifier, p_seq, s.press_bind.hold_mode),
                );
                self.engine.dispatch_key_press(
                    &i.instance_id,
                    &s.identifier,
                    &p_seq,
                    &s.press_bind.hold_mode,
                    s.press_bind.hold_duration_ms,
                );
            }
            // Case C: Only Toggle set -> in Hold mode latches DOWN/UP hands-free; in Tap/Timed fires on toggle!
            (None, Some(t_seq)) => {
                let mut state = self.engine.dial_toggle_states.entry(i.instance_id.clone()).or_insert(false);
                *state = !*state;
                let now_on = *state;
                drop(state);

                if s.toggle_bind.hold_mode == "hold" {
                    let latch_key = format!("latch:{}", i.instance_id);
                    if now_on {
                        let tok = self.engine.hold_token_counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        log_event(
                            "BACKEND",
                            "DIAL",
                            "INFO",
                            &format!("{} dial_down TOGGLE LATCH ON -> holding seq='{}'", s.identifier, t_seq),
                        );
                        let _ = self.engine.worker.tx.send(WorkJob::PressDown {
                            hold_key: latch_key,
                            token: tok,
                            sequence: t_seq,
                        });
                    } else {
                        log_event(
                            "BACKEND",
                            "DIAL",
                            "INFO",
                            &format!("{} dial_down TOGGLE LATCH OFF -> releasing seq='{}'", s.identifier, t_seq),
                        );
                        self.engine.release_named_hold(&latch_key);
                    }
                } else {
                    log_event(
                        "BACKEND",
                        "DIAL",
                        "INFO",
                        &format!(
                            "{} dial_down TOGGLE ({}) -> seq='{}' mode='{}'",
                            s.identifier,
                            if now_on { "ON" } else { "OFF" },
                            t_seq,
                            s.toggle_bind.hold_mode
                        ),
                    );
                    self.engine.dispatch_key_press(
                        &i.instance_id,
                        &s.identifier,
                        &t_seq,
                        &s.toggle_bind.hold_mode,
                        s.toggle_bind.hold_duration_ms,
                    );
                }
            }
            (None, None) => {
                log_event("BACKEND", "DIAL", "INFO", &format!("{} dial_down (no Press/Toggle key assigned)", s.identifier));
            }
        }
        Ok(())
    }

    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        self.engine.release_live_hold(&i.instance_id);
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }
        if s.dial_mode == "page_dial" {
            let (device_id, _) = parse_device_and_slot(&i.instance_id);
            self.engine.apply_custom_dial_icon(i, &device_id, s, false).await;
            return Ok(());
        }
        log_event("BACKEND", "DIAL", "INFO", &format!("{} dial_up", s.identifier));
        handle_toggle_release(&self.engine, i, Self::UUID, &s.identifier, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        s: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(ev) = p.get("event").and_then(|v| v.as_str()) {
            if ev == "pageDialTestStep" {
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let action = p
                    .get("payload")
                    .and_then(|v| v.get("action"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("next");
                let target = match action {
                    "home" => Some("home".to_string()),
                    "prev" => Some(step_page_dial(&device_id, &s.page_turn_mode, false, s.page_wrap_around, 1)),
                    _ => Some(step_page_dial(&device_id, &s.page_turn_mode, true, s.page_wrap_around, 1)),
                };
                if let Some(tp) = target {
                    log_event(
                        "BACKEND",
                        "DIAL",
                        "INFO",
                        &format!("{} PI test step '{}' -> '{}'", s.identifier, action, tp),
                    );
                    self.engine.broadcast_virtual_page_change(&device_id, &tp).await;
                }
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await
    }
}

// --- 8. Start Star Citizen (Wine / RSI Launcher starter) ---

/// Press a deck key -> launches `RSI Launcher.exe` using the configured SC Install Root and Wine runner,
/// and (when `auto_end_when_running` is ON) automatically morphs into **End Star Citizen** while
/// `StarCitizen.exe` is running!
pub struct StartGameAction {
    pub engine: Arc<PluginEngine>,
}

impl StartGameAction {
    /// Lightweight 2.5-second background monitor called from `src/main.rs`:
    /// Keeps every visible standalone AND Page-Navigator-hosted `Start Star Citizen` key synced
    /// live with `StarCitizen.exe` — flipping seamlessly between Start & End Penguin icons!
    pub async fn refresh_start_game_keys(engine: &PluginEngine) {
        let mut targets: Vec<(String, StartGameSettings)> = Vec::new();
        let keypad_maps = [
            (&engine.start_game_ids, "start"),
            (&engine.page_nav_ids, "pgn"),
            (&engine.citizen_ids, "other"),
            (&engine.custom_ids, "other"),
            (&engine.group_ids, "other"),
            (&engine.task_kill_ids, "other"),
            (&engine.stats_ids, "other"),
        ];

        for (map, kind) in keypad_maps {
            for r in map.iter() {
                if r.key().starts_with("hosted:") {
                    continue;
                }
                let inst_id = r.key().clone();
                let ident = r.value().clone();
                let (device_id, _) = parse_device_and_slot(&inst_id);
                let active_page = get_active_page(&device_id);
                let (pinned, visible, saved_opt) =
                    resolve_universal_slot_for_page(&device_id, &inst_id, &active_page);
                if !(pinned || visible) {
                    continue;
                }
                if let Some(saved_val) = saved_opt {
                    if kind == "start" && PluginEngine::extract_virtual_nav_override(&saved_val).is_none() {
                        let mut sg: StartGameSettings =
                            serde_json::from_value(saved_val).unwrap_or_default();
                        if sg.identifier.is_empty() {
                            sg.identifier = ident;
                        }
                        sg.instance_id = inst_id.clone();
                        targets.push((inst_id, sg));
                        continue;
                    }
                    let pgn_opt = if kind == "pgn" {
                        serde_json::from_value::<PageNavSettings>(saved_val).ok()
                    } else {
                        PluginEngine::extract_virtual_nav_override(&saved_val)
                    };
                    if let Some(mut pgn) = pgn_opt {
                        if pgn.nav_mode == "hosted" && pgn.hosted_action == "start_game" {
                            engine.normalize_page_nav_identifier(&inst_id, &active_page, &mut pgn);
                            let mut sg: StartGameSettings =
                                serde_json::from_value(pgn.hosted_settings).unwrap_or_default();
                            if sg.identifier.is_empty() {
                                sg.identifier = if pgn.identifier.is_empty() { ident } else { pgn.identifier };
                            }
                            sg.instance_id = inst_id.clone();
                            if sg.img_default.is_empty() {
                                sg.img_default = pgn.img_default;
                            }
                            targets.push((inst_id, sg));
                        }
                    }
                }
            }
        }

        if targets.is_empty() {
            return;
        }

        let sc_running = is_sc_game_running();
        for (inst_id, sg) in targets {
            let desired_end = sg.auto_end_when_running && sc_running;
            let already_same = engine
                .last_start_game_mode
                .get(&inst_id)
                .map(|r| *r.value() == desired_end)
                .unwrap_or(false);
            if already_same {
                continue;
            }
            engine.last_start_game_mode.insert(inst_id.clone(), desired_end);
            if let Some(inst) = openaction::get_instance(inst_id.clone()).await {
                if desired_end {
                    let end_ico = get_oled_icon_for_action(TaskKillAction::UUID, false);
                    if !end_ico.is_empty() {
                        let _ = inst.set_image(Some(end_ico), None).await;
                    }
                } else {
                    apply_action_icon(&inst, StartGameAction::UUID, &sg.img_default).await;
                }
                log_event(
                    "BACKEND",
                    "LAUNCH",
                    "INFO",
                    &format!(
                        "{} auto-switched -> {}",
                        sg.identifier,
                        if desired_end {
                            "End Star Citizen (StarCitizen.exe running)"
                        } else {
                            "Start Star Citizen (game stopped)"
                        }
                    ),
                );
            }
        }
    }
}

#[async_trait]
impl Action for StartGameAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.StartGame";
    type Settings = StartGameSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STR", &self.engine.start_game_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            None,
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            apply_start_game_icon(&self.engine, i, &cur, false).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if self.engine.get_active_virtual_override(&i.instance_id).is_some() {
            return Ok(());
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, s, s.pinned_to_slot);
        if !self.engine.is_in_page_swap(&i.instance_id) {
            let cmd_note = if s.custom_command.trim().is_empty() {
                "cmd=default".to_string()
            } else {
                format!("cmd=custom('{}')", s.custom_command.trim())
            };
            log_event(
                "BACKEND",
                "SETTINGS",
                "INFO",
                &format!(
                    "{} updated -> {} auto_end={} {}",
                    s.identifier,
                    cmd_note,
                    s.auto_end_when_running,
                    summarize_icons(&s.img_default, &s.img_pressed, &s.img_toggle)
                ),
            );
        }
        if visible {
            apply_start_game_icon(&self.engine, i, s, false).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.auto_end_pressed.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.start_game_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_up(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_start_game_key_up(&self.engine, i, s).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if let Some(pgn) = self.engine.get_active_virtual_override(&i.instance_id) {
            execute_page_nav_key_down(&self.engine, i, &pgn).await;
            return Ok(());
        }
        execute_start_game_key_down(&self.engine, i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        common_events(i, p, &self.engine).await
    }
}

// --- 9. Page Navigator (100% In-Plugin Virtual Pages & Live Pinning — Zero OpenDeck Restarts!) ---

/// Multi-page virtual deck slot managed completely inside Linux Citizen (`linux_citizen_pages.json`).
///
/// FOR HUMANS:
/// Stays on ONE single OpenDeck profile — your dials, Live Statistics, and Start/End SC buttons
/// stay locked automatically, while every Page Navigator key switches its icon & action in <2ms
/// as you move between Home, Flying (Page 1..N), On Foot, Emotes, Combat, Mining, or Custom pages!
// --- Shared Page Navigator & Virtual Override Execution Helpers ---
//
// FOR HUMANS:
// Runs both regular Page Navigator buttons AND click-and-dragged buttons that morphed into
// Page Navigator choices on another virtual page. When hosting a real action (`citizen`,
// `custom`, `group`, `stats`, `start_game`, `task_kill`), delegates straight to that action's
// real handler using its real action-set ID (`CZB-##`, `CKB-##`, `CGB-##`, `STA-##`, `STR-##`,
// `FKG-##`).

async fn execute_page_nav_key_up(engine: &PluginEngine, i: &Instance, live: &PageNavSettings) {
    // Always release any active live/macro holds on key_up so hosted holds can NEVER stick down!
    engine.release_live_hold(&i.instance_id);
    engine.release_named_hold(&format!("macro:{}", i.instance_id));
    let (device_id, _) = parse_device_and_slot(&i.instance_id);
    if live.nav_mode == "hosted" {
        match live.hosted_action.as_str() {
            "citizen" => {
                let mut hs: CitizenKeySettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_citizen_key_up(engine, i, &hs).await;
            }
            "custom" => {
                let mut hs: CustomKeySettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_custom_key_up(engine, i, &hs).await;
            }
            "group" => {
                let mut hs: GroupSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_group_key_up(engine, i, &hs).await;
            }
            "stats" => {
                let mut hs: StatisticsSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                if hs.display_stat.is_empty() {
                    hs.display_stat = "None".into();
                }
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                hs.img_default.clear();
                hs.img_pressed.clear();
                hs.img_toggle.clear();
                execute_statistics_key_up(engine, i, &hs).await;
            }
            "start_game" => {
                let mut hs: StartGameSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_start_game_key_up(engine, i, &hs).await;
            }
            "task_kill" => {
                let mut hs: TaskKillSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_task_kill_key_up(engine, i, &hs).await;
            }
            _ => {
                engine.apply_page_nav_icon(i, &device_id, live, false).await;
            }
        }
        return;
    }

    if live.nav_mode.is_empty() {
        let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        return;
    }

    if !live.img_toggle.is_empty() && live.nav_mode != "next" && live.nav_mode != "prev" {
        handle_toggle_release(
            engine,
            i,
            PageNavAction::UUID,
            &live.identifier,
            &live.img_default,
            &live.img_toggle,
        )
        .await;
    } else {
        engine.apply_page_nav_icon(i, &device_id, live, false).await;
    }
}

async fn execute_page_nav_key_down(engine: &PluginEngine, i: &Instance, live: &PageNavSettings) {
    let (device_id, _) = parse_device_and_slot(&i.instance_id);
    if live.nav_mode == "hosted" {
        match live.hosted_action.as_str() {
            "citizen" => {
                let mut hs: CitizenKeySettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_citizen_key_down(engine, i, &hs).await;
            }
            "custom" => {
                let mut hs: CustomKeySettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_custom_key_down(engine, i, &hs).await;
            }
            "group" => {
                let mut hs: GroupSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_group_key_down(engine, i, &hs).await;
            }
            "stats" => {
                let mut hs: StatisticsSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                if hs.display_stat.is_empty() {
                    hs.display_stat = "None".into();
                }
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                hs.img_default.clear();
                hs.img_pressed.clear();
                hs.img_toggle.clear();
                execute_statistics_key_down(engine, i, &hs).await;
            }
            "start_game" => {
                let mut hs: StartGameSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_start_game_key_down(engine, i, &hs).await;
            }
            "task_kill" => {
                let mut hs: TaskKillSettings =
                    serde_json::from_value(live.hosted_settings.clone()).unwrap_or_default();
                hs.identifier = live.identifier.clone();
                hs.instance_id = i.instance_id.clone();
                execute_task_kill_key_down(engine, i, &hs).await;
            }
            _ => {}
        }
        return;
    }

    if live.nav_mode.is_empty() {
        return;
    }

    if live.nav_mode == "next" || live.nav_mode == "prev" {
        engine.apply_page_nav_icon(i, &device_id, live, true).await;
    } else if !live.img_pressed.is_empty() {
        let _ = i.set_image(Some(live.img_pressed.clone()), Some(0)).await;
    }

    if engine.should_debounce(&i.instance_id) {
        log_event("BACKEND", "PAGE", "WARN", &format!("{} key_down ignored (60ms debounce)", live.identifier));
        return;
    }

    match live.nav_mode.as_str() {
        "home" => {
            log_event("BACKEND", "PAGE", "INFO", &format!("{} key_down -> Home ('home')", live.identifier));
            engine.page_flipped_on_down.insert(i.instance_id.clone(), SystemTime::now());
            engine.broadcast_virtual_page_change(&device_id, "home").await;
        }
        "category" => {
            let clean_sec = sanitize_section_name(&live.section_name);
            let desired_pages = live.page_count.clamp(1, 20);
            if get_section_page_count(&device_id, &clean_sec) != Some(desired_pages) {
                let _ = upsert_section(&device_id, &clean_sec, desired_pages);
            }
            if !live.icon_key.trim().is_empty() {
                set_section_icon(&device_id, &clean_sec, &live.icon_key);
            }
            let target = make_section_page_id(&clean_sec, 1);
            log_event(
                "BACKEND",
                "PAGE",
                "INFO",
                &format!(
                    "{} key_down -> Category '{}' (pages={}, target='{}')",
                    live.identifier, clean_sec, desired_pages, target
                ),
            );
            engine.page_flipped_on_down.insert(i.instance_id.clone(), SystemTime::now());
            engine.broadcast_virtual_page_change(&device_id, &target).await;
        }
        "next" | "prev" => {
            let forward = live.nav_mode == "next";
            let target = step_virtual_page(
                &device_id,
                forward,
                live.wrap_around,
                live.back_to_home_on_first,
                live.go_home_on_last,
            );
            let active_now = get_active_page(&device_id);
            if target != active_now {
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!(
                        "{} key_down -> {} page ('{}' -> '{}')",
                        live.identifier,
                        if forward { "Next" } else { "Prev" },
                        active_now,
                        target
                    ),
                );
                engine.page_flipped_on_down.insert(i.instance_id.clone(), SystemTime::now());
                engine.broadcast_virtual_page_change(&device_id, &target).await;
            } else {
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!(
                        "{} key_down -> {} page boundary reached on '{}' (wrap_around={})",
                        live.identifier,
                        if forward { "Next" } else { "Prev" },
                        active_now,
                        live.wrap_around
                    ),
                );
            }
        }
        _ => {}
    }
}

pub struct PageNavAction {
    pub engine: Arc<PluginEngine>,
}

impl PageNavAction {
    /// Background telemetry refresh called every 2.5s from `src/main.rs`:
    /// Keeps any active hosted Live Statistics slot inside `Page Navigator` updating live
    /// on hardware even when OpenDeck's Property Inspector is closed!
    pub async fn refresh_hosted_stats_keys(engine: &PluginEngine) {
        let mut targets: Vec<(String, StatisticsSettings)> = Vec::new();
        let keypad_maps = [
            (&engine.page_nav_ids, true),
            (&engine.citizen_ids, false),
            (&engine.custom_ids, false),
            (&engine.group_ids, false),
            (&engine.task_kill_ids, false),
            (&engine.start_game_ids, false),
            (&engine.stats_ids, false),
        ];
        for (map, is_pgn) in keypad_maps {
            for r in map.iter() {
                if r.key().starts_with("hosted:") {
                    continue;
                }
                let inst_id = r.key().clone();
                let ident = r.value().clone();
                let (device_id, _) = parse_device_and_slot(&inst_id);
                let active_page = get_active_page(&device_id);
                let (pinned, visible, saved_opt) =
                    resolve_universal_slot_for_page(&device_id, &inst_id, &active_page);
                if !(pinned || visible) {
                    continue;
                }
                if let Some(saved_val) = saved_opt {
                    let pgn_opt = if is_pgn {
                        serde_json::from_value::<PageNavSettings>(saved_val).ok()
                    } else {
                        PluginEngine::extract_virtual_nav_override(&saved_val)
                    };
                    if let Some(mut pgn) = pgn_opt {
                        if pgn.nav_mode == "hosted" && pgn.hosted_action == "stats" {
                            engine.normalize_page_nav_identifier(&inst_id, &active_page, &mut pgn);
                            let mut st: StatisticsSettings =
                                serde_json::from_value(pgn.hosted_settings).unwrap_or_default();
                            if st.display_stat.is_empty() {
                                st.display_stat = "None".into();
                            }
                            st.identifier = if pgn.identifier.is_empty() { ident } else { pgn.identifier };
                            st.instance_id = inst_id.clone();
                            st.img_default.clear();
                            st.img_pressed.clear();
                            st.img_toggle.clear();
                            targets.push((inst_id, st));
                        }
                    }
                }
            }
        }
        if targets.is_empty() {
            return;
        }
        let stats = engine.get_live_stats_cached(false).await;
        for (inst_id, st) in targets {
            if let Some(inst) = openaction::get_instance(inst_id).await {
                let _ = update_stat_button_ui(engine, &inst, &st, &stats).await;
            }
        }
    }

    /// Initializes the real hosted action's Style 5 OLED Penguin Default & Pressed icons the
    /// first time a user plugs Citizen/Custom/Group/Start/End SC into a virtual page slot.
    pub fn ensure_hosted_oled_icons(s: &mut PageNavSettings) -> bool {
        if s.nav_mode != "hosted" {
            return false;
        }
        if s.hosted_action == "stats" {
            if let Some(obj) = s.hosted_settings.as_object_mut() {
                let mut changed = false;
                for k in ["img_default", "img_pressed", "img_toggle"] {
                    if obj.get(k).and_then(|v| v.as_str()).map(|v| !v.is_empty()).unwrap_or(false) {
                        obj.insert(k.into(), serde_json::Value::String(String::new()));
                        changed = true;
                    }
                }
                if obj.get("display_stat").and_then(|v| v.as_str()).unwrap_or("").is_empty() {
                    obj.insert("display_stat".into(), serde_json::Value::String("None".into()));
                    changed = true;
                }
                if !obj.get("default_icons_initialized").and_then(|v| v.as_bool()).unwrap_or(false) {
                    obj.insert("default_icons_initialized".into(), serde_json::Value::Bool(true));
                    changed = true;
                }
                return changed;
            }
            return false;
        }

        let hosted_uuid = PluginEngine::hosted_action_uuid(&s.hosted_action);
        if hosted_uuid == Self::UUID {
            return false;
        }
        if !s.hosted_settings.is_object() {
            s.hosted_settings = serde_json::json!({});
        }
        let Some(obj) = s.hosted_settings.as_object_mut() else {
            return false;
        };
        let mut init_flag = obj
            .get("default_icons_initialized")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut img_def = obj
            .get("img_default")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut img_prs = obj
            .get("img_pressed")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let img_tog = obj
            .get("img_toggle")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut auto_def = obj
            .get("auto_default_icon")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut auto_prs = obj
            .get("auto_pressed_icon")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let use_auto = s.hosted_action == "citizen";
        let changed = maybe_init_oled_icons(
            hosted_uuid,
            &s.identifier,
            &mut init_flag,
            &mut img_def,
            &mut img_prs,
            &img_tog,
            if use_auto { Some((&mut auto_def, &mut auto_prs)) } else { None },
        );
        if changed {
            obj.insert("default_icons_initialized".into(), serde_json::Value::Bool(init_flag));
            obj.insert("img_default".into(), serde_json::Value::String(img_def.clone()));
            obj.insert("img_pressed".into(), serde_json::Value::String(img_prs.clone()));
            if use_auto {
                obj.insert("auto_default_icon".into(), serde_json::Value::Bool(auto_def));
                obj.insert("auto_pressed_icon".into(), serde_json::Value::Bool(auto_prs));
            }
            s.img_default = img_def;
            s.img_pressed = img_prs;
            s.img_toggle = img_tog;
        }
        changed
    }
}

#[async_trait]
impl Action for PageNavAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.PageNav";
    type Settings = PageNavSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "PGN", &self.engine.page_nav_ids);
        let mut cur = s.clone();
        let mut dirty = false;
        if cur.instance_id != i.instance_id {
            cur.instance_id = i.instance_id.clone();
            dirty = true;
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            dirty = true;
        }
        if maybe_init_oled_icons(
            Self::UUID,
            &cur.identifier,
            &mut cur.default_icons_initialized,
            &mut cur.img_default,
            &mut cur.img_pressed,
            &cur.img_toggle,
            Some((&mut cur.auto_default_icon, &mut cur.auto_pressed_icon)),
        ) {
            dirty = true;
        }
        let is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized;
        let ident = cur.identifier.clone();
        let pin = cur.pinned_to_slot;
        let (device_id, _) = parse_device_and_slot(&i.instance_id);
        if cur.nav_mode == "category" && !cur.section_name.trim().is_empty() {
            if let Some(real_cnt) = get_section_page_count(&device_id, &cur.section_name) {
                if cur.page_count != real_cnt {
                    cur.page_count = real_cnt;
                    dirty = true;
                }
            }
        }
        if sync_slot_on_appear(&self.engine, i, Self::UUID, &ident, &mut cur, pin, dirty, is_brand_new).await {
            self.engine.apply_page_nav_icon(i, &device_id, &cur, false).await;
        }
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let is_swap = self.engine.is_in_page_swap(&i.instance_id);
        let mut cur = s.clone();
        let (device_id, _) = parse_device_and_slot(&i.instance_id);
        let active_page = get_active_page(&device_id);
        let mut hosted_inited = false;
        if !is_swap {
            if cur.nav_mode == "hosted" {
                hosted_inited |= Self::ensure_hosted_oled_icons(&mut cur);
                if cur.hosted_action == "stats" {
                    self.engine.last_stat_renders.remove(&i.instance_id);
                }
            }
            // Always assign a real action-set ID (`CZB-##`, `CKB-##`, `CGB-##`, `STA-##`,
            // `STR-##`, `FKG-##`) when hosting a real action, and restore `PGN-##` for nav modes!
            hosted_inited |= self.engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut cur);
        }
        let visible = persist_if_user_edit(&self.engine, i, Self::UUID, &cur, cur.pinned_to_slot);
        if !is_swap {
            if hosted_inited {
                self.engine.page_swap_guard.insert(i.instance_id.clone(), SystemTime::now());
                let _ = i.set_settings(&cur).await;
                let _ = i.send_to_property_inspector(&cur).await;
            }
            if cur.nav_mode == "hosted" {
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!(
                        "{} updated -> hosted_action='{}' {}",
                        cur.identifier,
                        cur.hosted_action,
                        summarize_icons(&cur.img_default, &cur.img_pressed, &cur.img_toggle)
                    ),
                );
            } else {
                log_event(
                    "BACKEND",
                    "PAGE",
                    "INFO",
                    &format!(
                        "{} updated -> mode='{}' section='{}' pages={} {}",
                        cur.identifier,
                        if cur.nav_mode.is_empty() { "blank" } else { &cur.nav_mode },
                        cur.section_name,
                        cur.page_count,
                        summarize_icons(&cur.img_default, &cur.img_pressed, &cur.img_toggle)
                    ),
                );
            }
            if cur.nav_mode == "category" {
                // Keep `deck.sections` & `deck.section_icons` synchronized right away even when
                // the user leaves the name blank (defaults to "Custom") and adjusts the Pages stepper!
                let clean_sec = sanitize_section_name(&cur.section_name);
                let desired = cur.page_count.clamp(1, 20);
                let existing_cnt = get_section_page_count(&device_id, &clean_sec);
                if existing_cnt != Some(desired) && (existing_cnt.is_some() || desired > 1) {
                    let _ = upsert_section(&device_id, &clean_sec, desired);
                }
                if !cur.icon_key.trim().is_empty() {
                    set_section_icon(&device_id, &clean_sec, &cur.icon_key);
                }
                let active_now = get_active_page(&device_id);
                let in_edited_sec = crate::pages::parse_section_page_id(&active_now)
                    .map(|(s, _)| s.eq_ignore_ascii_case(&clean_sec))
                    .unwrap_or(false);
                if in_edited_sec {
                    self.engine.broadcast_virtual_page_change(&device_id, &active_now).await;
                } else {
                    self.engine.refresh_page_step_icons(&device_id).await;
                    self.engine.broadcast_active_page_state_to_pis(&device_id).await;
                }
            } else {
                let page_payload = self.engine.build_active_page_payload(&i.instance_id);
                let _ = i.send_to_property_inspector(&page_payload).await;
            }
        }
        if visible {
            self.engine.apply_page_nav_icon(i, &device_id, &cur, false).await;
        } else {
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
        }
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.release_live_hold(&i.instance_id);
        self.engine.release_named_hold(&format!("macro:{}", i.instance_id));
        self.engine.last_stat_renders.remove(&i.instance_id);
        self.engine.last_start_game_mode.remove(&i.instance_id);
        self.engine.auto_end_pressed.remove(&i.instance_id);
        self.engine.page_flipped_on_down.remove(&i.instance_id);
        self.engine.page_nav_ids.remove(&i.instance_id);
        self.engine.note_slot_disappeared(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if consume_recent_page_flip(&self.engine, &i.instance_id) {
            return Ok(());
        }
        let (device_id, _) = parse_device_and_slot(&i.instance_id);
        let active_page = get_active_page(&device_id);
        let (pinned, visible, saved_opt) =
            resolve_universal_slot_for_page(&device_id, &i.instance_id, &active_page);

        if !(pinned || visible) {
            self.engine.release_live_hold(&i.instance_id);
            self.engine.release_named_hold(&format!("macro:{}", i.instance_id));
            let _ = i.set_image(Some(render_empty_virtual_slot_svg()), Some(0)).await;
            return Ok(());
        }

        let mut live: PageNavSettings = saved_opt
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_else(|| s.clone());
        self.engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut live);
        execute_page_nav_key_up(&self.engine, i, &live).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !is_slot_active_now(&i.instance_id) {
            return Ok(());
        }

        let (device_id, _) = parse_device_and_slot(&i.instance_id);
        let active_page = get_active_page(&device_id);
        let (_, _, saved_opt) =
            resolve_universal_slot_for_page(&device_id, &i.instance_id, &active_page);
        let mut live: PageNavSettings = saved_opt
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_else(|| s.clone());
        self.engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut live);
        execute_page_nav_key_down(&self.engine, i, &live).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        s: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestLiveStats" {
                let stats = self.engine.get_live_stats_cached(false).await;
                let (device_id, _) = parse_device_and_slot(&i.instance_id);
                let active_page = get_active_page(&device_id);
                let (pinned, visible, saved_opt) =
                    resolve_universal_slot_for_page(&device_id, &i.instance_id, &active_page);
                if pinned || visible {
                    let mut live: PageNavSettings = saved_opt
                        .and_then(|v| serde_json::from_value(v).ok())
                        .unwrap_or_else(|| s.clone());
                    self.engine.normalize_page_nav_identifier(&i.instance_id, &active_page, &mut live);
                    if live.nav_mode == "hosted" && live.hosted_action == "stats" {
                        let mut st: StatisticsSettings =
                            serde_json::from_value(live.hosted_settings).unwrap_or_default();
                        if st.display_stat.is_empty() { st.display_stat = "None".into(); }
                        st.identifier = if live.identifier.is_empty() { s.identifier.clone() } else { live.identifier };
                        st.instance_id = i.instance_id.clone();
                        st.img_default.clear();
                        st.img_pressed.clear();
                        st.img_toggle.clear();
                        let _ = update_stat_button_ui(&self.engine, i, &st, &stats).await;
                    }
                }
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateLiveStats",
                        "payload": stats
                    }))
                    .await;
                return Ok(());
            }
        }
        common_events(i, p, &self.engine).await
    }
}

// --- Global Event Handler (Settings -> Global Tab Sync) ---

/// Receives plugin-wide Global Settings updates from OpenDeck, smart-discovers `drive_c` and
/// `actionmaps.xml`, caches them to disk, and wakes the background watcher if the poll rate changed.
pub struct GlobalHandler {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl GlobalEventHandler for GlobalHandler {
    async fn did_receive_global_settings(
        &self,
        ev: DidReceiveGlobalSettingsEvent,
    ) -> OpenActionResult<()> {
        if let Ok(gs) = serde_json::from_value::<GlobalSettings>(ev.payload.settings) {
            let mut root_changed = false;
            if !gs.sc_root.is_empty() {
                let mut final_root = gs.sc_root.clone();
                if let Some(true_root) = find_true_root(&gs.sc_root) {
                    final_root = true_root;
                }

                let current_root =
                    self.engine.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                if final_root != current_root {
                    root_changed = true;
                    self.engine.add_activity("CONFIG", &format!("SC Root set to: {}", final_root));
                    self.engine.sc_root.insert("root".into(), final_root.clone());
                    save_root_to_cache(&final_root);

                    // Auto-derive actionmaps.xml for the active channel (falling back to LIVE if needed)
                    let active_ch = if !gs.sc_channel.trim().is_empty() {
                        gs.sc_channel.trim().to_string()
                    } else {
                        self.engine.get_active_channel()
                    };
                    let derived = build_channel_actionmaps_path(&final_root, &active_ch);
                    if std::path::Path::new(&derived).exists() {
                        self.engine.add_activity("SCAN", &format!("Auto-detected XML in root ({}): {}", active_ch, derived));
                        self.engine.actionmaps_path.insert("path".into(), derived.clone());
                        save_path_to_cache(&derived);
                        self.engine.actionmaps_mtime.clear();
                        self.engine.cached_nickname.clear();
                        self.engine.reload_binds(false);
                    }
                }
            }

            let mut channel_switched = false;
            if !gs.sc_channel.trim().is_empty() {
                let requested_ch = gs.sc_channel.trim();
                let current_ch = self.engine.get_active_channel();
                if requested_ch != current_ch && !root_changed {
                    self.engine.switch_channel(requested_ch);
                    channel_switched = true;
                } else if requested_ch != current_ch {
                    self.engine.sc_channel.insert("channel".into(), requested_ch.to_string());
                    save_channel_to_cache(requested_ch);
                }
            }

            if !gs.actionmaps_path.is_empty() && !channel_switched {
                let current_path = self
                    .engine
                    .actionmaps_path
                    .get("path")
                    .map(|r| r.value().clone())
                    .unwrap_or_default();
                let active_ch = self.engine.get_active_channel();
                let stale_channel_mismatch = !gs.sc_channel.trim().is_empty()
                    && infer_channel_from_path(&gs.actionmaps_path)
                        .map(|inf| !inf.eq_ignore_ascii_case(&active_ch))
                        .unwrap_or(false);
                if gs.actionmaps_path != current_path && !stale_channel_mismatch {
                    self.engine.add_activity("FILE", &format!("Path manually set to: {}", gs.actionmaps_path));
                    self.engine.actionmaps_path.insert("path".into(), gs.actionmaps_path.clone());
                    save_path_to_cache(&gs.actionmaps_path);
                    if let Some(inferred) = infer_channel_from_path(&gs.actionmaps_path) {
                        self.engine.sc_channel.insert("channel".into(), inferred.clone());
                        save_channel_to_cache(&inferred);
                    }
                    self.engine.actionmaps_mtime.clear();
                    self.engine.cached_nickname.clear();
                    self.engine.reload_binds(false);
                }
            }
        }
        Ok(())
    }
}
