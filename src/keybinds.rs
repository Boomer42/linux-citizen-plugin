//! =========================================================================================
//! src/keybinds.rs — STAR CITIZEN KEYBIND TRANSLATOR & FILE PARSERS
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! Star Citizen speaks its own slightly weird language for keys (for example, it calls Numpad 5
//! `np_5`, Left Alt `lalt`, and sometimes writes combos backwards like `f6+lalt`).
//! This file acts as our translator:
//!   1. It reads `Star_Citizen_Default_Keybinds.md` so the plugin knows every default SC keybind.
//!   2. It reads your personal `actionmaps.xml` so any keybind you customize in-game overrides
//!      the default automatically.
//!   3. It cleans up key names so BOTH our visual Key Map tab AND the Linux keyboard simulator
//!      understand every key—including tricky ones like Numpad Plus (`n+`).
//!
//! FOR FUTURE AIs:
//! - CRITICAL INVARIANT #1 (`n+` collision): Never use naive `.split('+')` on key sequences!
//!   Always use `split_key_sequence()` so `n+` / `LAlt+n+` (Numpad Plus) is NOT split into
//!   `["n", ""]` (which would mistakenly press the letter `N`!).
//! - CRITICAL INVARIANT #2 (modifier ordering): CIG's XML sometimes places modifiers after the
//!   main key (`f6+lalt`, `u+lshift`). `convert_sc_input()` MUST output modifiers first so
//!   `input::simulate_sequence()` holds the modifier down before pressing the primary key.
//! - Keep `Star_Citizen_Default_Keybinds.md` and `Input_HTML/SC_Actions_Data.js` synchronized
//!   1-to-1 against Star Citizen's real `Data/Libs/Config/defaultProfile.xml` internal IDs.

use crate::paths::{get_plugin_dir, log_to_file};
use dashmap::DashMap;
use std::io::{BufRead, BufReader};

/// Splits a `+`-separated key combo (like `"LAlt+n+"`) into individual key tokens while keeping
/// Numpad Plus (`"n+"` or `"num+"`) together as a single token instead of breaking on its `+`.
pub fn split_key_sequence(seq: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = seq.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '+' {
            let lower = cur.trim().to_lowercase();
            // If we just saw "n" or "num" and this '+' is either the end of the string or
            // immediately followed by another '+' delimiter (e.g. "n++LAlt"), keep '+' attached.
            if (lower == "n" || lower == "num") && (i + 1 == chars.len() || chars[i + 1] == '+') {
                cur.push('+');
                out.push(cur.trim().to_string());
                cur.clear();
                if i + 1 < chars.len() && chars[i + 1] == '+' {
                    i += 1; // Consume the separator '+' between "n+" and the next key
                }
            } else {
                let tok = cur.trim().to_string();
                if !tok.is_empty() {
                    out.push(tok);
                }
                cur.clear();
            }
        } else {
            cur.push(chars[i]);
        }
        i += 1;
    }
    let tok = cur.trim().to_string();
    if !tok.is_empty() {
        out.push(tok);
    }
    out
}

/// Converts a raw Star Citizen XML/Markdown keybind (e.g. `"f6+lalt"`, `"np_5"`, `"mwheel_up"`)
/// into the clean standard format used across our plugin (`"LAlt+F6"`, `"n5"`, `"Scroll Up"`).
/// Modifiers (`LCtrl`, `LAlt`, `LShift`, etc.) are always placed first.
pub fn convert_sc_input(input: &str) -> String {
    let mut modifiers = Vec::new();
    let mut keys = Vec::new();
    for p in split_key_sequence(input) {
        let clean = p.trim().to_lowercase();
        if clean.is_empty() || clean == "none" {
            continue;
        }
        let mapped = match clean.as_str() {
            // Pull modifiers aside so they always get pressed BEFORE the primary key
            "lalt" => { modifiers.push("LAlt".to_string()); continue; }
            "ralt" => { modifiers.push("RAlt".to_string()); continue; }
            "lctrl" => { modifiers.push("LCtrl".to_string()); continue; }
            "rctrl" => { modifiers.push("RCtrl".to_string()); continue; }
            "lshift" => { modifiers.push("LShift".to_string()); continue; }
            "rshift" => { modifiers.push("RShift".to_string()); continue; }
            // Standard control & punctuation keys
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
            // Arrow & navigation cluster (names match KeyMap.html data-key & input.rs)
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
            // Mouse buttons & scroll wheel
            "mouse1" => "Mouse1".to_string(),
            "mouse2" => "Mouse2".to_string(),
            "mouse3" => "Mouse3".to_string(),
            "mwheel_up" | "scroll up" => "Scroll Up".to_string(),
            "mwheel_down" | "scroll down" => "Scroll Down".to_string(),
            // True Numpad keys (prefixed with 'n' so input.rs sends Linux KEY_KP* scancodes)
            "np_add" | "num+" => "n+".to_string(),
            "np_subtract" | "num-" => "n-".to_string(),
            "np_multiply" | "num*" => "n*".to_string(),
            "np_divide" | "num/" => "n/".to_string(),
            "np_period" | "num." => "n.".to_string(),
            "np_enter" | "nent" => "nent".to_string(),
            s if s.starts_with("np_") && s.len() > 3 => format!("n{}", &s[3..]),
            s if s.starts_with("np") && s.len() > 2 => format!("n{}", &s[2..]),
            s if s.starts_with("num")
                && s.len() == 4
                && s[3..].chars().all(|c| c.is_ascii_digit()) =>
            {
                format!("n{}", &s[3..])
            }
            // Function keys F1..F12
            s if s.starts_with('f')
                && s.len() >= 2
                && s[1..].chars().all(|c| c.is_ascii_digit()) =>
            {
                s.to_uppercase()
            }
            other => other.to_string(),
        };
        keys.push(mapped);
    }
    modifiers.extend(keys);
    modifiers.join("+")
}

/// Reads Star Citizen's custom `actionmaps.xml` line by line and extracts any keyboard rebinds
/// the player has customized in-game (`action_id -> normalized key combo`).
pub fn parse_actionmaps(path: &str) -> DashMap<String, String> {
    let map = DashMap::new();
    if path.is_empty() {
        return map;
    }
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(_) => return map,
    };
    let reader = BufReader::new(file);
    let mut current_action: Option<String> = None;

    for line in reader.lines().map_while(Result::ok) {
        let l = line.trim();

        // 1. Found the start of a custom action block: `<action name="v_flightready">`
        if let Some(start) = l.find("<action name=\"") {
            let rest = &l[start + 14..];
            if let Some(end) = rest.find('\"') {
                let action_name = rest[..end].to_string();
                // Mark as empty first so if the player unbound a default key in-game, we honor that.
                map.insert(action_name.clone(), String::new());
                current_action = Some(action_name);
            }
        }

        // 2. Inside an action block, look for its keyboard rebind line.
        if let Some(action_name) = &current_action {
            if l.contains("device=\"keyboard\"") {
                if let Some(start) = l.find("input=\"") {
                    let rest = &l[start + 7..];
                    if let Some(end) = rest.find('\"') {
                        let converted = convert_sc_input(&rest[..end]);
                        map.insert(action_name.clone(), converted);
                        current_action = None;
                    }
                }
            }
        }

        // 3. End of action block.
        if l.contains("</action>") {
            current_action = None;
        }
    }
    map
}

/// Reads `Star_Citizen_Default_Keybinds.md` next to the plugin binary and loads every default
/// Star Citizen keybind into memory. Users can edit this Markdown file directly in any text
/// editor to add new binds without recompiling the plugin.
pub fn get_sc_defaults() -> DashMap<String, String> {
    let m = DashMap::new();
    let md_path = get_plugin_dir().join("Star_Citizen_Default_Keybinds.md");

    if let Ok(content) = std::fs::read_to_string(&md_path) {
        for line in content.lines() {
            // Markdown table rows look like: `| Action Name | `ralt+r` | `v_flightready` |`
            let parts: Vec<&str> = line.split('|').collect();
            if parts.len() >= 4 {
                let key = parts[2].trim().replace('`', "");
                let internal_id = parts[3].trim().replace('`', "");
                // Skip header rows and Markdown alignment dividers like `---` or `:---`.
                let is_separator = internal_id.trim_matches(|c| c == '-' || c == ':').is_empty();
                if !internal_id.is_empty() && internal_id != "Internal ID" && !is_separator {
                    let mapped_key = convert_sc_input(&key);
                    // Only store non-empty keys; unbound (`none`) actions stay absent so the UI shows NONE.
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
