//! =========================================================================================
//! src/input.rs — VIRTUAL KEYBOARD & MOUSE DRIVER (`/dev/uinput`)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! When you press a button on your OpenDeck, Linux needs to believe a real physical keyboard
//! or mouse just got pressed—even on Wayland and inside Wine/Star Citizen.
//! This file creates one permanent "virtual keyboard + mouse" device via Linux's `/dev/uinput`
//! kernel interface and runs a dedicated background worker thread that presses and releases
//! keys, scrolls the mouse wheel, or plays timed macros step by step.
//!
//! FOR FUTURE AIs:
//! - WHY A SINGLE PERSISTENT THREAD: Creating a new `VirtualDevice` per keypress takes ~100ms
//!   and causes missed keys in Star Citizen. Keeping one `VirtualDevice` alive on a dedicated
//!   blocking `std::thread` fed by a `tokio::sync::mpsc::unbounded_channel` gives sub-ms latency.
//! - WHY `mouse-keyboard-input` + `KEY_KP*`: Star Citizen distinguishes top-row numbers (`KEY_1`)
//!   from Numpad numbers (`KEY_KP1`). Our UI labels Numpad keys with an `n` prefix (`n1`, `n+`),
//!   which `map_label_to_info()` translates into true Linux `KEY_KP*` evdev scancodes.
//! - TIMING: The 15ms inter-key delay, 50ms hold delay, and 5ms release delay are tuned so
//!   Wine/DirectInput reliably sees modifier combos (e.g. `LAlt+N`) inside Star Citizen.

use crate::keybinds::split_key_sequence;
use crate::models::{GroupEntryType, InputAction, WorkJob};
use crate::paths::log_to_file;
use dashmap::DashMap;
use mouse_keyboard_input::key_codes::*;
use mouse_keyboard_input::VirtualDevice;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tokio::sync::mpsc;

/// Handle to the background virtual keyboard/mouse thread.
/// Actions send `WorkJob` tickets into `tx` without ever blocking OpenDeck's async event loop.
pub struct InputWorker {
    pub tx: mpsc::UnboundedSender<WorkJob>,
}

impl InputWorker {
    /// Spawns the background OS thread that owns `/dev/uinput` and executes incoming input jobs.
    pub fn new(resolved_binds: Arc<DashMap<String, String>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<WorkJob>();
        thread::spawn(move || {
            log_to_file("Uinput Device Initializing...", "INFO");
            let mut device = match VirtualDevice::default() {
                Ok(d) => d,
                Err(e) => {
                    // Usually means /dev/uinput isn't loaded or user lacks 'input' group permissions.
                    log_to_file(&format!("UINPUT ERROR: {}", e), "ERROR");
                    return;
                }
            };
            log_to_file("Uinput Device Initialized Successfully.", "INFO");

            // Wait forever for button presses, dial turns, or macro chains from OpenDeck actions.
            while let Some(job) = rx.blocking_recv() {
                match job {
                    // Single key or combo (e.g. "LAlt+r")
                    WorkJob::Single(seq) => simulate_sequence(&mut device, &seq),

                    // Direct low-level event (e.g. Scroll Wheel Dial rotation)
                    WorkJob::RawAction(action) => match action {
                        InputAction::Key(code) => {
                            let _ = device.press(code);
                            thread::sleep(Duration::from_millis(10));
                            let _ = device.release(code);
                        }
                        InputAction::Scroll(dy) => {
                            let _ = device.scroll_y(dy);
                        }
                        InputAction::MouseMove(dx, dy) => {
                            let _ = device.move_mouse_x(dx);
                            let _ = device.move_mouse_y(dy);
                        }
                    },

                    // Multi-step macro sequence with optional per-step delays
                    WorkJob::Sequence(entries) => {
                        for (i, entry) in entries.iter().enumerate() {
                            if entry.delay > 0.0 {
                                let ms = if entry.delay_unit == "s" {
                                    (entry.delay * 1000.0) as u64
                                } else {
                                    entry.delay as u64
                                };
                                if ms > 0 {
                                    log_to_file(
                                        &format!(
                                            "[MACRO] Step {}: Sleeping for {}ms (Raw: {} {})",
                                            i, ms, entry.delay, entry.delay_unit
                                        ),
                                        "INFO",
                                    );
                                    thread::sleep(Duration::from_millis(ms));
                                }
                            } else {
                                log_to_file(
                                    &format!(
                                        "[MACRO] Step {}: No delay (Raw: {} {})",
                                        i, entry.delay, entry.delay_unit
                                    ),
                                    "INFO",
                                );
                            }

                            // Resolve either a custom key combo or a live Star Citizen action bind
                            let seq = match entry.entry_type {
                                GroupEntryType::Custom => entry.key.clone(),
                                GroupEntryType::Citizen => resolved_binds
                                    .get(&entry.action_id)
                                    .map(|r| r.value().clone())
                                    .unwrap_or_default(),
                            };
                            log_to_file(
                                &format!("[MACRO] Step {}: Simulating sequence '{}'", i, seq),
                                "INFO",
                            );
                            simulate_sequence(&mut device, &seq);
                        }
                    }
                }
            }
        });
        Self { tx }
    }
}

/// Presses every key in a combo (e.g. `"LAlt+n"` -> hold `LAlt`, wait 15ms, press `n`, hold 50ms,
/// then release `n`, wait 5ms, release `LAlt`) so games see a clean human-like chord.
pub fn simulate_sequence(device: &mut VirtualDevice, sequence: &str) {
    if sequence.is_empty() {
        return;
    }
    let mut pressed_keys = Vec::new();
    let parts = split_key_sequence(sequence);

    // 1. Press all keys in order (modifiers first)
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
                thread::sleep(Duration::from_millis(15));
            }
        }
    }
    let _ = device.synchronize();
    thread::sleep(Duration::from_millis(50));

    // 2. Release held keys in reverse order (primary key first, modifiers last)
    for code in pressed_keys.into_iter().rev() {
        let _ = device.release(code);
        thread::sleep(Duration::from_millis(5));
    }
    let _ = device.synchronize();
}

/// Translates our normalized text labels (like `"LAlt"`, `"n5"`, `"n+"`, `"Mouse1"`, `"Scroll Up"`)
/// into Linux evdev hardware scancodes understood by `/dev/uinput`.
pub fn map_label_to_info(label: &str) -> Option<InputAction> {
    let l = label.trim().to_lowercase();
    match l.as_str() {
        // Modifiers
        "lctrl" => Some(InputAction::Key(KEY_LEFTCTRL)),
        "rctrl" => Some(InputAction::Key(KEY_RIGHTCTRL)),
        "lalt" => Some(InputAction::Key(KEY_LEFTALT)),
        "ralt" => Some(InputAction::Key(KEY_RIGHTALT)),
        "lshift" => Some(InputAction::Key(KEY_LEFTSHIFT)),
        "rshift" => Some(InputAction::Key(KEY_RIGHTSHIFT)),
        // Common control & arrow keys
        "space" => Some(InputAction::Key(KEY_SPACE)),
        "enter" => Some(InputAction::Key(KEY_ENTER)),
        "esc" => Some(InputAction::Key(KEY_ESC)),
        "bksp" => Some(InputAction::Key(KEY_BACKSPACE)),
        "tab" => Some(InputAction::Key(KEY_TAB)),
        "up" => Some(InputAction::Key(KEY_UP)),
        "down" => Some(InputAction::Key(KEY_DOWN)),
        "left" => Some(InputAction::Key(KEY_LEFT)),
        "right" => Some(InputAction::Key(KEY_RIGHT)),
        // Mouse buttons, wheel (120 = 1 high-res wheel click), & axis nudges
        "mouse1" => Some(InputAction::Key(BTN_LEFT)),
        "mouse2" => Some(InputAction::Key(BTN_RIGHT)),
        "mouse3" => Some(InputAction::Key(BTN_MIDDLE)),
        "scroll up" => Some(InputAction::Scroll(120)),
        "scroll down" => Some(InputAction::Scroll(-120)),
        "mousex_right" => Some(InputAction::MouseMove(100, 0)),
        "mousex_left" => Some(InputAction::MouseMove(-100, 0)),
        "mousey_down" => Some(InputAction::MouseMove(0, 100)),
        "mousey_up" => Some(InputAction::MouseMove(0, -100)),
        // Function row F1-F12
        "f1" => Some(InputAction::Key(KEY_F1)),
        "f2" => Some(InputAction::Key(KEY_F2)),
        "f3" => Some(InputAction::Key(KEY_F3)),
        "f4" => Some(InputAction::Key(KEY_F4)),
        "f5" => Some(InputAction::Key(KEY_F5)),
        "f6" => Some(InputAction::Key(KEY_F6)),
        "f7" => Some(InputAction::Key(KEY_F7)),
        "f8" => Some(InputAction::Key(KEY_F8)),
        "f9" => Some(InputAction::Key(KEY_F9)),
        "f10" => Some(InputAction::Key(KEY_F10)),
        "f11" => Some(InputAction::Key(KEY_F11)),
        "f12" => Some(InputAction::Key(KEY_F12)),
        // Symbols & punctuation
        "[" => Some(InputAction::Key(KEY_LEFTBRACE)),
        "]" => Some(InputAction::Key(KEY_RIGHTBRACE)),
        "\\" => Some(InputAction::Key(KEY_BACKSLASH)),
        ";" => Some(InputAction::Key(KEY_SEMICOLON)),
        "'" => Some(InputAction::Key(KEY_APOSTROPHE)),
        "," => Some(InputAction::Key(KEY_COMMA)),
        "." => Some(InputAction::Key(KEY_DOT)),
        "/" => Some(InputAction::Key(KEY_SLASH)),
        "-" => Some(InputAction::Key(KEY_MINUS)),
        "=" => Some(InputAction::Key(KEY_EQUAL)),
        "`" => Some(InputAction::Key(KEY_GRAVE)),
        // True Numpad scancodes (KEY_KP* so Star Citizen doesn't confuse them with top-row digits)
        "n1" => Some(InputAction::Key(KEY_KP1)),
        "n2" => Some(InputAction::Key(KEY_KP2)),
        "n3" => Some(InputAction::Key(KEY_KP3)),
        "n4" => Some(InputAction::Key(KEY_KP4)),
        "n5" => Some(InputAction::Key(KEY_KP5)),
        "n6" => Some(InputAction::Key(KEY_KP6)),
        "n7" => Some(InputAction::Key(KEY_KP7)),
        "n8" => Some(InputAction::Key(KEY_KP8)),
        "n9" => Some(InputAction::Key(KEY_KP9)),
        "n0" => Some(InputAction::Key(KEY_KP0)),
        "n." => Some(InputAction::Key(KEY_KPDOT)),
        "nent" => Some(InputAction::Key(KEY_KPENTER)),
        "num" => Some(InputAction::Key(KEY_NUMLOCK)),
        "n/" => Some(InputAction::Key(KEY_KPSLASH)),
        "n*" => Some(InputAction::Key(KEY_KPASTERISK)),
        "n-" => Some(InputAction::Key(KEY_KPMINUS)),
        "n+" => Some(InputAction::Key(KEY_KPPLUS)),
        // Navigation & system keys
        "ins" => Some(InputAction::Key(KEY_INSERT)),
        "hm" => Some(InputAction::Key(KEY_HOME)),
        "pgu" => Some(InputAction::Key(KEY_PAGEUP)),
        "del" => Some(InputAction::Key(KEY_DELETE)),
        "end" => Some(InputAction::Key(KEY_END)),
        "pgd" => Some(InputAction::Key(KEY_PAGEDOWN)),
        "prt" => Some(InputAction::Key(KEY_SYSRQ)),
        "scr" => Some(InputAction::Key(KEY_SCROLLLOCK)),
        "pse" => Some(InputAction::Key(KEY_PAUSE)),
        "win" => Some(InputAction::Key(KEY_LEFTMETA)),
        "ctx" => Some(InputAction::Key(KEY_COMPOSE)),
        // Letters A-Z
        "a" => Some(InputAction::Key(KEY_A)),
        "b" => Some(InputAction::Key(KEY_B)),
        "c" => Some(InputAction::Key(KEY_C)),
        "d" => Some(InputAction::Key(KEY_D)),
        "e" => Some(InputAction::Key(KEY_E)),
        "f" => Some(InputAction::Key(KEY_F)),
        "g" => Some(InputAction::Key(KEY_G)),
        "h" => Some(InputAction::Key(KEY_H)),
        "i" => Some(InputAction::Key(KEY_I)),
        "j" => Some(InputAction::Key(KEY_J)),
        "k" => Some(InputAction::Key(KEY_K)),
        "l" => Some(InputAction::Key(KEY_L)),
        "m" => Some(InputAction::Key(KEY_M)),
        "n" => Some(InputAction::Key(KEY_N)),
        "o" => Some(InputAction::Key(KEY_O)),
        "p" => Some(InputAction::Key(KEY_P)),
        "q" => Some(InputAction::Key(KEY_Q)),
        "r" => Some(InputAction::Key(KEY_R)),
        "s" => Some(InputAction::Key(KEY_S)),
        "t" => Some(InputAction::Key(KEY_T)),
        "u" => Some(InputAction::Key(KEY_U)),
        "v" => Some(InputAction::Key(KEY_V)),
        "w" => Some(InputAction::Key(KEY_W)),
        "x" => Some(InputAction::Key(KEY_X)),
        "y" => Some(InputAction::Key(KEY_Y)),
        "z" => Some(InputAction::Key(KEY_Z)),
        // Top-row number keys 1-0 (evdev scancode 11 = KEY_0)
        "1" => Some(InputAction::Key(KEY_1)),
        "2" => Some(InputAction::Key(KEY_2)),
        "3" => Some(InputAction::Key(KEY_3)),
        "4" => Some(InputAction::Key(KEY_4)),
        "5" => Some(InputAction::Key(KEY_5)),
        "6" => Some(InputAction::Key(KEY_6)),
        "7" => Some(InputAction::Key(KEY_7)),
        "8" => Some(InputAction::Key(KEY_8)),
        "9" => Some(InputAction::Key(KEY_9)),
        "0" => Some(InputAction::Key(11)),
        _ => None,
    }
}
