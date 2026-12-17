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
//! - AUTO-RECOVERY: If `/dev/uinput` isn't accessible on startup (e.g. a new user hasn't added
//!   themselves to the `input` group or applied udev rules yet), the worker stays alive instead
//!   of exiting permanently and automatically retries opening `/dev/uinput` on incoming presses.
//!   Once permissions are fixed, buttons immediately start working without restarting OpenDeck!
//! - WHY `mouse-keyboard-input` + `KEY_KP*`: Star Citizen distinguishes top-row numbers (`KEY_1`)
//!   from Numpad numbers (`KEY_KP1`). Our UI labels Numpad keys with an `n` prefix (`n1`, `n+`),
//!   which `map_label_to_info()` translates into true Linux `KEY_KP*` evdev scancodes.
//! - TIMING: The 15ms inter-key delay, 50ms hold delay, and 5ms release delay are tuned so
//!   Wine/DirectInput reliably sees modifier combos (e.g. `LAlt+N`) inside Star Citizen.

use crate::keybinds::split_key_sequence;
use crate::models::{GroupEntryType, InputAction, WorkJob};
use crate::paths::{log_event, log_to_file};
use dashmap::DashMap;
use mouse_keyboard_input::key_codes::*;
use mouse_keyboard_input::VirtualDevice;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

/// Handle to the background virtual keyboard/mouse thread.
/// Actions send `WorkJob` tickets into `tx` without ever blocking OpenDeck's async event loop.
pub struct InputWorker {
    pub tx: mpsc::UnboundedSender<WorkJob>,
    /// Live health flag: `true` whenever `InputWorker` holds an active open `/dev/uinput` handle.
    pub uinput_ready: Arc<AtomicBool>,
}

impl InputWorker {
    /// Returns `true` if the `/dev/uinput` virtual keyboard/mouse driver is currently open and live.
    pub fn is_ready(&self) -> bool {
        self.uinput_ready.load(Ordering::Acquire)
    }

    /// Spawns the background OS thread that owns `/dev/uinput` and executes incoming input jobs.
    /// Automatically recovers if `/dev/uinput` permissions are fixed after OpenDeck has started.
    pub fn new(resolved_binds: Arc<DashMap<String, String>>) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<WorkJob>();
        let uinput_ready = Arc::new(AtomicBool::new(false));
        let ready_flag = uinput_ready.clone();
        thread::spawn(move || {
            log_to_file("Uinput Device Initializing...", "INFO");
            let mut device: Option<VirtualDevice> = match VirtualDevice::default() {
                Ok(d) => {
                    log_to_file("Uinput Device Initialized Successfully.", "INFO");
                    ready_flag.store(true, Ordering::Release);
                    Some(d)
                }
                Err(e) => {
                    // Usually means /dev/uinput isn't loaded or user lacks 'input' group permissions.
                    // Stay alive so the moment permissions are fixed, the next press auto-recovers!
                    ready_flag.store(false, Ordering::Release);
                    log_event(
                        "BACKEND",
                        "SIM",
                        "ERROR",
                        &format!(
                            "UINPUT init failed ({}). Fix permissions in Settings -> Permissions; worker will auto-recover on next press.",
                            e
                        ),
                    );
                    None
                }
            };
            let mut last_err_log: Option<Instant> = None;

            // Tracks currently held key combos per button instance so Live Hold and Timed Hold
            // can hold keys down WITHOUT blocking other buttons on this worker thread.
            // Maps `hold_key` -> `(generation_token, pressed_evdev_scancodes)`.
            let mut held_keys: HashMap<String, (u64, Vec<u16>)> = HashMap::new();

            // Wait forever for button presses, dial turns, or macro chains from OpenDeck actions.
            while let Some(job) = rx.blocking_recv() {
                // Non-invasive live driver health probe from Settings -> Permissions "TEST" button
                if let WorkJob::ProbeDriver(reply) = job {
                    if device.is_some() {
                        ready_flag.store(true, Ordering::Release);
                        let _ = reply.send(Ok(()));
                    } else {
                        match VirtualDevice::default() {
                            Ok(d) => {
                                log_event(
                                    "BACKEND",
                                    "SIM",
                                    "INFO",
                                    "/dev/uinput AUTO-RECOVERED via Permissions Driver Test! Virtual keyboard/mouse is online.",
                                );
                                device = Some(d);
                                ready_flag.store(true, Ordering::Release);
                                last_err_log = None;
                                let _ = reply.send(Ok(()));
                            }
                            Err(e) => {
                                ready_flag.store(false, Ordering::Release);
                                let _ = reply.send(Err(e.to_string()));
                            }
                        }
                    }
                    continue;
                }

                // Auto-recovery: if /dev/uinput wasn't ready earlier, retry right before handling the job.
                if device.is_none() {
                    // Don't bother retrying on a ReleaseUp when nothing could possibly be held
                    if matches!(job, WorkJob::ReleaseUp { .. }) {
                        continue;
                    }
                    match VirtualDevice::default() {
                        Ok(d) => {
                            log_event(
                                "BACKEND",
                                "SIM",
                                "INFO",
                                "/dev/uinput AUTO-RECOVERED! Virtual keyboard/mouse is now online.",
                            );
                            device = Some(d);
                            ready_flag.store(true, Ordering::Release);
                            last_err_log = None;
                        }
                        Err(e) => {
                            let should_log = last_err_log
                                .map(|t| t.elapsed() >= Duration::from_secs(5))
                                .unwrap_or(true);
                            if should_log {
                                log_event(
                                    "BACKEND",
                                    "SIM",
                                    "ERROR",
                                    &format!(
                                        "/dev/uinput still unavailable ({}). Check Settings -> Permissions (auto-retries on press).",
                                        e
                                    ),
                                );
                                last_err_log = Some(Instant::now());
                            }
                            continue;
                        }
                    }
                }

                let mut device_failed = false;
                if let Some(dev) = device.as_mut() {
                    match job {
                        // Single key or combo (standard 50ms tap, e.g. "LAlt+r")
                        WorkJob::Single(seq) => {
                            if !simulate_sequence(dev, &seq) {
                                device_failed = true;
                            }
                        }

                        // Press and keep keys held down until a matching ReleaseUp arrives.
                        // If this exact hold_key is already holding the same sequence (e.g. rapid
                        // continuous dial turning in Hold mode), refresh its token in-place WITHOUT
                        // releasing/re-pressing so the hold stays completely stutter-free!
                        WorkJob::PressDown { hold_key, token, sequence } => {
                            let target_scancodes: Vec<u16> = split_key_sequence(&sequence)
                                .iter()
                                .filter_map(|p| match map_label_to_info(p) {
                                    Some(InputAction::Key(c)) => Some(c),
                                    _ => None,
                                })
                                .collect();
                            let already_holding_same = held_keys
                                .get(&hold_key)
                                .map(|(_, prev)| !prev.is_empty() && *prev == target_scancodes)
                                .unwrap_or(false);

                            if already_holding_same {
                                if let Some((tok_slot, _)) = held_keys.get_mut(&hold_key) {
                                    *tok_slot = token;
                                }
                                // Still fire any embedded scroll / mouse-move impulse (e.g. `LAlt+Scroll Up`
                                // on a Custom Dial in Hold mode keeps `LAlt` held while ticking scroll!).
                                for p in split_key_sequence(&sequence) {
                                    match map_label_to_info(&p) {
                                        Some(InputAction::Scroll(y)) => {
                                            if dev.scroll_y(y).is_err() {
                                                device_failed = true;
                                            }
                                        }
                                        Some(InputAction::MouseMove(x, y)) => {
                                            if dev.move_mouse(x, y).is_err() {
                                                device_failed = true;
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            } else {
                                if let Some((_, prev_keys)) = held_keys.remove(&hold_key) {
                                    release_scancodes(dev, prev_keys);
                                }
                                let (pressed, ok) = press_sequence_down(dev, &sequence, &hold_key);
                                if !ok {
                                    device_failed = true;
                                } else if !pressed.is_empty() {
                                    held_keys.insert(hold_key, (token, pressed));
                                }
                            }
                        }

                        // Release previously held keys in reverse order (primary key first, modifiers last)
                        WorkJob::ReleaseUp { hold_key, token } => {
                            let should_release = match (held_keys.get(&hold_key), token) {
                                (Some((active_tok, _)), Some(req_tok)) => *active_tok == req_tok,
                                (Some(_), None) => true,
                                (None, _) => false,
                            };
                            if should_release {
                                if let Some((_, keys)) = held_keys.remove(&hold_key) {
                                    let count = keys.len();
                                    if !release_scancodes(dev, keys) {
                                        device_failed = true;
                                    } else {
                                        log_event(
                                            "BACKEND",
                                            "SIM",
                                            "INFO",
                                            &format!(
                                                "uinput HOLD UP hold_key='{}' (released={} key(s))",
                                                hold_key, count
                                            ),
                                        );
                                    }
                                }
                            }
                        }

                        // Direct low-level event (e.g. Scroll Wheel Dial rotation)
                        WorkJob::RawAction(action) => match action {
                            InputAction::Key(code) => {
                                let p_ok = dev.press(code).is_ok();
                                thread::sleep(Duration::from_millis(10));
                                let r_ok = dev.release(code).is_ok();
                                if !p_ok || !r_ok {
                                    device_failed = true;
                                } else {
                                    log_event("BACKEND", "SIM", "INFO", &format!("uinput raw key scancode={}", code));
                                }
                            }
                            InputAction::Scroll(dy) => {
                                if let Err(e) = dev.scroll_y(dy) {
                                    log_event("BACKEND", "SIM", "ERROR", &format!("uinput scroll_y({}) failed: {}", dy, e));
                                    device_failed = true;
                                } else {
                                    log_event("BACKEND", "SIM", "INFO", &format!("uinput scroll_y delta={}", dy));
                                }
                            }
                            InputAction::MouseMove(dx, dy) => {
                                if dev.move_mouse(dx, dy).is_err() {
                                    device_failed = true;
                                } else {
                                    log_event("BACKEND", "SIM", "INFO", &format!("uinput mouse_move dx={} dy={}", dx, dy));
                                }
                            }
                        },

                        // Multi-step macro sequence where EVERY step has its own Press Type:
                        // - "tap"   -> clean 50ms press + release
                        // - "timed" -> holds step's combo for `hold_duration_ms` then releases
                        // - "hold"  -> presses & keeps held down until `key_up` / `will_disappear` sends ReleaseUp
                        WorkJob::Sequence { hold_key, token, entries } => {
                            let mut macro_held: Vec<u16> = Vec::new();
                            for (i, entry) in entries.iter().enumerate() {
                                if entry.entry_type == GroupEntryType::Text {
                                    let txt = entry.text.trim();
                                    if txt.is_empty() {
                                        log_event(
                                            "BACKEND",
                                            "MACRO",
                                            "WARN",
                                            &format!("Step {}: skipped (empty text/console step)", i + 1),
                                        );
                                        continue;
                                    }
                                    let mode = if entry.text_mode.is_empty() {
                                        "console"
                                    } else {
                                        entry.text_mode.as_str()
                                    };
                                    log_event(
                                        "BACKEND",
                                        "MACRO",
                                        "INFO",
                                        &format!(
                                            "Step {}: TYPE TEXT (mode='{}', close={}) -> '{}'",
                                            i + 1,
                                            mode,
                                            entry.close_console,
                                            txt
                                        ),
                                    );
                                    if !type_text_step(dev, txt, mode, entry.close_console) {
                                        device_failed = true;
                                        break;
                                    }
                                    if i + 1 < entries.len() {
                                        thread::sleep(Duration::from_millis(50));
                                    }
                                    continue;
                                }

                                let seq = match entry.entry_type {
                                    GroupEntryType::Custom => entry.key.clone(),
                                    GroupEntryType::Citizen => resolved_binds
                                        .get(&entry.action_id)
                                        .map(|r| r.value().clone())
                                        .unwrap_or_default(),
                                    GroupEntryType::Text | GroupEntryType::None => String::new(),
                                };
                                if seq.is_empty() {
                                    log_event(
                                        "BACKEND",
                                        "MACRO",
                                        "WARN",
                                        &format!("Step {}: skipped (empty or UNBOUND key)", i + 1),
                                    );
                                    continue;
                                }

                                match entry.hold_mode.as_str() {
                                    "hold" => {
                                        log_event(
                                            "BACKEND",
                                            "MACRO",
                                            "INFO",
                                            &format!("Step {}: HOLD DOWN '{}'", i + 1, seq),
                                        );
                                        let (pressed, ok) = press_sequence_down(dev, &seq, &hold_key);
                                        if !ok {
                                            device_failed = true;
                                            break;
                                        }
                                        macro_held.extend(pressed);
                                    }
                                    "timed" => {
                                        let ms = entry.hold_duration_ms.clamp(50, 30_000);
                                        log_event(
                                            "BACKEND",
                                            "MACRO",
                                            "INFO",
                                            &format!("Step {}: TIMED HOLD ({}ms) '{}'", i + 1, ms, seq),
                                        );
                                        if !simulate_sequence_with_hold(dev, &seq, ms) {
                                            device_failed = true;
                                            break;
                                        }
                                    }
                                    _ => {
                                        log_event(
                                            "BACKEND",
                                            "MACRO",
                                            "INFO",
                                            &format!("Step {}: TAP (50ms) '{}'", i + 1, seq),
                                        );
                                        if !simulate_sequence_with_hold(dev, &seq, 50) {
                                            device_failed = true;
                                            break;
                                        }
                                    }
                                }

                                if i + 1 < entries.len() {
                                    thread::sleep(Duration::from_millis(30));
                                }
                            }

                            if !macro_held.is_empty() && !device_failed {
                                if let Some((_, prev_keys)) = held_keys.remove(&hold_key) {
                                    release_scancodes(dev, prev_keys);
                                }
                                held_keys.insert(hold_key, (token, macro_held));
                            }
                        }
                        WorkJob::ProbeDriver(_) => {}
                    }
                }

                // If the kernel uinput handle errored out (e.g. udev reload), drop it so the next
                // press cleanly re-opens a fresh VirtualDevice automatically.
                if device_failed {
                    log_event(
                        "BACKEND",
                        "SIM",
                        "WARN",
                        "/dev/uinput write error detected; resetting virtual device for auto-recovery on next press.",
                    );
                    held_keys.clear();
                    device = None;
                    ready_flag.store(false, Ordering::Release);
                }
            }
        });
        Self { tx, uinput_ready }
    }
}

/// Maps a printable ASCII character to `(needs_shift, linux_evdev_scancode)` for typing
/// Star Citizen console commands (`r_DisplayInfo 1`) and chat messages (`o7`, `/wave`) via `/dev/uinput`.
fn char_to_evdev(ch: char) -> Option<(bool, u16)> {
    match ch {
        'a' => Some((false, KEY_A)), 'A' => Some((true, KEY_A)),
        'b' => Some((false, KEY_B)), 'B' => Some((true, KEY_B)),
        'c' => Some((false, KEY_C)), 'C' => Some((true, KEY_C)),
        'd' => Some((false, KEY_D)), 'D' => Some((true, KEY_D)),
        'e' => Some((false, KEY_E)), 'E' => Some((true, KEY_E)),
        'f' => Some((false, KEY_F)), 'F' => Some((true, KEY_F)),
        'g' => Some((false, KEY_G)), 'G' => Some((true, KEY_G)),
        'h' => Some((false, KEY_H)), 'H' => Some((true, KEY_H)),
        'i' => Some((false, KEY_I)), 'I' => Some((true, KEY_I)),
        'j' => Some((false, KEY_J)), 'J' => Some((true, KEY_J)),
        'k' => Some((false, KEY_K)), 'K' => Some((true, KEY_K)),
        'l' => Some((false, KEY_L)), 'L' => Some((true, KEY_L)),
        'm' => Some((false, KEY_M)), 'M' => Some((true, KEY_M)),
        'n' => Some((false, KEY_N)), 'N' => Some((true, KEY_N)),
        'o' => Some((false, KEY_O)), 'O' => Some((true, KEY_O)),
        'p' => Some((false, KEY_P)), 'P' => Some((true, KEY_P)),
        'q' => Some((false, KEY_Q)), 'Q' => Some((true, KEY_Q)),
        'r' => Some((false, KEY_R)), 'R' => Some((true, KEY_R)),
        's' => Some((false, KEY_S)), 'S' => Some((true, KEY_S)),
        't' => Some((false, KEY_T)), 'T' => Some((true, KEY_T)),
        'u' => Some((false, KEY_U)), 'U' => Some((true, KEY_U)),
        'v' => Some((false, KEY_V)), 'V' => Some((true, KEY_V)),
        'w' => Some((false, KEY_W)), 'W' => Some((true, KEY_W)),
        'x' => Some((false, KEY_X)), 'X' => Some((true, KEY_X)),
        'y' => Some((false, KEY_Y)), 'Y' => Some((true, KEY_Y)),
        'z' => Some((false, KEY_Z)), 'Z' => Some((true, KEY_Z)),
        '1' => Some((false, KEY_1)), '!' => Some((true, KEY_1)),
        '2' => Some((false, KEY_2)), '@' => Some((true, KEY_2)),
        '3' => Some((false, KEY_3)), '#' => Some((true, KEY_3)),
        '4' => Some((false, KEY_4)), '$' => Some((true, KEY_4)),
        '5' => Some((false, KEY_5)), '%' => Some((true, KEY_5)),
        '6' => Some((false, KEY_6)), '^' => Some((true, KEY_6)),
        '7' => Some((false, KEY_7)), '&' => Some((true, KEY_7)),
        '8' => Some((false, KEY_8)), '*' => Some((true, KEY_8)),
        '9' => Some((false, KEY_9)), '(' => Some((true, KEY_9)),
        '0' => Some((false, 11)), ')' => Some((true, 11)),
        ' ' => Some((false, KEY_SPACE)),
        '-' => Some((false, KEY_MINUS)), '_' => Some((true, KEY_MINUS)),
        '=' => Some((false, KEY_EQUAL)), '+' => Some((true, KEY_EQUAL)),
        '[' => Some((false, KEY_LEFTBRACE)), '{' => Some((true, KEY_LEFTBRACE)),
        ']' => Some((false, KEY_RIGHTBRACE)), '}' => Some((true, KEY_RIGHTBRACE)),
        '\\' => Some((false, KEY_BACKSLASH)), '|' => Some((true, KEY_BACKSLASH)),
        ';' => Some((false, KEY_SEMICOLON)), ':' => Some((true, KEY_SEMICOLON)),
        '\'' => Some((false, KEY_APOSTROPHE)), '"' => Some((true, KEY_APOSTROPHE)),
        ',' => Some((false, KEY_COMMA)), '<' => Some((true, KEY_COMMA)),
        '.' => Some((false, KEY_DOT)), '>' => Some((true, KEY_DOT)),
        '/' => Some((false, KEY_SLASH)), '?' => Some((true, KEY_SLASH)),
        '`' => Some((false, KEY_GRAVE)), '~' => Some((true, KEY_GRAVE)),
        _ => None,
    }
}

fn tap_evdev_key(dev: &mut VirtualDevice, code: u16, hold_ms: u64) -> bool {
    if dev.press(code).is_err() {
        return false;
    }
    thread::sleep(Duration::from_millis(hold_ms));
    dev.release(code).is_ok()
}

/// Types an ASCII string character-by-character with Wine/DirectInput-safe Shift cadence so
/// mixed-case commands like `r_DisplayInfo 2` never drop underscores or capitals in Star Citizen.
fn type_ascii_string(dev: &mut VirtualDevice, text: &str) -> bool {
    for ch in text.chars() {
        let Some((needs_shift, code)) = char_to_evdev(ch) else {
            continue;
        };
        if needs_shift {
            if dev.press(KEY_LEFTSHIFT).is_err() {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
            if dev.press(code).is_err() {
                let _ = dev.release(KEY_LEFTSHIFT);
                return false;
            }
            thread::sleep(Duration::from_millis(16));
            if dev.release(code).is_err() {
                let _ = dev.release(KEY_LEFTSHIFT);
                return false;
            }
            thread::sleep(Duration::from_millis(8));
            if dev.release(KEY_LEFTSHIFT).is_err() {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        } else {
            if !tap_evdev_key(dev, code, 16) {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    true
}

/// Executes a `GroupEntryType::Text` step in one of three modes:
/// - `"console"`: presses `` ` `` (`KEY_GRAVE`), waits 130ms, types text, hits Enter, and optionally closes with `` ` ``.
/// - `"chat"`: presses Enter, waits 130ms, types text, hits Enter to send.
/// - `"raw"`: types text directly at the current cursor with no surrounding trigger keys.
fn type_text_step(dev: &mut VirtualDevice, text: &str, mode: &str, close_console: bool) -> bool {
    match mode {
        "console" => {
            if !tap_evdev_key(dev, KEY_GRAVE, 40) {
                return false;
            }
            thread::sleep(Duration::from_millis(130));
            if !type_ascii_string(dev, text) {
                return false;
            }
            thread::sleep(Duration::from_millis(40));
            if !tap_evdev_key(dev, KEY_ENTER, 40) {
                return false;
            }
            if close_console {
                thread::sleep(Duration::from_millis(90));
                if !tap_evdev_key(dev, KEY_GRAVE, 40) {
                    return false;
                }
            }
            true
        }
        "chat" => {
            if !tap_evdev_key(dev, KEY_ENTER, 40) {
                return false;
            }
            thread::sleep(Duration::from_millis(130));
            if !type_ascii_string(dev, text) {
                return false;
            }
            thread::sleep(Duration::from_millis(40));
            tap_evdev_key(dev, KEY_ENTER, 40)
        }
        _ => type_ascii_string(dev, text),
    }
}

/// Presses every key in a combo down WITHOUT releasing them yet, returning `(held_scancodes, ok)`.
///
/// FOR HUMANS:
/// Used by **Hold (Live)** (holds the key while your finger is on the Stream Deck button)
/// and **Timed Hold** (holds the key for e.g. 1.5s for Exit Seat / Quantum Jump) without
/// freezing your other buttons during the hold!
fn press_sequence_down(device: &mut VirtualDevice, sequence: &str, hold_key: &str) -> (Vec<u16>, bool) {
    if sequence.is_empty() {
        log_event("BACKEND", "SIM", "WARN", &format!("uinput HOLD DOWN skipped ({}): empty sequence.", hold_key));
        return (Vec::new(), true);
    }
    let mut pressed_keys = Vec::new();
    let mut unmapped_tokens = Vec::new();
    let mut non_key_actions = 0usize;
    let mut write_ok = true;
    let parts = split_key_sequence(sequence);

    for (i, part) in parts.iter().enumerate() {
        if let Some(action) = map_label_to_info(part) {
            match action {
                InputAction::Key(code) => {
                    if device.press(code).is_err() {
                        write_ok = false;
                    } else {
                        pressed_keys.push(code);
                    }
                }
                InputAction::Scroll(y) => {
                    if !pressed_keys.is_empty() {
                        // Give Star Citizen at least 1 full frame (~35ms at 30 FPS) to register
                        // held modifiers like `LAlt` before emitting the scroll tick.
                        let _ = device.synchronize();
                        thread::sleep(Duration::from_millis(20));
                    }
                    if device.scroll_y(y).is_err() {
                        write_ok = false;
                    } else {
                        non_key_actions += 1;
                    }
                }
                InputAction::MouseMove(x, y) => {
                    if device.move_mouse(x, y).is_err() {
                        write_ok = false;
                    } else {
                        non_key_actions += 1;
                    }
                }
            }
            if i < parts.len() - 1 {
                thread::sleep(Duration::from_millis(15));
            }
        } else {
            unmapped_tokens.push(part.clone());
        }
    }
    if device.synchronize().is_err() {
        write_ok = false;
    }

    if !unmapped_tokens.is_empty() {
        log_event(
            "BACKEND",
            "SIM",
            "WARN",
            &format!(
                "uinput HOLD DOWN hold_key='{}' sequence='{}' held={} mouse_actions={} UNMAPPED={:?}",
                hold_key, sequence, pressed_keys.len(), non_key_actions, unmapped_tokens
            ),
        );
    } else if write_ok {
        log_event(
            "BACKEND",
            "SIM",
            "INFO",
            &format!(
                "uinput HOLD DOWN hold_key='{}' sequence='{}' (held={} key(s), mouse_actions={})",
                hold_key, sequence, pressed_keys.len(), non_key_actions
            ),
        );
    }
    (pressed_keys, write_ok)
}

/// Releases a vector of held evdev scancodes in reverse order (primary key first, modifiers last).
fn release_scancodes(device: &mut VirtualDevice, pressed_keys: Vec<u16>) -> bool {
    let mut ok = true;
    for code in pressed_keys.into_iter().rev() {
        if device.release(code).is_err() {
            ok = false;
        }
        thread::sleep(Duration::from_millis(5));
    }
    if device.synchronize().is_err() {
        ok = false;
    }
    ok
}

/// Presses every key in a combo (e.g. `"LAlt+n"` -> hold `LAlt`, wait 15ms, press `n`, hold 50ms,
/// then release `n`, wait 5ms, release `LAlt`) so games see a clean human-like chord.
/// Returns `false` if `/dev/uinput` reported a write error (triggering auto-recovery).
pub fn simulate_sequence(device: &mut VirtualDevice, sequence: &str) -> bool {
    simulate_sequence_with_hold(device, sequence, 50)
}

/// Same as `simulate_sequence()`, with a configurable `hold_ms` duration between press and release.
pub fn simulate_sequence_with_hold(device: &mut VirtualDevice, sequence: &str, hold_ms: u64) -> bool {
    if sequence.is_empty() {
        log_event("BACKEND", "SIM", "WARN", "simulate_sequence skipped: empty key sequence.");
        return true;
    }
    let mut pressed_keys = Vec::new();
    let mut unmapped_tokens = Vec::new();
    let mut non_key_actions = 0usize;
    let mut write_ok = true;
    let parts = split_key_sequence(sequence);

    // 1. Press all keys in order (modifiers first)
    for (i, part) in parts.iter().enumerate() {
        if let Some(action) = map_label_to_info(part) {
            match action {
                InputAction::Key(code) => {
                    if device.press(code).is_err() {
                        write_ok = false;
                    } else {
                        pressed_keys.push(code);
                    }
                }
                InputAction::Scroll(y) => {
                    if !pressed_keys.is_empty() {
                        // Give Star Citizen at least 1 full frame (~35ms at 30 FPS) to register
                        // held modifiers like `LAlt` before emitting the scroll tick.
                        let _ = device.synchronize();
                        thread::sleep(Duration::from_millis(20));
                    }
                    if device.scroll_y(y).is_err() {
                        write_ok = false;
                    } else {
                        non_key_actions += 1;
                    }
                }
                InputAction::MouseMove(x, y) => {
                    if device.move_mouse(x, y).is_err() {
                        write_ok = false;
                    } else {
                        non_key_actions += 1;
                    }
                }
            }
            if i < parts.len() - 1 {
                thread::sleep(Duration::from_millis(15));
            }
        } else {
            unmapped_tokens.push(part.clone());
        }
    }
    if device.synchronize().is_err() {
        write_ok = false;
    }
    thread::sleep(Duration::from_millis(hold_ms.clamp(20, 30_000)));

    let pressed_count = pressed_keys.len();
    // 2. Release held keys in reverse order (primary key first, modifiers last)
    if !release_scancodes(device, pressed_keys) {
        write_ok = false;
    }

    if !unmapped_tokens.is_empty() {
        log_event(
            "BACKEND",
            "SIM",
            "WARN",
            &format!(
                "uinput sequence='{}' pressed={} mouse_actions={} UNMAPPED={:?}",
                sequence, pressed_count, non_key_actions, unmapped_tokens
            ),
        );
    } else if write_ok {
        log_event(
            "BACKEND",
            "SIM",
            "INFO",
            &format!(
                "uinput fired sequence='{}' (keys={}, mouse_actions={})",
                sequence, pressed_count, non_key_actions
            ),
        );
    }
    write_ok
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
        // Mouse buttons, wheel (120 = 1 high-res wheel click), & axis nudges.
        // FOR FUTURE AIs: `mouse-keyboard-input`'s `move_mouse(dx, dy)` ALREADY negates `dy`
        // internally (`REL_Y = -dy`), so positive `dy` moves UP and negative `dy` moves DOWN!
        "mouse1" => Some(InputAction::Key(BTN_LEFT)),
        "mouse2" => Some(InputAction::Key(BTN_RIGHT)),
        "mouse3" => Some(InputAction::Key(BTN_MIDDLE)),
        "mouse4" => Some(InputAction::Key(BTN_SIDE)),
        "mouse5" => Some(InputAction::Key(BTN_EXTRA)),
        "scroll up" => Some(InputAction::Scroll(120)),
        "scroll down" => Some(InputAction::Scroll(-120)),
        "mousex_right" => Some(InputAction::MouseMove(100, 0)),
        "mousex_left" => Some(InputAction::MouseMove(-100, 0)),
        "mousey_up" => Some(InputAction::MouseMove(0, 100)),
        "mousey_down" => Some(InputAction::MouseMove(0, -100)),
        // Function row F1-F24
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
        "f13" => Some(InputAction::Key(KEY_F13)),
        "f14" => Some(InputAction::Key(KEY_F14)),
        "f15" => Some(InputAction::Key(KEY_F15)),
        "f16" => Some(InputAction::Key(KEY_F16)),
        "f17" => Some(InputAction::Key(KEY_F17)),
        "f18" => Some(InputAction::Key(KEY_F18)),
        "f19" => Some(InputAction::Key(KEY_F19)),
        "f20" => Some(InputAction::Key(KEY_F20)),
        "f21" => Some(InputAction::Key(KEY_F21)),
        "f22" => Some(InputAction::Key(KEY_F22)),
        "f23" => Some(InputAction::Key(KEY_F23)),
        "f24" => Some(InputAction::Key(KEY_F24)),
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
        "`" | "tilde" => Some(InputAction::Key(KEY_GRAVE)),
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
        "n=" => Some(InputAction::Key(KEY_KPEQUAL)),
        "nent" => Some(InputAction::Key(KEY_KPENTER)),
        "num" | "numlock" => Some(InputAction::Key(KEY_NUMLOCK)),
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
        "caps" | "capslock" => Some(InputAction::Key(KEY_CAPSLOCK)),
        "pse" => Some(InputAction::Key(KEY_PAUSE)),
        "win" | "lwin" => Some(InputAction::Key(KEY_LEFTMETA)),
        "rwin" => Some(InputAction::Key(KEY_RIGHTMETA)),
        "ctx" | "apps" | "menu" => Some(InputAction::Key(KEY_COMPOSE)),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_split_key_sequence_preserves_numpad_plus() {
        assert_eq!(split_key_sequence("n+"), vec!["n+"]);
        assert_eq!(split_key_sequence("LAlt+n+"), vec!["LAlt", "n+"]);
        assert_eq!(split_key_sequence("LShift+LCtrl+n+"), vec!["LShift", "LCtrl", "n+"]);
        assert_eq!(split_key_sequence("n++LAlt"), vec!["n+", "LAlt"]);
        assert_eq!(split_key_sequence("LAlt+Scroll Up"), vec!["LAlt", "Scroll Up"]);
        assert_eq!(split_key_sequence("Mouse1+Mouse2"), vec!["Mouse1", "Mouse2"]);
    }

    #[test]
    fn test_map_label_to_info_mouse_y_and_extended_keys() {
        // mouse-keyboard-input negates `dy` internally, so MouseY_Up MUST be +100 and MouseY_Down -100!
        assert!(matches!(map_label_to_info("MouseY_Up"), Some(InputAction::MouseMove(0, 100))));
        assert!(matches!(map_label_to_info("MouseY_Down"), Some(InputAction::MouseMove(0, -100))));
        assert!(matches!(map_label_to_info("Mouse4"), Some(InputAction::Key(BTN_SIDE))));
        assert!(matches!(map_label_to_info("Mouse5"), Some(InputAction::Key(BTN_EXTRA))));
        assert!(matches!(map_label_to_info("LWin"), Some(InputAction::Key(KEY_LEFTMETA))));
        assert!(matches!(map_label_to_info("RWin"), Some(InputAction::Key(KEY_RIGHTMETA))));
        assert!(matches!(map_label_to_info("NumLock"), Some(InputAction::Key(KEY_NUMLOCK))));
        assert!(matches!(map_label_to_info("Menu"), Some(InputAction::Key(KEY_COMPOSE))));
        assert!(matches!(map_label_to_info("Tilde"), Some(InputAction::Key(KEY_GRAVE))));
        assert!(matches!(map_label_to_info("n="), Some(InputAction::Key(KEY_KPEQUAL))));
        assert!(matches!(map_label_to_info("n+"), Some(InputAction::Key(KEY_KPPLUS))));
        for n in 13..=24 {
            let lbl = format!("F{}", n);
            assert!(map_label_to_info(&lbl).is_some(), "Expected {} to map", lbl);
        }
    }
}
