//! =========================================================================================
//! src/actions.rs — THE 8 STREAM DECK BUTTONS & DIALS + GLOBAL SETTINGS HANDLER
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This file defines what actually happens when you drag a button/dial onto OpenDeck, change
//! its settings, press it, release it, or twist a knob:
//!   1. `CitizenKeyAction`  (`CZB-##`) — Presses whatever key Star Citizen currently binds to an action.
//!   2. `CustomKeyAction`   (`CKB-##`) — Presses any custom key combo you built on the virtual keyboard.
//!   3. `GroupAction`       (`CGB-##`) — Runs a multi-step macro with custom delays between steps.
//!   4. `TaskKillAction`    (`FKG-##`) — Emergency `pkill -9 StarCitizen.exe` when the game freezes.
//!   5. `StatisticsAction`  (`STA-##`) — Shows live CPU/RAM/Temp/Ping/IO telemetry right on the button.
//!   6. `AppVolumeAction`   (`AVC-##`) — Dial to adjust & mute any Linux app's volume (Discord, SC, etc.).
//!   7. `ScrollWheelAction` (`SWD-##`) — Dial that acts like a physical mouse scroll wheel.
//!   8. `StartGameAction`   (`STR-##`) — Launches RSI Launcher via your configured Wine prefix & runner.
//!   + `GlobalHandler`                 — Saves your Star Citizen folder, XML path, & sync timer globally.
//!
//! FOR FUTURE AIs:
//! - Every keypad/dial action with custom icons delegates icon restoration to `apply_action_icon()`
//!   and `handle_toggle_release()` in `engine.rs` so icon behavior stays consistent everywhere.
//! - Every action's `send_to_plugin()` MUST call `common_events(i, p, &self.engine).await` so
//!   the shared gear Settings overlay (Logs, Permissions, Dependencies, Key Map, Global) works.
//! - Each action type has its own ID map (`citizen_ids`, `custom_ids`, `start_game_ids`, etc.)
//!   so deleting a button recycles the lowest free slot number cleanly.

use crate::audio_control::{list_playing_applications, set_app_volume, toggle_app_mute};
use crate::engine::{apply_action_icon, common_events, handle_toggle_release, PluginEngine};
use crate::models::*;
use crate::paths::{
    detect_linux_distro, find_true_root, log_to_file, resolve_wine_command, save_path_to_cache,
    save_root_to_cache,
};
use crate::stats::update_stat_button_ui;
use async_trait::async_trait;
use base64::{engine::general_purpose, Engine as _};
use openaction::global_events::{DidReceiveGlobalSettingsEvent, GlobalEventHandler};
use openaction::{Action, ActionUuid, Instance, OpenActionResult};
use std::sync::atomic::Ordering;
use std::sync::Arc;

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
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.citizen_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        if self.engine.should_debounce(&i.instance_id) {
            return Ok(());
        }
        if let Some(seq) = self.engine.resolved_binds.get(&s.action_id) {
            let _ = self.engine.worker.tx.send(WorkJob::Single(seq.value().clone()));
        }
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
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.custom_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        if self.engine.should_debounce(&i.instance_id) {
            return Ok(());
        }
        let _ = self.engine.worker.tx.send(WorkJob::Single(s.key.clone()));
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
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.group_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        if self.engine.should_debounce(&i.instance_id) {
            return Ok(());
        }
        let _ = self.engine.worker.tx.send(WorkJob::Sequence(s.entries.clone()));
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
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.task_kill_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        if self.engine.should_debounce(&i.instance_id) {
            return Ok(());
        }
        let _ = std::process::Command::new("pkill").arg("-9").arg("StarCitizen.exe").spawn();
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestGameStatus" {
                let running = std::process::Command::new("pgrep")
                    .arg("-x")
                    .arg("StarCitizen.exe")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                let os = detect_linux_distro();
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateGameStatus",
                        "payload": { "running": running }
                    }))
                    .await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateSystemOS",
                        "payload": { "os": os }
                    }))
                    .await;
                return Ok(());
            }
        }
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
        cur.instance_id = i.instance_id.clone();
        if cur.display_stat.is_empty() {
            cur.display_stat = "None".into();
        }
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, &cur, &stats).await;
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.stats_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        let stats = self.engine.get_live_stats();
        let _ = update_stat_button_ui(i, s, &stats).await;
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
                let stats = self.engine.get_live_stats();
                let _ = update_stat_button_ui(i, s, &stats).await;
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
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.avol_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let _ = self.update_dial_ui(i, s).await;
        Ok(())
    }

    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        if s.application_name.is_empty() {
            return Ok(());
        }
        let _ = toggle_app_mute(&s.application_name);
        let _ = self.update_dial_ui(i, s).await;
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
        log_to_file(&format!("DIAL ROTATED! Delta: {}, App: {}", delta, s.application_name), "DEBUG");
        if s.application_name.is_empty() {
            return Ok(());
        }

        let mut current_vol = s.default_volume;
        if let Ok(apps) = list_playing_applications() {
            for app in apps {
                if app.name.to_lowercase().contains(&s.application_name.to_lowercase())
                    || app.name == s.application_name
                {
                    current_vol = app.volume_percent;
                    break;
                }
            }
        }

        let new_vol = (current_vol + (delta as f32 * 2.0)).clamp(0.0, 100.0);
        log_to_file(&format!("Calculated new volume: {}% for {}", new_vol, s.application_name), "DEBUG");

        let mut cur = s.clone();
        cur.default_volume = new_vol;
        let _ = i.set_settings(&cur).await;
        let res = set_app_volume(&s.application_name, new_vol);
        log_to_file(&format!("set_app_volume result: {:?}", res), "DEBUG");

        let _ = self.update_dial_ui(i, &cur).await;
        let _ = i
            .send_to_property_inspector(&serde_json::json!({"event": "forceFetchApps"}))
            .await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let _ = self.update_dial_ui(i, s).await;
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _s: &Self::Settings,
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
                    let _ = set_app_volume(app, vol as f32);
                }
                return Ok(());
            }
            if event != "logMessage" {
                log_to_file(&format!("Received event on AppVolume action: {}", event), "INFO");
            }
        }
        common_events(i, p, &self.engine).await
    }
}

impl AppVolumeAction {
    /// Renders the application icon, name, live volume percentage, and mute indicator as a 144x144 SVG.
    async fn update_dial_ui(&self, i: &Instance, s: &AppVolumeSettings) -> OpenActionResult<()> {
        if s.application_name.is_empty() {
            let _ = i.set_image(Some(String::new()), None).await;
            return Ok(());
        }

        let mut current_vol = s.default_volume;
        let mut icon_data = "🔈".to_string();
        if s.application_name.to_lowercase().contains("a50")
            || s.application_name.to_lowercase().contains("headset")
            || s.application_name.to_lowercase().contains("headphones")
        {
            icon_data = "🎧".to_string();
        } else if s.application_name.contains("Master Volume") {
            icon_data = "🔊".to_string();
        }
        let mut is_emoji = true;
        let mut is_muted = false;

        if let Ok(apps) = list_playing_applications() {
            for app in apps {
                if app.name.to_lowercase().contains(&s.application_name.to_lowercase())
                    || app.name == s.application_name
                {
                    current_vol = app.volume_percent;
                    is_muted = app.is_muted;
                    if let Some(uri) = app.icon_uri {
                        icon_data = uri;
                        if icon_data.starts_with("data:image") {
                            is_emoji = false;
                        }
                    }
                    break;
                }
            }
        }

        let display_name = if s.application_name.len() > 14 {
            &s.application_name[..14]
        } else {
            &s.application_name
        };

        let title_char_count = display_name.chars().count().max(1) as f64;
        let title_font_size = ((140.0 / (title_char_count * 0.55)).floor() as u32).clamp(12, 28);

        let title_bg = if s.show_title {
            "<rect x='0' y='0' width='144' height='46' fill='#00111a' opacity='0.85' />"
        } else {
            ""
        };
        let title_svg = if s.show_title {
            format!(
                "<text x='72' y='32' font-size='{}' fill='#e0f8ff' font-weight='bold' font-family='sans-serif' text-anchor='middle'>{}</text>",
                title_font_size,
                display_name.to_uppercase()
            )
        } else {
            String::new()
        };

        let vol_str = format!("{:.0}%", current_vol);
        let vol_char_count = vol_str.chars().count().max(1) as f64;
        let vol_font_size = ((140.0 / (vol_char_count * 0.55)).floor() as u32).clamp(16, 42);

        let vol_bg = if s.show_vol {
            "<rect x='0' y='98' width='144' height='46' fill='#00111a' opacity='0.85' />"
        } else {
            ""
        };
        let vol_svg = if s.show_vol {
            let vol_color = if is_muted { "#ff3c3c" } else { "#00f0ff" };
            format!(
                "<text x='72' y='134' font-size='{}' fill='{}' font-weight='900' font-family='sans-serif' text-anchor='middle'>{}</text>",
                vol_font_size, vol_color, vol_str
            )
        } else {
            String::new()
        };

        let icon_svg = if is_emoji {
            format!(
                "<text x='72' y='72' font-size='100' text-anchor='middle' dominant-baseline='central'>{}</text>",
                icon_data
            )
        } else {
            let opacity = if is_muted { "0.3" } else { "1.0" };
            format!(
                "<image x='8' y='8' width='128' height='128' href='{}' opacity='{}' preserveAspectRatio='xMidYMid meet' />",
                icon_data, opacity
            )
        };

        let mute_overlay = if is_muted {
            "<text x='72' y='74' font-size='110' fill='#ff3c3c' font-weight='bold' font-family='sans-serif' text-anchor='middle' dominant-baseline='central'>X</text>"
        } else {
            ""
        };

        let bg_svg = if is_muted && !s.img_toggle.is_empty() {
            format!(
                "<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />",
                s.img_toggle
            )
        } else if !s.img_default.is_empty() {
            format!(
                "<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />",
                s.img_default
            )
        } else {
            "<rect width='144' height='144' fill='#000a0f' />".to_string()
        };

        let svg = format!(
            "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>{}{}{}{}{}{}{}</svg>",
            bg_svg, icon_svg, mute_overlay, title_bg, title_svg, vol_bg, vol_svg
        );

        let b64 = general_purpose::STANDARD.encode(svg);
        let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await;
        Ok(())
    }
}

// --- 7. Scroll Wheel Dial (Encoder Dial -> Virtual Mouse Wheel) ---

/// Twist the dial -> sends high-res scroll wheel events (`120 * sensitivity` per tick) via uinput.
pub struct ScrollWheelAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for ScrollWheelAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.ScrollWheelDial";
    type Settings = ScrollWheelSettings;

    async fn dial_rotate(
        &self,
        _i: &Instance,
        s: &Self::Settings,
        delta: i16,
        _pressed: bool,
    ) -> OpenActionResult<()> {
        let sens = if s.sensitivity == 0 { 1 } else { s.sensitivity };
        log_to_file(&format!("SCROLL DIAL ROTATED! Delta: {}, Sens: {}", delta, sens), "DEBUG");
        let amount = delta as i32 * 120 * sens;
        let _ = self.engine.worker.tx.send(WorkJob::RawAction(InputAction::Scroll(amount)));
        Ok(())
    }

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "SWD", &self.engine.swd_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.swd_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn dial_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
        Ok(())
    }

    async fn dial_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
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

// --- 8. Start Star Citizen (Wine / RSI Launcher starter) ---

/// Press a deck key -> launches `RSI Launcher.exe` using the configured SC Install Root and Wine runner.
pub struct StartGameAction {
    pub engine: Arc<PluginEngine>,
}

#[async_trait]
impl Action for StartGameAction {
    const UUID: ActionUuid = "com.linuxcitizen.starcitizen.StartGame";
    type Settings = StartGameSettings;

    async fn will_appear(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        let assigned = self.engine.assign_id(&i.instance_id, "STR", &self.engine.start_game_ids);
        let mut cur = s.clone();
        cur.instance_id = i.instance_id.clone();
        if cur.identifier != assigned {
            cur.identifier = assigned;
            let _ = i.set_settings(&cur).await;
        }
        let _ = i.send_to_property_inspector(&cur).await;
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn did_receive_settings(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file(&format!("did_receive_settings fired! img_default len: {}", s.img_default.len()), "DEBUG");
        apply_action_icon(i, Self::UUID, &s.img_default).await;
        Ok(())
    }

    async fn will_disappear(&self, i: &Instance, _: &Self::Settings) -> OpenActionResult<()> {
        self.engine.start_game_ids.remove(&i.instance_id);
        Ok(())
    }

    async fn key_up(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        handle_toggle_release(&self.engine, i, Self::UUID, &s.img_default, &s.img_toggle).await;
        Ok(())
    }

    async fn key_down(&self, i: &Instance, s: &Self::Settings) -> OpenActionResult<()> {
        log_to_file("StartGameAction key_down triggered!", "INFO");
        if !s.img_pressed.is_empty() {
            let _ = i.set_image(Some(s.img_pressed.clone()), Some(0)).await;
        }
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

        let wine_bin = resolve_wine_command(&root);
        let launcher_exe = "C:\\Program Files\\Roberts Space Industries\\RSI Launcher\\RSI Launcher.exe";

        match std::process::Command::new(&wine_bin)
            .env("WINEPREFIX", &root)
            .arg(launcher_exe)
            .spawn()
        {
            Ok(child) => {
                let msg = format!("RSI Launcher started via {}. PID: {}", wine_bin, child.id());
                self.engine.add_activity("LAUNCH", &msg);
            }
            Err(e) => {
                let msg = format!("Direct launch failed using '{}': {}", wine_bin, e);
                self.engine.add_activity("LAUNCH", "Critical: Failed to spawn wine process.");
                log_to_file(&msg, "ERROR");
            }
        }
        Ok(())
    }

    async fn send_to_plugin(
        &self,
        i: &Instance,
        _: &Self::Settings,
        p: &serde_json::Value,
    ) -> OpenActionResult<()> {
        if let Some(event) = p.get("event").and_then(|v| v.as_str()) {
            if event == "requestGameStatus" {
                let running = std::process::Command::new("pgrep")
                    .arg("-f")
                    .arg("StarCitizen.exe")
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                let os = detect_linux_distro();
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateGameStatus",
                        "payload": { "running": running }
                    }))
                    .await;
                let _ = i
                    .send_to_property_inspector(&serde_json::json!({
                        "event": "updateSystemOS",
                        "payload": { "os": os }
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
            if !gs.sc_root.is_empty() {
                let mut final_root = gs.sc_root.clone();
                if let Some(true_root) = find_true_root(&gs.sc_root) {
                    final_root = true_root;
                }

                let current_root =
                    self.engine.sc_root.get("root").map(|r| r.value().clone()).unwrap_or_default();
                if final_root != current_root {
                    self.engine.add_activity("CONFIG", &format!("SC Root set to: {}", final_root));
                    self.engine.sc_root.insert("root".into(), final_root.clone());
                    save_root_to_cache(&final_root);

                    // Auto-derive actionmaps.xml from the newly selected root
                    let derived = format!(
                        "{}/drive_c/Program Files/Roberts Space Industries/StarCitizen/LIVE/user/client/0/Profiles/default/actionmaps.xml",
                        final_root
                    );
                    if std::path::Path::new(&derived).exists() {
                        self.engine.add_activity("SCAN", &format!("Auto-detected XML in root: {}", derived));
                        self.engine.actionmaps_path.insert("path".into(), derived.clone());
                        save_path_to_cache(&derived);
                        self.engine.reload_binds(false);
                    }
                }
            }

            if !gs.actionmaps_path.is_empty() {
                let current_path = self
                    .engine
                    .actionmaps_path
                    .get("path")
                    .map(|r| r.value().clone())
                    .unwrap_or_default();
                if gs.actionmaps_path != current_path {
                    self.engine.add_activity("FILE", &format!("Path manually set to: {}", gs.actionmaps_path));
                    self.engine.actionmaps_path.insert("path".into(), gs.actionmaps_path.clone());
                    save_path_to_cache(&gs.actionmaps_path);
                    self.engine.reload_binds(false);
                }
            }

            let secs = if gs.poll_unit == "s" {
                gs.poll_rate
            } else {
                gs.poll_rate * 60
            };
            let final_secs = secs.max(10);

            let old_secs = self.engine.watcher_interval.swap(final_secs, Ordering::SeqCst);
            if old_secs != final_secs {
                self.engine.add_activity("CONFIG", &format!("Sync rate updated to {}s.", final_secs));
                log_to_file(&format!("Watcher poll rate updated to {}s.", final_secs), "INFO");
                self.engine.watcher_notify.notify_one();
            }
        }
        Ok(())
    }
}
