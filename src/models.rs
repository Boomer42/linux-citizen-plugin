//! =========================================================================================
//! src/models.rs — DATA BLUEPRINTS (SETTINGS & WORKER JOBS)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! Whenever you configure a button or dial in OpenDeck (like picking a keybind, setting a
//! custom icon, or choosing a macro delay), OpenDeck saves those choices as JSON text.
//! This file defines the exact "forms" (structs) that describe what each button remembers,
//! plus the small "job tickets" we pass to the virtual keyboard thread when you press a key.
//!
//! FOR FUTURE AIs:
//! - Always annotate new fields with `#[serde(default)]` so older saved OpenDeck profiles
//!   deserialize cleanly without dropping settings or crashing on missing keys.
//! - Every action settings struct carries `identifier` (e.g. `CZB-00`), `instance_id`
//!   (OpenDeck hardware slot UUID), and `img_default` / `img_pressed` / `img_toggle` (base64
//!   data URIs managed by `Settings_Manager.js`).

use serde::{Deserialize, Serialize};

fn default_true() -> bool { true }
fn default_poll_rate() -> u64 { 30 }
fn default_poll_unit() -> String { "s".into() }

/// Saved settings for a "Custom Key Bind" button (user-recorded key sequence via virtual keyboard).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CustomKeySettings {
    /// Key combo string such as `"LAlt+n1"` or `"LShift+w"`.
    pub key: String,
    /// Human-friendly sequential slot label like `"CKB-00"`.
    pub identifier: String,
    /// Unique OpenDeck hardware instance UUID.
    #[serde(default)]
    pub instance_id: String,
    /// Optional base64 PNG override shown when idle.
    #[serde(default)]
    pub img_default: String,
    /// Optional base64 PNG override shown while button is held down.
    #[serde(default)]
    pub img_pressed: String,
    /// Optional base64 PNG override toggled on/off on every release.
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for a "Citizen Key Bind" button (auto-synced with Star Citizen's actionmaps.xml).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct CitizenKeySettings {
    /// Official Star Citizen internal XML action ID (e.g. `"v_flightready"`, `"v_toggle_all_doors"`).
    #[serde(rename = "action_id")]
    pub action_id: String,
    /// Human-friendly sequential slot label like `"CZB-00"`.
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Whether a single step inside a macro group uses a manual key combo or a synced SC action ID.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "lowercase")]
pub enum GroupEntryType { Custom, Citizen }
impl Default for GroupEntryType { fn default() -> Self { GroupEntryType::Custom } }

/// One individual step inside a "Custom Group Bind" macro sequence.
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GroupEntry {
    /// Tells the macro runner whether to read `key` (Custom) or look up `action_id` (Citizen).
    #[serde(default)]
    pub entry_type: GroupEntryType,
    /// Manual key combo used when `entry_type == Custom`.
    pub key: String,
    /// Star Citizen internal action ID used when `entry_type == Citizen`.
    pub action_id: String,
    /// Wait duration BEFORE firing this step (in milliseconds or seconds depending on `delay_unit`).
    pub delay: f64,
    /// Unit for `delay`: `"ms"` or `"s"`.
    #[serde(default)]
    pub delay_unit: String,
}

/// Saved settings for a "Custom Group Bind" button (ordered list of macro steps).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GroupSettings {
    pub entries: Vec<GroupEntry>,
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for the "Force Kill Game" emergency terminator button (`FKG-##`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct TaskKillSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for a "Live Statistics" telemetry button (`STA-##`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct StatisticsSettings {
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    /// Which metric renders onto the physical key SVG (`"CPU"`, `"AllRAM"`, `"ServerPing"`, `"None"`, etc.).
    #[serde(default)]
    pub display_stat: String,
    /// User's drag-and-drop card order inside the Property Inspector grid.
    #[serde(default)]
    pub layout_order: Vec<String>,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for an "App Volume Control" encoder dial (`AVC-##`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct AppVolumeSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    /// Target PipeWire/PulseAudio app or device name (e.g. `"Discord / Voice"`, `"(Device) ..."`).
    #[serde(default)]
    pub application_name: String,
    /// Last known volume percentage (`0.0` to `100.0`).
    #[serde(default)]
    pub default_volume: f32,
    /// Whether to draw the app name banner across the top of the dial screen.
    #[serde(default = "default_true")]
    pub show_title: bool,
    /// Whether to draw the cyan volume percentage across the bottom of the dial screen.
    #[serde(default = "default_true")]
    pub show_vol: bool,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for a "Scroll Wheel Dial" encoder (`SWD-##`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct ScrollWheelSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    /// Multiplier for mouse wheel notches per dial tick (1x to 10x).
    #[serde(default)]
    pub sensitivity: i32,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Saved settings for a "Start Star Citizen" launcher button (`STR-##`).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct StartGameSettings {
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub instance_id: String,
    #[serde(default)]
    pub img_default: String,
    #[serde(default)]
    pub img_pressed: String,
    #[serde(default)]
    pub img_toggle: String,
}

/// Plugin-wide Global Settings shared across every button and dial (Settings -> Global tab).
#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct GlobalSettings {
    /// Direct path to Star Citizen's `actionmaps.xml` (accepts both snake_case and camelCase).
    #[serde(alias = "actionmapsPath", default)]
    pub actionmaps_path: String,
    /// Star Citizen Wine prefix / install root selected via the folder picker.
    #[serde(alias = "scRoot", default)]
    pub sc_root: String,
    /// How often the background watcher checks `actionmaps.xml` for edits.
    #[serde(default = "default_poll_rate")]
    pub poll_rate: u64,
    /// Unit for `poll_rate`: `"s"` (seconds) or `"m"` (minutes).
    #[serde(default = "default_poll_unit")]
    pub poll_unit: String,
}

/// One low-level hardware event sent to Linux's `/dev/uinput` virtual device.
#[derive(Debug, Clone)]
pub enum InputAction {
    /// A Linux evdev key or mouse button scancode (e.g. `KEY_KP1`, `BTN_LEFT`).
    Key(u16),
    /// Vertical high-resolution mouse scroll delta (120 = one notch up, -120 = one notch down).
    Scroll(i32),
    /// Relative mouse cursor movement in pixels `(dx, dy)`.
    MouseMove(i32, i32),
}

/// Job tickets sent from async OpenDeck action handlers to the dedicated `InputWorker` thread.
#[derive(Debug)]
pub enum WorkJob {
    /// Press and release one key combo string (e.g. `"LAlt+r"`).
    Single(String),
    /// Run a multi-step delayed macro list in order.
    Sequence(Vec<GroupEntry>),
    /// Fire a raw low-level input action immediately (used by Scroll Wheel Dial).
    RawAction(InputAction),
}
