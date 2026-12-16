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
//!   3. It plugs all 8 Stream Deck / OpenDeck button & dial types into OpenDeck so they appear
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
mod paths;
mod stats;

use actions::*;
use engine::PluginEngine;
use openaction::global_events::set_global_event_handler;
use openaction::{register_action, run, OpenActionResult};
use paths::log_to_file;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

/// Main async entry point launched by OpenDeck with CLI arguments (port, UUID, register event).
#[tokio::main]
async fn main() -> OpenActionResult<()> {
    // 1. Wake up the shared plugin brain (loads default keybinds, cached paths, and uinput worker).
    let engine = Arc::new(PluginEngine::new());

    // 2. Start the background keybind watcher.
    //    It sleeps for the user's configured interval (default 30s), wakes up immediately if the
    //    user changes that interval in Global Settings, and silently checks actionmaps.xml.
    let loop_engine = engine.clone();
    tokio::spawn(async move {
        loop {
            let secs = loop_engine.watcher_interval.load(Ordering::SeqCst);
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

    // 4. Hand control over to OpenAction's WebSocket event loop until OpenDeck shuts us down.
    run(std::env::args().collect()).await
}
