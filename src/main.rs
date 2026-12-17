//! =========================================================================================
//! src/main.rs — THE FRONT DOOR (STARTUP & MAIN LOOP)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This is the very first file Linux runs when OpenDeck starts the Linux Citizen plugin.
//! Think of it like the ignition key of your spaceship:
//!   1. It wakes up the plugin's shared "brain" (`PluginEngine`), which loads your Star Citizen
//!      keybinds and starts the virtual keyboard driver.
//!   2. It starts a quiet background timer that checks Star Citizen's `actionmaps.xml` every
//!      few seconds in case you changed a keybind in-game.
//!   3. It plugs all 9 Stream Deck / OpenDeck button & dial types into OpenDeck so they appear
//!      and respond when you press or twist them.
//!
//! FOR FUTURE AIs:
//! - Keep this file thin (~60 lines). Business logic belongs in the domain modules below.
//! - `GlobalHandler` is leaked via `Box::leak` because `openaction::set_global_event_handler`
//!   requires a `'static` reference.
//! - The background watcher loop intentionally stays silent in `plugin.log` unless
//!   `reload_binds(false)` actually detects a changed bind, preventing multi-megabyte log spam.

mod actions;
mod audio_control;
mod engine;
mod input;
mod keybinds;
mod models;
mod pages;
mod paths;
mod picker;
mod stats;

use actions::*;
use engine::PluginEngine;
use openaction::global_events::set_global_event_handler;
use openaction::{register_action, run, OpenActionResult};
use std::sync::Arc;
use std::time::Duration;

/// Main async entry point launched by OpenDeck with CLI arguments (port, UUID, register event).
#[tokio::main]
async fn main() -> OpenActionResult<()> {
    // 1. Wake up the shared plugin brain (loads default keybinds, cached paths, and uinput worker).
    let engine = Arc::new(PluginEngine::new());

    // 1b. Non-destructive startup check: if a connected device doesn't have a dedicated
    //     "Linux Citizen" OpenDeck profile yet, create it automatically (matched to exact
    //     hardware keys & dials + Star Citizen Starter Pack) without EVER modifying
    //     `Default.json` or any other existing profile!
    pages::ensure_linux_citizen_profiles_on_startup();

    // 2. Start the automatic 5-second background keybind watcher.
    //    `reload_binds(false)` checks the file's kernel `modified()` timestamp first (~2µs),
    //    so idle ticks use virtually 0% CPU while in-game rebinds sync automatically within 5s.
    let loop_engine = engine.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            loop_engine.reload_binds(false);
        }
    });

    // 2b. Start the lightweight 2.5-second background monitor for:
    //     - Volume Dial auto-reconnect (ONE shared `pactl` query; skips if no dials assigned)
    //     - Hosted Live Statistics refresh inside Page Navigator slots
    let audio_engine = engine.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            AppVolumeAction::refresh_all_volume_dials(&audio_engine).await;
            PageNavAction::refresh_hosted_stats_keys(&audio_engine).await;
            StartGameAction::refresh_start_game_keys(&audio_engine).await;
        }
    });

    // 3. Register the Global Settings listener and every button/dial action with OpenDeck.
    set_global_event_handler(Box::leak(Box::new(GlobalHandler { engine: engine.clone() })));
    register_action(CitizenKeyAction { engine: engine.clone() }).await;
    register_action(CustomKeyAction { engine: engine.clone() }).await;
    register_action(GroupAction { engine: engine.clone() }).await;
    register_action(TaskKillAction { engine: engine.clone() }).await;
    register_action(StatisticsAction { engine: engine.clone() }).await;
    register_action(AppVolumeAction { engine: engine.clone() }).await;
    register_action(ScrollWheelAction { engine: engine.clone() }).await;
    register_action(StartGameAction { engine: engine.clone() }).await;
    register_action(PageNavAction { engine: engine.clone() }).await;

    // 4. Hand control over to OpenAction's WebSocket event loop until OpenDeck shuts us down.
    run(std::env::args().collect()).await
}
