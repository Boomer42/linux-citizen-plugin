# Linux Citizen Plugin - Recovery Journal

## [2026-04-30] Initial Setup & Requirements Review
- Received requirements for OpenDeck plugin development.
- Verified `kdialog` installation.
- Reviewed codebase structure and existing settings menu implementation.
- Acknowledged logging, documentation, and safety mandates.
- Identified version inconsistencies (manifest.json 1.1.4 vs About.html 1.1.7).
- Planned version update to 1.1.8 in `About.html`.

## [2026-04-30] v1.1.4 - Clean Slate Restoration (Stability Fix)
- Problem: OpenDeck crashed silently due to manifest inconsistencies and missing files (AppVolumeControl.html).
- Action: Performed a full purge of the active plugin directory.
- Fix: Synchronized version to 1.1.4 across manifest.json and About.html.
- Fix: Created missing AppVolumeControl.html in source and synced.
- Result: OpenDeck and linux_citizen_plugin are both running stably.

## [2026-04-30] v1.1.4 - Surgical Fix: Missing Logs & Keybinds
- Problem: The UI wasn't populating the KeyMap or DebugLog tabs.
- Fix: Hardcoded the absolute path to `/home/rainier/.config/opendeck/plugins/com.linuxcitizen.starcitizen.sdPlugin/plugin.log` in `src/main.rs` to fix `requestLogs` returning empty.
- Fix: Added `requestAllResolvedBinds` message forwarding to `Settings_Manager.js` so the KeyMap tab successfully fetches bind info from Rust.
- Result: Logs are properly read and default Keybinds correctly populate the UI.

## [2026-04-30] v1.1.5 - Version Bump
- Bumped version to 1.1.5 in `manifest.json` and `About.html`.
- Synced changes to active plugin directory and restarted OpenDeck.

## [2026-05-03] v1.2.0 - Comprehensive Defaults & Instant UI Sync
- Problem: `Citizen_Key.js` used a hardcoded subset of keys instead of a comprehensive list. Settings changes weren't syncing immediately to the Local tab.
- Action: Replaced `SC_Actions_Data.js` with an exhaustive action list featuring 130+ binds, mirroring `Star_Citizen_Default_Keybinds.md`.
- Fix: Updated `Citizen_Key.js` to immediately update `SettingsManager` upon setting or clearing binds, instantly syncing the local UI.
- Fix: Wrote Rust-side script to inject all 130+ binds into `get_sc_defaults()` to ensure "NONE" fallbacks are properly mapped.
- Fix: Updated `Settings_Manager.js` to explicitly broadcast all raw UI events (Global Logs, Permissions, Dependencies) to child iframes instead of trapping them in local caches. Added CSS UI enhancements for Categories and Unbound keys.
- Result: Version 1.2.0 implemented. Full action coverage for 3.23 UI is now present in dropdowns, and UI stays instantly responsive to changes.

## [2026-05-04] v1.2.1 - UX Polish, Diagnostics, & Reduced Scanning
- Action: Added a red hue and italicized styling for "NONE" tags to visually differentiate unbound keys.
- Action: Refactored `KeyMap.html` to inject a case-insensitive logical mapping layer and an explicit CSS Grid `mouse-diagram` to accurately map 12 unique mouse triggers (M1-3, SU/SD, X/Y axes) which previously did not render.
- Fix: Reduced bloat in `plugin.log` by ensuring `Permissions` and `Dependencies` components only scan the host OS when manually triggered or when OpenDeck loads, rather than executing in a rapid continuous loop.
- Fix: Optimized the Rust `[WATCHER]` polling logic. The background daemon now strictly diffs the `actionmaps.xml` on an interval. It remains completely silent and skips UI rebroadcasting if no keybinds have changed, eliminating log spam and UI flickering. If a change is found, it explicitly logs which keys changed and the file path they were pulled from.
- Fix: `Dependencies.html` and `Permissions.html` now correctly filter out irrelevant cross-system logs and display clean `<div class="toast">` notifications based on explicitly evaluated changes from the Rust backend.
- Action: Relocated "Delete Log File" button and "Log Size" metric to a dedicated flex-box footer on the bottom-right of the `DebugLog` UI.
- Action: Added smart UI logic to `DebugLog.html`. If `plugin.log` exceeds 1024 MB (1GB), the metric converts to GB, flashes red with a pulsing animation, and triggers an unmissable alert dialog recommending deletion.
- Fix: `perform_scan` in Rust modified to capture standard output of terminal dependency checks, passing accurate context directly to UI for debugging.
- Fix: Modified Rust backend and `Dependencies.html` / `Permissions.html` to fully separate global system scans from individual item refreshes. Individual item refreshes now correctly retrieve their specific `found` boolean state and terminal output without triggering an unnecessary full scan, and instantly pop up an accurate pass/fail toast.
- Fix: `Settings_Manager.js` updated to properly cache and propagate the `size` property of `sendLogsToUI` payloads instead of stripping it.

## [2026-05-30] v1.1 - Final Architecture Pass, Dynamic Root & Bug Fixes
- **Dynamic SC Root Setup:** Removed hardcoded game paths. Global settings tab now uses a system folder picker allowing users to select their Star Citizen install root.
- **Smart Path Discovery:** Backend automatically walks upward/downward from the selected folder to find `drive_c`, automatically verifying `RSI Launcher.exe`.
- **UI Persistence:** Fixed bug where OpenDeck would forget paths. Re-wired `Settings_Manager.js` to trigger OpenDeck's native `setGlobalSettings` so values persist correctly.
- **Live Launch Sync:** `Start_Game.js` dynamically pulls the chosen install root and updates its visually copied command to accurately launch Wine.
- **Dynamic Stats:** Stripped hardcoded PC specs (e.g., 24 threads / 32GB RAM). Plugin now natively polls `/proc/meminfo` and `nproc` to dynamically calculate CPU/RAM utilization.
- **Server Ping Repair:** Fixed off-by-one column parsing in `ss` output (column 6 instead of 5) and implemented IPv6 bracket stripping, successfully restoring live Server Ping metrics.
- **FPS Log Telemetry Disabled:** Disabled `Game.log` FPS scraping, as SC 3.23 no longer writes live FPS to this file via `r_DisplayInfo`. Removed "Show: FPS" option from the UI.
- **Markdown Keybind Integration:** Converted backend to dynamically parse `Star_Citizen_Default_Keybinds.md` on startup instead of using hardcoded mappings. Users can now simply edit the markdown table to set new defaults. Missing action keys (Interact, Tractor beam distance, Emotes, EVA) were populated.
- **CSS & UI Polish:** Fixed regex issue erasing 'N' standalone keys (e.g., Landing Gear). Implemented `clamp` font sizing and CSS `text-overflow: ellipsis` to cleanly handle word-wrapping in the Live Statistics boxes. Re-themed the App Volume physical dial text to Star Citizen Blue (`#00f0ff`).
- **Version Normalization:** Completed development and set final plugin baseline version back to `v1.1 (Stable Release)`.

## [2026-12-15] v1.1.1 - Portability, Hardcode Removal & Cleanup
- **Dynamic Paths:** Replaced all hardcoded `/home/rainier/...` log/cache paths with runtime `current_exe()` / XDG `dirs::config_dir()` resolution (`get_plugin_dir`, `get_log_path`, `get_opendeck_config_dir`).
- **Portable Launcher & Auto-Detect:** Removed hardcoded `/mnt/mydrive/star-citizen/...` and `lug-wine-tkg-git-11.5-1` fallbacks from Rust and `Start_Game.html/js`; `StartGameAction` now searches `<root>/runners` and `<parent>/runners` and falls back to `wine` in `PATH`, syncing the resolved command to the UI.
- **Generic System Labels & Distro Detection:** Updated `detect_linux_distro()` to read `PRETTY_NAME` from `/etc/os-release`, replaced `"2TB IO"` labels with generic `"SYS IO"` / `"System Disk IO"`, and replaced `Tela-circle-black` icon paths with standard XDG icon paths.
- **Bug Fixes:** Fixed `ScrollWheelAction` missing `send_to_plugin` and `ScrollWheelDial.html` settings/icon preservation; fixed markdown separator row (`:---`) leaking into `get_sc_defaults()`; fixed `Local.html` checking `CB-` instead of `CZB-`; gave `StartGameAction` its own ID map; silenced idle `[WATCHER]` tick spam.
- **Cleanup:** Restored `.gitignore`; removed unused crates (`enigo`, `nix`, `signal-hook-registry`, `futures-util`) and dead functions; deleted orphaned `Global_Settings.*` and unused icons; slimmed live OpenDeck plugin install to runtime files only.

## [2026-12-15] v1.1.2 - Official Star Citizen 4.10 / 5.0 Keybind Catalog Sync
- **Audit Discovery:** Extracted `Data/Libs/Config/defaultProfile.xml` and `Data/Localization/english/global.ini` from the installed Star Citizen Alpha 4.10.201 client and found 109 of the previous 157 internal action IDs were outdated/mismatched vs. CIG's real XML names.
- **1-to-1 Keybind Sync:** Rebuilt `Star_Citizen_Default_Keybinds.md` and `Input_HTML/SC_Actions_Data.js` with all 667 unique keyboard/mouse UI-bindable actions across 36 categories (319 default-bound, 348 optional/unbound), including Engineering/Power assignments (`v_engineering_assignment_*`), Experimental VR (`hmd_toggle`, `hmd_recenter`, `hmd_theater_mode_toggle`, `hmd_lens_display_toggle`), Weapon Presets, Coolers, MFDs, Salvage, Jump Drive, Turrets, Lights, and Camera Director.
- **XML Token & Modifier Normalization:** Updated `convert_sc_input()` and `get_sc_defaults()` in `src/main.rs` to handle Star Citizen's real XML tokens (`np_*`, `mwheel_up/down`, `lbracket/rbracket`, `equals`, `period`, `home/pgup/pgdn/pause`), skip `none` defaults cleanly, keep arrow names compatible with `uinput` and `KeyMap.html`, and sort modifiers ahead of primary keys (e.g. `f6+lalt` -> `LAlt+F6`, `u+lshift` -> `LShift+u`).

## [2026-12-15] v1.1.3 - Numpad Plus (`n+`) Delimiter Collision Fix
- **Root Cause:** Splitting keybind combos on `+` broke `n+` / `LAlt+n+` (Numpad Plus) into `["n", ""]`, misrouting `foip_pushtotalk`, `foip_pushtotalk_proximity`, and `view_fov_in` to `N` instead of `KEY_KPPLUS` on both the Key Map UI and `uinput` backend.
- **Fix:** Added `split_key_sequence()` in `src/main.rs` (`convert_sc_input` and `simulate_sequence`) and matching `n+`-safe splitting in `Input_HTML/tabs/KeyMap.html`, `Input_HTML/Custom_Key.js`, and `Input_HTML/Custom_Group.js`, plus aligned `KeyMap.html` Scroll Lock `data-key` to `Scr`.

## [2026-12-15] v1.1.4 - Icon Preservation on Save/Clear & UI Cleanup
- **Icon Preservation Audit:** Fixed every action save/clear path that previously overwrote `img_default`, `img_pressed`, `img_toggle`, and `instance_id` by merging from live `SettingsManager.lastSettings` across `Citizen_Key.js`, `Custom_Key.js`, `Custom_Group.js`, `Statistics.js` (display stat + drag-sort layout order), `AppVolumeControl.html` (set/clear/toggles), `ScrollWheelDial.html`, and `Settings_Manager.js` (right-click clear handler).
- **UI & Event Cleanup:** Renamed copy-pasted `#kill-cmd` / `.kill-status-container` selectors in `Start_Game.html` and `Start_Game.js` to `#launch-cmd` / `.launch-status-container`; removed dead `syncDial` event sends/filter across `Settings_Manager.js`, `AppVolumeControl.html`, and `src/main.rs`.

## [2026-12-15] v1.1.5 - Distro-Aware Dependencies & Startup Scan Deduplication
- **Distro-Aware Install Commands:** Added `detect_install_commands()` in `src/main.rs` (`pacman`, `apt`, `dnf`, `zypper`) and included `install_cmds` in `perform_scan()`. `Input_HTML/tabs/Dependencies.html` now dynamically updates its copyable install commands for the host Linux distro and persists them in `sessionStorage`.
- **Startup Scan Deduplication:** Added a 5-second `cached_scan` (`PluginEngine::get_scan`) in `src/main.rs` and deferred `requestLogs` / `requestDependencyStatus` / `requestPermissionsStatus` in `Settings_Manager.js` until the Settings overlay opens, eliminating duplicate startup scan bursts and redundant iframe rescans in `Dependencies.html` and `Permissions.html`.

## [2026-12-15] v1.1.6 - Modular Rust Backend Refactor
- **Architecture Split:** Split the ~2,100-line `src/main.rs` monolith into focused modules with zero behavior changes: `models.rs` (settings & job types), `paths.rs` (dynamic paths, logging, distro/package-manager & Wine discovery), `keybinds.rs` (`actionmaps.xml`, default markdown loader, `n+`-safe token parsing), `input.rs` (`/dev/uinput` worker & scancode map), `stats.rs` (telemetry & SVG button rendering), `engine.rs` (`PluginEngine`, scan cache, `common_events`, shared icon helpers), `actions.rs` (all 8 actions + `GlobalHandler`), and a 53-line `main.rs`.
- **Boilerplate Deduplication:** Extracted `apply_action_icon()` and `handle_toggle_release()` in `src/engine.rs`, removing 6× copy-pasted icon/toggle blocks across actions.

## [2026-12-16] v1.1.7 - Plain-English Human & Future-AI Code Documentation
- **Comprehensive Comments:** Added structured `FOR HUMANS (NO CODING REQUIRED)` and `FOR FUTURE AIs` file headers and function doc comments across all 9 Rust modules (`main.rs`, `models.rs`, `paths.rs`, `keybinds.rs`, `input.rs`, `stats.rs`, `engine.rs`, `actions.rs`, `audio_control.rs`), capturing key invariants (`n+` splitting, modifier ordering, `KEY_KP*` scancodes, OpenDeck `set_image(None)` workaround, dynamic paths, and scan caching).

## [2026-12-16] v1.2.0 - Full Performance & Efficiency Pass
- **App Volume Dial Fast-Path:** Added RAM desktop icon caching (`APP_ICON_CACHE`), 2-second matched stream index caching (`cached_audio_apps`), direct-index `pactl` setters (`set_app_volume_by_index`, `toggle_app_mute_by_index`), and direct SVG rendering—cutting 6+ `pactl` spawns and repeated disk icon reads per dial tick down to 1.
- **Parallel Non-Blocking Telemetry:** Rebuilt `src/stats.rs` (`collect_live_stats_async`) to run `sensors`, `nvidia-smi`, `ping`, `pgrep`, `ps`, and `ss` concurrently via async `tokio::join!`, cached logical CPU thread count once via `OnceLock`, added a shared 1.5s `cached_stats` snapshot across all Statistics buttons, and deduplicated unchanged SVG button redraws (`last_stat_renders`).
- **RAM Icon Cache & Smart XML Watcher:** Cached bundled default PNG icons in RAM (`DEFAULT_ICON_CACHE` in `src/paths.rs`); added `actionmaps.xml` `modified()` timestamp check (`actionmaps_mtime`) so idle watcher ticks skip parsing; upgraded `parse_actionmaps()` in `src/keybinds.rs` to support modern Star Citizen 4.x/5.0 `<rebind input="kb1_..."/>` / `mo1_` entries without letting HOTAS/joystick rebinds wipe keyboard defaults.
- **Idle UI Timer Cleanup:** Broadcast `settingsVisibilityChanged` from `Settings_Manager.js` so `Global.html` pauses 3s activity polling when hidden, and removed `Local.html`'s redundant 1s `setInterval(renderUI)`.
- **Optimized Release Binary:** Enabled `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, and `strip = true` in `Cargo.toml` (keeping package version at `1.0.0`).

## [2026-12-16] v1.2.1 - Detailed UI vs. Backend Debug Telemetry
- **Structured Log Format (`[TIME] [LEVEL] [SOURCE] [CATEGORY] msg`):** Added `log_event()` in `src/paths.rs` so every event clearly identifies whether it originated from `[UI]` or `[BACKEND]` along with its category (`[KEY]`, `[DIAL]`, `[SIM]`, `[MACRO]`, `[ICON]`, `[SETTINGS]`, `[AUDIO]`, `[STATS]`, `[LAUNCH]`, `[KILL]`, `[FILE]`, `[SCAN]`, `[NAV]`).
- **Full Backend Telemetry:** Instrumented all 8 actions (`src/actions.rs`), `InputWorker` / `simulate_sequence()` (`src/input.rs`), and toggle icons (`src/engine.rs`) to log button presses/releases, debounces, unbound warnings, unmapped key tokens, dial deltas/volume transitions/missing streams, icon slot sizes, macro step counts, and setting updates.
- **Full UI Telemetry:** Re-enabled structured `SettingsManager.logToPlugin()` (`Settings_Manager.js`) and wired clean user-action logs across `Citizen_Key.js`, `Custom_Key.js`, `Custom_Group.js`, `Statistics.js`, `AppVolumeControl.html`, and `ScrollWheelDial.html` (setting/clearing binds, picking/clearing icons, toggling overlays, changing sliders, navigating settings tabs).
- **DebugLog Viewer Upgrade:** Updated `Input_HTML/tabs/DebugLog.html` with distinct purple `UI` vs. cyan `BACK` origin pills, color-coded category badges, UI/Backend + category filters, HTML escaping, LIVE-mode feedback-loop removal, and a fixed one-click clipboard copy report (`📋`).

## [2026-12-16] v1.2.2 - Auto-Live Debug Tab & 7-Day / 100MB Log Retention
- **Automatic Log Retention & Atomic Writes:** Added `LOG_LOCK` mutex serialization and `prune_log_file()` in `src/paths.rs` (run on startup in `PluginEngine::new()` and every 250 writes). Automatically enforces a hard cap of **7 days** or **100 MB** (whichever comes first, trimming to 90 MB tail on size cap) via atomic `plugin.log.tmp` -> `rename` replacement.
- **Auto-Live Debug Log Tab:** Broadcast `{ open, activeTab }` visibility from `Settings_Manager.js` (`broadcastVisibility()`) so `DebugLog.html` automatically enables LIVE polling (1.5s) whenever the Debug Log tab is active, pauses cleanly when switching tabs or closing Settings, skips identical DOM redraws, preserves scroll position while reading older entries, and shows the `Auto-cap: 7d / 100MB` footer.


### 2026-12-16 — v1.2.3 (Pilot Gameplay Upgrades: Press-and-Hold / Timed Hold, Channel Switcher & Search/Category Lock)
- **True Press-and-Hold & Timed Hold (`src/models.rs`, `src/input.rs`, `src/engine.rs`, `src/actions.rs`, `Citizen_Key.html/.js`, `Custom_Key.html/.js`):**
  - Added `hold_mode` (`"tap"`, `"hold"`, `"timed"`) and `hold_duration_ms` (default `1500` ms, clamped `50..=30000` ms) to `CitizenKeySettings` and `CustomKeySettings`.
  - Upgraded `InputWorker` with non-blocking `WorkJob::PressDown` / `WorkJob::ReleaseUp` tracking active scancodes per button (`held_keys: HashMap<String, (u64, Vec<u16>)>`) so holding a key in Live Hold or Timed Hold never blocks other buttons on the worker thread.
  - Added stuck-key protection: `key_up` and `will_disappear` unconditionally release any active Live Hold scancodes in reverse order, and monotonic generation tokens prevent an older Timed Hold timer from cancelling a newer press.
  - Added compact **Press Mode** strip (`Tap (50ms)`, `Hold (Live)`, `Timed Hold` + duration in seconds) to both Citizen Key Bind and Custom Key Bind UIs while preserving `SettingsManager.lastSettings` (icons & `instance_id`).
- **1-Click Star Citizen Channel Switcher (`src/paths.rs`, `src/models.rs`, `src/engine.rs`, `src/actions.rs`, `Input_HTML/tabs/Global.html`, `Input_HTML/Settings_Manager.js`):**
  - Added `detect_sc_channels()`, `build_channel_actionmaps_path()`, `infer_channel_from_path()`, and channel cache persistence (`linux_citizen_channel.txt`).
  - Added **SC Channel** dropdown in Settings -> Global (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`, plus any custom installed channel folder) showing live installation & XML readiness status; switching channels immediately re-links `actionmaps.xml`, resets `Game.log` nickname/mtime caches, reloads binds, and pushes fresh binds to the UI.
- **Citizen Key Bind UI Lock (`Input_HTML/Citizen_Key.js`, `Input_HTML/Custom_Key.css`):**
  - Pressing **Set Keybind** now disables, blurs, and visually greys out both `#action-search` and `#category-filter` (`.locked-control`) alongside the action list until the user clicks **Clear**.


### 2026-12-16 — v1.2.4 (Live Telemetry & Visual HUD Polish: Cross-Vendor GPU Metrics & Alert Colors)
- **NVIDIA, AMD & Intel GPU Load % + VRAM (`src/stats.rs`, `Input_HTML/Statistics.html`, `Input_HTML/Statistics.js`):**
  - Extended the existing `nvidia-smi` query to fetch `utilization.gpu` alongside temp and VRAM (zero extra subprocesses).
  - Added `read_sysfs_gpu_metrics()` to read `/sys/class/drm/card*/device/` (`mem_info_vram_used`, `mem_info_vram_total`, `gpu_busy_percent`, `hwmon/hwmon*/temp1_input`) for native zero-subprocess AMD & Intel GPU telemetry, preferring the card with the largest dedicated VRAM on hybrid iGPU + dGPU systems.
  - Added `GPULoad` (`Show: GPU Load`) as a Stream Deck button tile option and upgraded the GPU card in `Statistics.html` to `GPU ( Temp / Load )` so the 3×4 grid stays symmetrically balanced.
- **Thermal, Load, RAM/VRAM & Ping Alert Colors (`src/stats.rs`, `Input_HTML/Statistics.html`, `Input_HTML/Statistics.js`):**
  - Added centralized severity classification (`normal` Cyan `#00f0ff` -> `warn` Amber `#ffcc00` -> `crit` Red `#ff3c3c`) covering CPU/GPU/Sys temps, CPU/GPU load %, RAM/VRAM %, and Internet/SC Server ping.
  - Physical Stream Deck SVG tiles dynamically switch text color and render a crisp alert border frame when warning/critical thresholds trip (with color tracked in `last_stat_renders` deduplication keys), while `Statistics.html` cards mirror the exact same `.alert-warn` / `.alert-crit` styling live.


### 2026-12-16 — v1.2.5 (uinput Auto-Recovery, One-Click Support Bundle & Pure-Rust Log Tail)
- **`/dev/uinput` Auto-Recovery (`src/input.rs`):**
  - `InputWorker` no longer exits permanently if `/dev/uinput` fails to initialize on boot (e.g. before a user adds themselves to the `input` group or applies udev rules). It keeps the worker alive, rate-limits error logs (once per 5s), automatically retries on incoming button/dial events, and immediately executes the press once `/dev/uinput` comes online.
  - Also detects hard `/dev/uinput` write errors (such as a live udev reload) and resets the handle so the next press cleanly re-opens a fresh `VirtualDevice`.
- **One-Click Privacy-Safe "Copy Support Bundle" (`src/paths.rs`, `src/engine.rs`, `Input_HTML/tabs/DebugLog.html`, `Input_HTML/Settings_Manager.js`):**
  - Added a **`🩺 Bundle`** button to the Debug Log toolbar that collects plugin version (dynamically read from `manifest.json`), Linux distro, kernel, Wayland/X11 session, Permissions & Dependencies check results, Star Citizen channel/root/XML/Wine config, active button/dial instance counts, and the last 250 log lines—automatically redacting `$HOME` to `~` via `redact_home_path()`—and copies a ready-to-paste Markdown report to the clipboard with a CEF fallback.
- **Pure-Rust Log Tail & Atomic Clear (`src/paths.rs`, `src/engine.rs`):**
  - Replaced `tail -n 2000` subprocess spawns on every 1.5s LIVE refresh with `read_log_tail(2000)` (seeking at most 512 KB from EOF under `LOG_LOCK`) and synchronized `deleteLog` via `clear_log_file()` under `LOG_LOCK` so clearing logs never races with writes or 7d/100MB pruning.


### 2026-12-16 — v1.2.6 (Unified Tab-Scoped Live Debug Logs on Permissions, Dependencies & Global Tabs)
- **Shared Scoped Mini-Log Component (`Input_HTML/tabs/mini-log.js`, `Input_HTML/tabs/tab-style.css`):**
  - Created `ScopedMiniLog` with the exact same visual styling as `DebugLog.html` (pulsing green `LIVE` indicator, `HH:MM:SS` local timestamps, purple `UI` vs. cyan `BACK` origin pills, color-coded category badges, amber/red `WARN`/`ERROR` highlights, smart auto-scroll, and a 1-click copy `📋` button).
  - Streams live from `plugin.log` (`sendLogsToUI`) every 1.5s ONLY while the user is actively viewing that tab (`settingsVisibilityChanged`), auto-pausing when switching tabs or closing Settings.
- **Tab-Scoped Filtering (while Debug Log remains the master log for all events):**
  - **Permissions tab (`Input_HTML/tabs/Permissions.html`):** Displays only `[PERM]` checks/actions and `/dev/uinput` init/error/recovery events, plus logs `[UI] [PERM]` on copy/scan actions.
  - **Dependencies tab (`Input_HTML/tabs/Dependencies.html`):** Displays only `[DEPS]` / `[DEP]` checks/scans and distro package-manager results, plus logs `[UI] [DEPS]` on copy/scan actions.
  - **Global tab (`Input_HTML/tabs/Global.html`):** Displays only `[CONFIG]`, `[FILE]`, `[WATCHER]`, `[SCAN]`, and Global/Watcher `[SETTINGS]` events, replacing the old duplicating `global_activity` append loop.
- **Structured Backend Scan Telemetry (`src/engine.rs`):**
  - Added `[BACKEND] [PERM]` and `[BACKEND] [DEPS]` summary lines (with `WARN` level when anything is missing) inside `PluginEngine::get_scan()` and individual detail checks so changes immediately show up in the matching tab's live log.
- **Layout Fix (`Input_HTML/tabs/tab-style.css`, `Permissions.html`, `Dependencies.html`, `Global.html`):** Tuned `.scoped-log-shell` to a fixed `84px` height (`flex: 0 0 84px`, comfortably showing 3–4 readable log lines plus header) and added `overflow-y: auto` to `.perm-checklist` / `.settings-list` so all settings remain cleanly accessible.


### 2026-12-16 — v1.2.7 (Unified Debug Log Support Copy & Automatic 5s Background Sync)
- **Unified `🩺 Copy` Button in Debug Log (`Input_HTML/tabs/DebugLog.html`, `Input_HTML/Settings_Manager.js`, `src/engine.rs`):**
  - Merged the redundant `📋` and `🩺 Bundle` buttons into a single smart **`🩺 Copy`** button.
  - Always includes the privacy-safe diagnostic header (plugin version, OS/kernel/session, permissions, dependencies, SC channel/paths, active button counts) plus the **currently filtered log lines** when filters/search are active—or the newest 250 lines when unfiltered—with `$HOME` automatically redacted to `~`.
- **Automatic 5s Background Keybind Sync (`src/main.rs`, `src/engine.rs`, `src/actions.rs`, `src/models.rs`, `Input_HTML/tabs/Global.html`):**
  - Removed the manual **Auto Sync** poll-rate row from `Global.html` (returning Global to 3 clean rows: `Install Root`, `SC Channel`, `Mappings Path`) and simplified the background watcher to automatically check `actionmaps.xml`'s kernel `modified()` timestamp every **5 seconds** (~2µs idle cost, zero XML parsing unless changed).


### 2026-12-16 — v1.2.8 (Full UI Uniformity & Readability Pass)
- **Unified Typography Scale Across All Actions & Settings Tabs (`Custom_Key.css`, `Settings_Manager.css`, `Custom_Group.css`, `tabs/tab-style.css` + all 14 HTML screens):**
  - Replaced microscopic `7px–9px` labels/inputs/subtitles across the entire plugin with a consistent, readable HUD scale (`11px` primary labels/inputs/buttons, `9.5px–10.5px` subtitles/command previews/logs, `8.5px` badges/mouse diagram keys) while keeping `white-space: nowrap; overflow: hidden; text-overflow: ellipsis;` guardrails so nothing wraps awkwardly or clips.
  - Standardized Settings tab row heights to **`28px`** (`20px` inner inputs/buttons) across `Local.html`, `Global.html`, `Permissions.html`, and `Dependencies.html`, and bumped top control bars to **`26px`** (`24px` for Debug Log toolbar and Press Mode strip).
  - Bumped `DebugLog.html` log text to `10.5px` (`10px` on scoped mini-logs with `88px` shell height for 3–4 readable lines) and `About.html` to `11px` values.
  - Added missing `"GPULoad": "GPU Load"` display label to `Input_HTML/tabs/Local.html`.


### 2026-12-16 — v1.2.9 (App Volume Control Real Desktop Icon Recovery)
- **Dynamic Active Theme + Full XDG/Flatpak Icon Discovery (`src/audio_control.rs`):**
  - Added `detect_active_icon_theme()` reading KDE (`~/.config/kdeglobals`) and GTK (`gtk-3.0/settings.ini`, `gtk-4.0/settings.ini`) dynamically at runtime (no hardcoded personal icon theme names!) so App Volume Control automatically uses the user's active desktop icon theme, then falls back cleanly through user/Flatpak/system `hicolor` (including `256x256` & `512x512` where `discord.png` and `spotify-launcher.png` live), `breeze`, `Adwaita`, and `/usr/share/pixmaps`.
  - Expanded app icon lookup to check PipeWire/PulseAudio's `application.icon_name` first, followed by process binary and app display name, with full native/AUR/Flatpak aliases for Spotify (`spotify-launcher`, `Spotify`, `spotify-client`, `com.spotify.Client`), Firefox, Google Chrome, Chromium, Brave, Discord/Vesktop, OBS, Steam, VLC, Vivaldi, Zen, and Edge.
- **Persistent Dial Icons When Paused/Idle (`src/actions.rs`):**
  - `render_dial_svg()` now calls `extract_real_icon(&s.application_name)` even when an app is paused or closed (`matched == None`), so Spotify, Firefox, Chrome, and Discord dials keep their real app icons instead of reverting to a generic speaker emoji.


### 2026-12-16 — v1.2.10 (App Volume Control Custom Default / Pressed / Toggle Icons)
- **Header Icon Pickers (`Input_HTML/AppVolumeControl.html`):**
  - Added the standard `🖼️` (Default), `🔽` (Pressed), and `🔄` (Toggle / Muted) icon-picker buttons to the App Volume Control header, matching all other actions (left-click to pick 144×144 PNG, right-click to clear).
- **Dial Icon Rendering Fixes (`src/actions.rs`, `src/paths.rs`):**
  - Custom `img_default` and `img_toggle` (muted) images now replace the automatic app icon instead of having the auto icon/emoji stacked on top of user artwork, while still keeping optional `Title` and `Vol%` overlays.
  - Fixed `dial_down()` so a custom `img_pressed` stays visible while the encoder knob is held down, and `dial_up()` renders the updated mute/toggle state cleanly.
  - Added `AppVolumeControl` (`Default_Icons/Penguin_Knob.png`) to `get_default_icon_for_action()` so clearing an app restores custom `img_default` or the bundled knob penguin cleanly.


### 2026-12-16 — v1.2.11 (New-User Hover Tooltips Across All Actions & Settings Tabs)
- **Complete Tooltip Sweep (`Input_HTML/*.html`, `Input_HTML/*.js`, `Input_HTML/settings_template.html`, `Input_HTML/tabs/*.html`):**
  - Added clear, plain-English hover tooltips to every control so new users immediately understand hidden interactions (e.g. left-click vs. right-click clear on `🖼️ 🔽 🔄` icon pickers, Tap vs. Live Hold vs. Timed Hold modes, Search/Category locking until Clear, drag-to-reorder macro steps & telemetry cards, dial press-to-mute, channel switching, terminal command copy + `↻` re-checks, and 7d/100MB rolling debug logs).


### 2026-12-16 — v1.3.0 (Custom Dial Control Overhaul — Replacing Scroll Wheel Dial)
- **Action Overhaul & Backwards Compatibility (`manifest.json`, `src/models.rs`, `src/actions.rs`, `src/engine.rs`, `src/input.rs`):**
  - Renamed **Scroll Wheel Dial** to **Custom Dial Control** (`CDC-##`) while preserving the existing UUID (`com.linuxcitizen.starcitizen.ScrollWheelDial`) and default `"scroll"` mode so existing OpenDeck profiles upgrade automatically without breaking.
  - Added `DialSlotBinding` (`bind_type`: `"none"` / `"citizen"` / `"custom"`, `action_id`, `key`, `hold_mode`: `"tap"` / `"hold"` / `"timed"`, `hold_duration_ms`) for all 4 slots: **Left Turn**, **Right Turn**, **Dial Press**, and **Dial Toggle**.
  - **Scroll Wheel Mode** preserves 1x–10x mouse wheel scrolling while still enabling **Dial Press** and **Dial Toggle** actions!
  - **Custom Keys Mode** maps Left/Right rotation to any Star Citizen action or Custom virtual keyboard combo:
    - `Tap`: fires a clean 50ms press per dial tick.
    - `Hold`: **Smart Continuous Rotation Hold** — keeps the key held down seamlessly across consecutive dial ticks (refreshing the hold token in-place inside `InputWorker` without releasing/re-pressing!) and automatically releases 280ms after rotation stops (or immediately if reversing direction).
    - `Timed`: triggers a non-blocking timed hold (`0.05s–30s`).
  - **Press + Toggle Logic:** Setting both **Press** and **Toggle** alternates State A / State B on each dial click; setting **Toggle** alone in `Hold` mode acts as a hands-free latching hold toggle (press once to hold down, press again to release). `will_disappear` releases all live, latch, and rotation holds so keys never stick.
- **Overhauled Property Inspector UI (`Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`, `Input_HTML/tabs/Local.html`):**
  - Built a clean, uniform HUD with **Dial Turn** mode switcher (`Scroll Wheel` vs `Custom Keys`), inline `1x–10x` sensitivity slider, per-slot `⌨️ Custom` & `🚀 Citizen` pickers + `Tap / Hold / Timed` selectors, full 16-column Virtual Keyboard + Mouse Diagram modal (`n+`-safe), and searchable 667-action Star Citizen picker modal with live resolved keys and full hover tooltips.
- **Press / Toggle Mutual Exclusion (`Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`):** Setting a **Dial Press** binding greys out and disables **Dial Toggle** until Press is cleared, and vice versa.


### 2026-12-16 — v1.3.1 (Inline Press Mode Across Citizen Key, Custom Key & Custom Group Bind)
- **Compact Inline Press Mode (`Input_HTML/Citizen_Key.html`, `Input_HTML/Custom_Key.html`, `Input_HTML/Custom_Group.html`, `Input_HTML/Custom_Key.css`):**
  - Moved the **Press Mode** (`Tap` / `Hold` / `Timed` + seconds input) inline directly to the right of the Search bar in **Citizen Key Bind** and directly into the top controls row of **Custom Key Bind** and **Custom Group Bind**, reclaiming vertical height for the action list & virtual keyboard.
- **Custom Group Bind Macro Press Modes (`src/models.rs`, `src/input.rs`, `src/engine.rs`, `src/actions.rs`, `Input_HTML/Custom_Group.js`):**
  - Added `hold_mode` and `hold_duration_ms` to `GroupSettings` (`Tap` = run macro once with 50ms steps; `Hold` = repeat macro smoothly while deck key stays held, stopping cleanly on `key_up` / `will_disappear` via an `AtomicBool` cancel flag; `Timed` = hold each macro step for `hold_duration_ms`).


### 2026-12-16 — v1.3.2 (Per-Step Press Type on Custom Group Bind)
- **Per-Step `Tap` / `Hold` / `Timed` (`src/models.rs`, `src/input.rs`, `src/actions.rs`, `Input_HTML/Custom_Group.html/.css/.js`):**
  - Replaced the redundant per-step delay box and top-bar macro Press Mode with an independent **`Tap` / `Hold` / `Timed`** selector (showing a seconds input only when `Timed` is selected) directly on every macro step row (`STP-01`, `STP-02`, ...).
  - `Tap` fires a 50ms press, `Timed` holds that step for its configured seconds (`0.05s–30s`) before moving to the next step, and `Hold` keeps that step's keys held down until `key_up` / `will_disappear` releases them cleanly in reverse order.


### 2026-12-16 — v1.3.3 (Consistent Action Naming Polish)
- **User-Facing Renames (`manifest.json`, `Input_HTML/AppVolumeControl.html`, `Input_HTML/Task_Kill.html`):**
  - Renamed **App Volume Control** → **Volume Dial Control** (UUID `AppVolumeControl` kept intact for profile compatibility).
  - Renamed **Force Kill Game** / **Force Kill Utility** → **End Star Citizen** (UUID `TaskKill` kept intact for profile compatibility) to pair cleanly with **Start Star Citizen**.


### 2026-12-16 — v1.3.4 (Universal Linux & Fedora File/Icon Picker)
- **Pure-Rust XDG Desktop Portal Picker Chain (`src/picker.rs`, `src/main.rs`, `Cargo.toml`):**
  - Added a dedicated cross-distro picker module powered by **`ashpd` (`zbus` + `tokio`, zero GTK/Qt C libraries)** that talks directly to `org.freedesktop.portal.FileChooser` over a persistent D-Bus session connection, then automatically falls back to `kdialog`, `zenity`, and `yad`.
  - Runs picker calls in non-blocking `tokio::spawn` tasks with an atomic `PICKER_OPEN` guard so opening a file dialog never stalls OpenDeck's WebSocket loop or stacks duplicate dialogs.
  - Works out of the box on Fedora Workstation (GNOME), Fedora Silverblue/Bazzite, KDE Plasma, Ubuntu/Mint, Arch/CachyOS, and Flatpak installs without requiring users to manually install `kdialog` or `zenity`.
  - Properly distinguishes user cancellation (`Cancelled`) from missing backends (`Unavailable`) so cancelling a dialog never pops up a second picker.
- **Dual-Path Custom Icon Picker + Drag-and-Drop (`src/engine.rs`, `Input_HTML/Settings_Manager.js`, `Input_HTML/*.html`):**
  - Added `openImagePicker` in the Rust backend (`read_image_as_data_uri` with PNG/JPG/GIF/WebP/SVG MIME support and 10 MB safety cap) so `🖼️`, `🔽`, and `🔄` custom icon buttons bypass broken WebKitGTK/Flatpak `<input type="file">` dialogs.
  - Automatically falls back to the browser `<input type="file">` if all native pickers are unavailable, and supports **dragging and dropping** image files directly onto `🖼️`, `🔽`, or `🔄`.
- **Editable Global Paths & Portal-Aware Dependency Scan (`src/paths.rs`, `src/engine.rs`, `Input_HTML/tabs/Global.html`, `Input_HTML/tabs/Dependencies.html`):**
  - Removed `readonly` from **Install Root** and **Mappings Path** in Global Settings so users can always paste/type a path and press `Enter` even on headless/minimal setups, plus clear toast guidance if no dialog tool exists.
  - Updated the `File Selector` dependency check to recognize `org.freedesktop.portal.Desktop` (XDG Portal) alongside `kdialog`, `zenity`, and `yad`.


### 2026-12-16 — v1.3.5 (Editable Start/End Commands & Cross-Distro Hardening)
- **Editable Start Star Citizen & End Star Citizen Commands (`src/models.rs`, `src/actions.rs`, `Input_HTML/Start_Game.{html,js}`, `Input_HTML/Task_Kill.{html,js}`):**
  - Added `custom_command` to `StartGameSettings` and `TaskKillSettings` so users on Lutris, LUG Helper, Bottles, Heroic, Steam/Proton, or custom Wine runners can edit either command inline (auto-saves on `Enter` or blur via `SettingsManager.lastSettings` merge so custom icons are preserved, executes via `sh -c`, with an inline **RESET** button to restore Auto/Default).
- **Cross-Distro Hardening (`src/paths.rs`, `src/engine.rs`, `src/picker.rs`):**
  - Added pure-Rust `find_in_path()` and eliminated all external `which` subprocess calls (minimal Fedora Workstation, Silverblue/Bazzite, and Debian images often omit `/usr/bin/which`).
  - Added `rpm-ostree` detection for Atomic Fedora / Silverblue / Kinoite / Bazzite, `magick` (ImageMagick 7) detection alongside `convert`, and live `/dev/uinput` R/W openability checks in `check_udev_rules()` so `uaccess` ACLs and custom udev rule filenames show green OK.


### 2026-12-16 — v1.3.6 (Flatpak Sandbox Tips & Pure-Rust Live Statistics Fallbacks)
- **Flatpak Sandbox Detection & Help Card (`src/engine.rs`, `Input_HTML/tabs/Permissions.html`):**
  - Added `detect_flatpak_app_id()` reading `/.flatpak-info` (dynamic app ID with `me.amankhanna.opendeck` fallback), reporting `is_flatpak` / `flatpak_app_id` in `perform_scan()` and the Support Bundle.
  - Added a collapsible **Flatpak OpenDeck Help & Tips** card in `Permissions.html` (auto-expands & highlights amber when running inside Flatpak; stays neatly collapsed on native installs) with a 1-click copyable `flatpak override` command, native package advice, and `flatpak-spawn --host` guidance for custom Start/End commands. Fixed iframe `100vh` flex scrolling, wrapped the command text so nothing clips horizontally, and auto-scrolled the expanded card into view.
- **Pure-Rust Live Statistics Fallbacks (`src/stats.rs`):**
  - Added `read_hwmon_temps()` reading `/sys/class/hwmon` (`k10temp`, `zenpower`, `coretemp`, `nct67*`, `it87*`, `gigabyte*`, `asus*`, `msi*`, `acpitz`, `spd5118`, etc.) and `/sys/class/thermal/thermal_zone*` so CPU and System/MB temps work out of the box on stock Fedora/Ubuntu/Mint without `lm-sensors`.
  - Added `probe_tcp_ping_ms("1.1.1.1:443")` fallback for Internet Ping when `ping` is missing or ICMP is blocked, and `find_sc_pid_from_proc()` scanning `/proc/*/cmdline` if `pgrep` is unavailable.


### 2026-12-16 — v1.3.7 (Dedicated Flatpak Tab & Yellow Setup Alert Badges)
- **Dedicated Flatpak Tab (`Input_HTML/tabs/Flatpak.html`, `Input_HTML/tabs/Permissions.html`, `src/engine.rs`):**
  - Promoted Flatpak setup into its own top-level **Flatpak** Settings tab (removing the collapsible card from `Permissions.html`).
  - Added live `flatpak_device_ok` (`/dev/uinput` R/W) and `flatpak_host_ok` (`flatpak-spawn --host true`) backend checks alongside `is_flatpak` / `flatpak_app_id`.
  - Shows a live green **Native Linux Install Detected** banner or amber **Flatpak Sandbox Detected** banner with live status pills + `↻ Re-check` button, and a clean **🖥️ Flatpak UI (Flatseal / KDE)** vs **💻 Command Line (Terminal)** guide switcher with wrapped, zero-clipping copyable commands.
- **Yellow `!` Setup Alert Badges (`Input_HTML/settings_template.html`, `Input_HTML/Settings_Manager.css`, `Input_HTML/Settings_Manager.js`):**
  - Added bright yellow (`#ffd000`) **`!`** badges on **Global**, **Permissions**, **Dependencies**, **Flatpak**, and the main **`⚙️` Gear** button whenever any prerequisite or path still needs user setup — clearing live as soon as everything is green.


### 2026-12-16 — v1.3.8 (Cross-Distro Bulletproofing, Dependencies Cleanup, All-in-One Setup & README Refresh)
- **Removed Ghost `ImageMagick` & Redundant `/dev/uinput` from Dependencies; Added Real `pactl` Check (`src/paths.rs`, `src/engine.rs`, `Input_HTML/tabs/Dependencies.html`, `Input_HTML/Settings_Manager.js`, `Input_HTML/settings_template.html`):**
  - Eliminated the unused `ImageMagick` check (preventing false yellow `!` alerts on fresh Fedora/Ubuntu/Mint systems) and redundant `System Link` row (already checked in Permissions), replacing it with a real **`Audio Control` (`pactl`)** check + distro-accurate install commands (`libpulse` / `pulseaudio-utils`).
- **One-Click All-in-One Permissions Fix (`Input_HTML/tabs/Permissions.html`):**
  - Added an **⚡ All-in-One Fix (`COPY ALL`)** row that loads `uinput`, persists `/etc/modules-load.d/uinput.conf`, adds `$USER` to `input`, writes `99-uinput.rules`, and reloads `udevadm` in a single terminal paste.
- **First-Launch SC Auto-Discovery, Read-Only Log Fallback & Clean Startup Logs (`src/paths.rs`, `src/engine.rs`):**
  - Added `auto_discover_sc_root()` scanning LUG Helper, Lutris, Bottles, and default Wine prefixes when no root is cached yet.
  - Added read-only install fallback in `get_log_path()` (falls back to `~/.config/opendeck/linux_citizen_plugin.log` if the plugin directory isn't writable).
  - Fixed startup banner to log the live `manifest.json` version instead of `v1.0.0`, and deduplicated repeated `Validating SC Root` startup log lines.
- **UI Uniformity & `README.md` Refresh (`Input_HTML/tabs/Local.html`, `Input_HTML/tabs/Global.html`, `Input_HTML/Settings_Manager.css`, `README.md`):**
  - Added `100vh` flex scrolling across `Local.html`, `Global.html`, and `Dependencies.html`, showed active Press Mode & custom Start/End commands in `Local.html`, removed dead footer CSS from `Settings_Manager.css`, and completely updated `README.md` for `v1.3.8`.


### 2026-12-16 — v1.3.9 (Automatic Flatpak Host Bridge, Dynamic Default Audio Output & Live `/dev/uinput` Driver Test)
- **Automatic `flatpak-spawn --host` Wrapper (`src/paths.rs`, `src/actions.rs`, `src/audio_control.rs`, `src/stats.rs`, `Input_HTML/tabs/Flatpak.html`, `README.md`):**
  - Added cached `is_running_in_flatpak()`, `host_command()`, and `async_host_command()` helpers that automatically bridge Start Star Citizen (`--env=WINEPREFIX=...`), End Star Citizen, `pgrep` game detection, and `pactl` audio control out of the Flatpak sandbox once `--talk-name=org.freedesktop.Flatpak` is enabled — zero manual prefixes required!
- **Dynamic Default Audio Output & Locale Safety (`src/audio_control.rs`):**
  - Added **`(Master) Default System Output`** (`@DEFAULT_SINK@`) pinned at the top of Volume Dial Control so a dial automatically follows active speaker/headset switches.
  - Enforced `LC_ALL=C` on every `pactl` call so volume parsing works identically across all non-English Linux locales.
- **Live `/dev/uinput` Health Verification (`src/models.rs`, `src/input.rs`, `src/engine.rs`, `Input_HTML/Settings_Manager.js`, `Input_HTML/tabs/Permissions.html`):**
  - Added `WorkJob::ProbeDriver` + `uinput_ready` flag in `InputWorker` and a **`🧪 TEST`** button on the Permissions tab that probes/auto-recovers the live `/dev/uinput` handle without typing any characters into desktop windows.
- **Timed Seconds HUD Theme Polish (`Input_HTML/Custom_Key.css`, `Input_HTML/Custom_Group.css`, `Input_HTML/ScrollWheelDial.html`, Action HTML cache-busters):**
  - Styled `.inline-dur-group`, `.step-dur-wrap`, and `.slot-dur-wrap` as cohesive Star Citizen Cyan/Navy HUD pills with `color-scheme: dark`, `-webkit-appearance: none` / spin-button removal (eliminating native white WebKitGTK spin arrows), glow-green digits, cyan `s` unit inside the pill, and cyan focus glow across Citizen Key, Custom Key, Custom Group, and Custom Dial.


### 2026-12-16 — v1.3.10 (Key Map Search-to-Highlight & On-Demand Global Auto-Discover)
- **Key Map Search-to-Highlight (`Input_HTML/tabs/KeyMap.html`):**
  - Added an inline action search box (`🔍 Find action...` with `×` clear & `Escape` reset) to the Key Map header. Typing any Star Citizen action name, internal ID, or key combo dims unrelated keys, pulses the matching key(s) in glowing yellow radar highlight across the keyboard & mouse diagram, and previews the matched actions & bindings in the top banner.
- **On-Demand `AUTO` Discover Button (`Input_HTML/tabs/Global.html`, `Input_HTML/Settings_Manager.js`, `src/engine.rs`):**
  - Added an **`AUTO`** button beside **BROWSE** on the Global tab that triggers `autoDiscoverScRoot` (scanning LUG Helper, Lutris, Bottles, and `~/.wine`), auto-links the active channel's `actionmaps.xml`, reloads keybinds live, and pops clear toast guidance if Star Citizen lives on a custom drive.


### 2026-12-16 — v1.4.0 (Console Command & Chat Text Steps in Custom Group Bind)
- **Backend ASCII Scancode Typer & `Text` Step Model (`src/models.rs`, `src/input.rs`):**
  - Added `GroupEntryType::Text` with `text`, `text_mode` (`"console"`, `"chat"`, `"raw"`), and `close_console` (`bool`, default `true`) fields on `GroupEntry` (fully backwards-compatible with existing profiles).
  - Implemented `char_to_evdev()`, `type_ascii_string()`, and `type_text_step()` with Wine/DirectInput-safe Shift cadence so mixed-case commands (`r_DisplayInfo 2`, underscores, slashes, punctuation) type reliably over `/dev/uinput` without dropping characters.
  - `console` mode automatically taps `` ` ``, types the command, hits Enter, and optionally closes the console with `` ` ``; `chat` mode taps Enter, types the message, and sends with Enter; `raw` mode types text directly at the cursor.
- **Custom Group Bind `💬 Text/Cmd` Modal & Popular Presets (`Input_HTML/Custom_Group.{html,css,js}`):**
  - Added **`💬 Text/Cmd`** as the 3rd option button on every new macro step alongside **⌨️ Custom** and **🚀 Citizen**.
  - Built `#text-modal` with a 3-mode switcher (`Console (~)`, `Chat (Enter)`, `Raw Text`), a mode-scoped presets dropdown (Console shows only console commands, Chat shows only quick chat phrases & emotes, Raw Text hides the presets dropdown), inline `Close console (~)` checkbox, and live key-sequence preview.


### 2026-12-16 — v1.4.1 (Microphone Gain & Hardware Mute in Volume Dial Control)
- **Microphone Discovery & `pactl` Source Controls (`src/audio_control.rs`, `src/actions.rs`):**
  - Added `DEFAULT_SOURCE_INDEX` (`@DEFAULT_SOURCE@`) and `is_source` to `AppInfo`, scanning real hardware microphones via `pactl -f json list sources` (filtering out `.monitor` loopback sources) and pinning **`(Mic) Default Microphone`** right under `(Master) Default System Output`.
  - Updated `toggle_app_mute_by_index()`, `set_app_volume_by_index()`, and added `toggle_app_mute()` to control `set-source-mute` and `set-source-volume` cleanly across native Linux and Flatpak (`flatpak-spawn --host`).
  - Improved dial SVG rendering: strips `(Mic) ` / `(Device) ` / `(Master) ` prefixes cleanly (UTF-8 safe) and displays bold red **`MUTED`** on the bottom banner when muted.
- **Volume Dial Control Categorized List & Inline Mute Button (`Input_HTML/AppVolumeControl.html`):**
  - Added a live **`🔇 MUTE`** / **`🔇 MUTED`** toggle button beside the volume/gain slider (swapping the slider icon to `🎙️` when a mic is selected) so users can test/toggle mute from the Property Inspector as well as the physical dial.
  - Grouped the audio list into clean sticky **🔊 Output Devices**, **🎙️ Microphones**, and **🎵 Playing Apps** sections with live-count filter pills (`All` / `Devices` / `Mics` / `Apps`) and trimmed redundant `(Mic) ` / `(Device) ` display prefixes to keep long device lists clutter-free.


### 2026-12-16 — v1.4.2 (Style 5 OLED Minimal High-Contrast Icon Pack for All 667 Citizen Key Binds)
- **Pure-Canvas 144x144 OLED Icon Generator (`Input_HTML/SC_Icon_Generator.js`):**
  - Built an instant, zero-bloat `144x144` PNG icon generator covering all **667 Star Citizen actions** across all 36 categories using 38+ crisp geometric pure-white vector symbols (Power, Landing Gear, Exit Seat, Eject, Quantum, Shield, Missile, Countermeasure, Weapon, Target, Radar/Ping, Hail, Dock, Lights, Doors, Engines, VTOL, Speed Limiter, Mining, Salvage, Tractor, Turret, MFD, HUD, mobiGlas, Medpen, Grenade, Reload, EVA, Ground Vehicles, Camera, VOIP/Mic, Emotes, Invites, Stopwatch, and On-Foot).
  - **Default Icon:** Pitch-black OLED background, bold white vector glyph, smart auto-wrapped 1–2 line uppercase label, and glowing Star Citizen cyan bottom accent bar.
  - **Pressed Icon:** Subtle frosted-white backlit background wash + crisp white bezel + intensified cyan glow bar for unmistakable tactile feedback when pressing the deck button.
- **Auto-Set & Clearable Like Custom Uploads (`src/models.rs`, `Input_HTML/Citizen_Key.{html,js}`, `Input_HTML/Settings_Manager.js`):**
  - Clicking **Set Keybind** on Citizen Key Bind automatically populates `img_default` and `img_pressed` (lighting up both `🖼️` and `🔽` as "Set"), while respecting any user-uploaded custom images via `auto_default_icon` / `auto_pressed_icon`.
  - Users can right-click `🖼️` or `🔽` → **`❌ Clear Image`** or upload/drag a custom PNG over either slot identically to custom uploads; clicking **Clear** on the keybind resets auto-generated icons while keeping user-uploaded custom artwork intact.


### 2026-12-16 — v1.4.3 (Style 5 OLED Minimal Penguin Icons for Start & End Star Citizen)
- **Bespoke 144x144 OLED Minimal Penguin Artwork (`Default_Icons/OLED_{Start,End}_{Default,Pressed}.png`):**
  - Created custom Linux Citizen mascot icons matching Style 5 (OLED Minimal High-Contrast):
    - **Start Star Citizen (`START SC`):** Penguin pull-starting a minimalist white rocket thruster with an electric cyan spark, bold white `START SC` text, and glowing `#00f0ff` cyan bottom bar.
    - **End Star Citizen (`END SC`):** Penguin swinging a hammer to smash a minimalist PC tower & power plug with cyan/white sparks, bold white `END SC` text, and glowing `#00f0ff` cyan bottom bar.
  - Synthesized matching 4x-supersampled anti-aliased **Pressed** variants with the exact Style 5 slight frosted-white radial wash, frosted white bezel, and boosted cyan bar glow.
- **Auto-Set & Permanently Clearable (`src/models.rs`, `src/paths.rs`, `src/actions.rs`):**
  - Added `default_icons_initialized: bool` to `StartGameSettings` and `TaskKillSettings` plus RAM-cached `load_bundled_icon_data_uri()` in `src/paths.rs`.
  - On first `will_appear`, both actions automatically populate empty `img_default` and `img_pressed` slots (lighting up `🖼️` and `🔽` as green "Set") while preserving any user-uploaded custom images and never re-populating once a user right-clicks **Clear Image**.


### 2026-12-16 — v1.4.4 (Full Style 5 OLED Penguin Suite Across All 8 Actions + 1-Click Restore Default Icon)
- **Complete 16-Icon Style 5 OLED Minimal Penguin Pack (`Default_Icons/OLED_*_{Default,Pressed}.png`):**
  - Replaced abbreviated `START SC` / `END SC` labels with crisp 2-line word-wrapped **`START / STAR CITIZEN`** and **`END / STAR CITIZEN`**, and created matching OLED Minimal Penguin illustrations + frosted-white Pressed variants for all 8 actions:
    - `OLED_Start_{Default,Pressed}.png` (`START / STAR CITIZEN`)
    - `OLED_End_{Default,Pressed}.png` (`END / STAR CITIZEN`)
    - `OLED_CustomKey_{Default,Pressed}.png` (`CUSTOM / KEY BIND`)
    - `OLED_CitizenKey_{Default,Pressed}.png` (`CITIZEN / KEY BIND`)
    - `OLED_GroupBind_{Default,Pressed}.png` (`CUSTOM / GROUP BIND`)
    - `OLED_Statistics_{Default,Pressed}.png` (`LIVE / STATISTICS`)
    - `OLED_VolumeDial_{Default,Pressed}.png` (`VOLUME / DIAL`)
    - `OLED_CustomDial_{Default,Pressed}.png` (`CUSTOM / DIAL`)
  - Composed all 16 icons with 4× supersampling (`576×576` → `144×144` Lanczos) using uniform NotoSans-Black 2-line typography and pixel-aligned glowing `#00f0ff` bottom pill bars matching all 667 Citizen Key Binds.
- **Auto-Set Across All 8 Actions (`src/models.rs`, `src/paths.rs`, `src/actions.rs`, `src/stats.rs`):**
  - Unified one-time auto-initialization via `maybe_init_oled_icons()` across all 8 `will_appear` handlers (plus automatic seamless upgrade of `v1.4.3` `START SC` / `END SC` slots).
  - Preserved Volume Dial Control's automatic desktop app icons (`!s.auto_default_icon`), Citizen Key Bind's 667 per-action OLED icons, and Live Statistics' idle icon display when `display_stat == "None"`.
- **Right-Click `♻️ Restore Default Icon` Menu (`src/engine.rs`, `Input_HTML/Settings_Manager.{css,js}`, `Input_HTML/Citizen_Key.js`):**
  - Added a right-click **`♻️ Restore Default Icon`** option on `🖼️` and `🔽` across all 8 actions (available even after clearing an image!) that restores either the current Citizen Key Bind's Star Citizen action glyph or the action's bundled OLED Penguin PNG in 1 click, plus viewport-clamped HUD styling in `Settings_Manager.css`.


### 2026-12-16 — v1.4.5 (Stream Deck 72×72 Readability Pass & Clean Live Statistics)
- **Removed Icons from Live Statistics (`src/actions.rs`, `src/paths.rs`, `Default_Icons/`):**
  - Removed `OLED_Statistics_{Default,Pressed}.png` and cleared any previously auto-initialized icons on `StatisticsAction` (`will_appear` & `key_down`) so live CPU/GPU/RAM/Ping telemetry readouts are never obscured or flashed over.
- **Outline-Free Penguins & Larger Condensed Stream Deck Typography (`Default_Icons/OLED_*.png`, `Input_HTML/SC_Icon_Generator.js`):**
  - Stripped the thin 1px white sticker outline from all 7 penguin illustrations (which broke into "dead pixel"-looking speckles on physical 72×72 Stream Deck hardware) and replaced it with a smooth dark-cyan ambient spotlight behind each penguin so dark navy silhouettes pop cleanly off pitch-black OLED.
  - Switched both the 14 bundled OLED Penguin icons (`OpenSans-CondensedExtraBold.ttf` at `21.5px`) and all 667 dynamic Citizen Key Bind icons (`"Open Sans Condensed", "DejaVu Sans Condensed"` at `15px–23px`, ~65% taller!) to bold condensed uppercase typography aligned to `y = 90/113` above the `y = 131..136` cyan pill bar — verified legibly at physical 72×72 Stream Deck pixel resolution.
  - Extended `is_legacy_v143_oled_uri()` in `src/paths.rs` so existing `v1.4.3`/`v1.4.4` buttons automatically upgrade to the crisp `v1.4.5` icons without touching custom uploads or user-cleared slots.


### 2026-12-16 — v1.4.6 (Start Star Citizen Single-Instance Guard & Launch Cooldown)
- **Duplicate Launch Prevention (`src/paths.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Added pure-Rust `find_running_sc_process()` (`/proc/<pid>/cmdline` + zombie-skipping `/proc/<pid>/stat` on native Linux; `flatpak-spawn --host pgrep` inside Flatpak) detecting both `StarCitizen.exe` and `RSI Launcher.exe`.
  - Added a 10-second `check_launch_cooldown()` / `mark_game_launched()` guard on `PluginEngine` so rapid double-presses while Wine/Lutris/LUG is warming up never spawn multiple launcher copies.
  - Updated `Start_Game.{html,js}` status pill to show cyan **`LAUNCHER RUNNING`** whenever `RSI Launcher.exe` is already open (green **`GAME RUNNING`** for `StarCitizen.exe`, red **`GAME STOPPED`** otherwise).


### 2026-12-16 — v1.4.7 (Crisp No-Glow Cyan Accent Bar on Citizen Key Bind Icons)
- **Removed Canvas Shadow Glow (`Input_HTML/SC_Icon_Generator.js`, `Input_HTML/Citizen_Key.html`):**
  - Removed `shadowColor` / `shadowBlur` from the bottom `#00f0ff` / `#7cf8ff` cyan pill bar in `renderOledMinimalIcon()` so Citizen Key Bind icons match the crisp, clean cyan bar of all Penguin action default icons with zero haze on physical 72×72 Stream Deck hardware.


### 2026-12-16 — v1.5.0 (Page Navigator Multi-Page Sections + Universal 📌 Pin-to-Slot Across Pages)
- **New Action: `Page Navigator` (`PGN-##`, directly underneath Start Star Citizen in `manifest.json`):**
  - Created bespoke outline-free Style 5 OLED **Book-Flipping Penguin** icons (`Default_Icons/Penguin_Page_Nav.png`, `OLED_PageNav_Default.png`, `OLED_PageNav_Pressed.png`).
  - Built `src/pages.rs` and `PageNavAction` (`src/actions.rs`) powering 4 navigation modes: **📂 Open Category** (`SC/<Section>/Page 1`, auto-creating if missing), **➡️ Page Forward**, **⬅️ Page Back** (with optional **Go Home from Page 1** & **Wrap Around**), and **🏠 Back to Home** via OpenDeck's official `--process-message` `switchProfile` IPC (native & Flatpak).
  - Built `Input_HTML/Page_Nav.{html,js}` with **Suggested Category** presets (`Flying`, `On Foot`, `Combat`, `Emotes`, `Mining`, `Salvage`, `Ground`, `Turret`, `Engineering`, `Camera`, `Custom`), custom Category & Icon Label inputs, live device profile Home selector, 1-click **⚡ Create / Sync Pages** (auto-matching device key/encoder count and optionally pre-placing working Home / Back / Next buttons), and a **16-icon Suggested OLED Icon Picker** (`SC_Icon_Generator.js` `generatePageNavIcons()`).
- **Universal `📌` Pin / Lock Slot Across All Pages (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Settings_Manager.{css,js}`):**
  - Added `pinned_to_slot: bool` to all 9 action settings structs and automatically injected a **`📌`** Pin toggle into every action's header.
  - Pinning any button or dial (such as Master Volume on Dial 1 or Home on Key 8) saves its template in `~/.config/opendeck/linux_citizen_pinned_slots.json`, mirrors it into the exact same physical slot across all other profiles for that device, keeps edits in sync on `did_receive_settings`, auto-injects it into newly created section pages, and cleanly removes mirrored copies when unpinned.


### 2026-12-16 — v1.5.1 (Fixed Pinned Slot / Page JSON Schema + 1-Click Apply to Cached OpenDeck Pages)
- **Fixed OpenDeck `DiskActionInstance` Schema (`src/pages.rs`):**
  - Added the required top-level `"states": [...]` array to `make_page_nav_slot_json()` (previously only `action.states` was populated, causing OpenDeck's `serde_json` profile loader to discard newly created pages and reset them to empty!).
  - Normalized profile-local relative image filenames (like `"0.png"`) in `clone_slot_for_profile()` back to `action.icon` so mirrored pinned slots never fail loading in other profiles.
- **1-Click `🔄 Apply to Open Pages` Reload (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Settings_Manager.{css,js}`):**
  - Because OpenDeck caches already-visited profiles in RAM and never re-reads edited profile JSONs until restarted, added a clickable **`🔄 Apply to Open Pages`** button right inside the `📌` Pin confirmation toast (`reloadOpenDeckProfiles`) so pinning onto already-visited profiles takes effect in 1 click without losing anything.


### 2026-12-16 — v1.5.2 (Automatic Offline `--sync-pins` & Clean Reload on Pin/Unpin)
- **Zero-Clobber Offline Pin Sync (`src/main.rs`, `src/pages.rs`, `src/engine.rs`):**
  - Added instant `<5ms` CLI maintenance flags `--sync-pins` and `--unpin-slot=...` to `linux_citizen_plugin`.
  - Clicking **`📌` Pin** or **Unpin** now automatically performs a clean ~1-second OpenDeck reload that waits until OpenDeck fully exits, runs `--sync-pins` (and `--unpin-slot` on unpin) while OpenDeck is stopped so OpenDeck's stale RAM `ProfileStore` cache can NEVER overwrite mirrored profiles, and immediately relaunches OpenDeck fresh with every pinned button & dial visible on every single profile!


### 2026-12-16 — v1.6.0 (100% In-Plugin Virtual Pages & Instant 0ms Live Pinning — Zero OpenDeck Restarts)
- **Self-Contained Virtual Page Engine (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Replaced OpenDeck profile file manipulation & restarts with a 100% self-contained in-plugin Virtual Pages store persisted at `~/.config/opendeck/linux_citizen_pages.json` — never touches `~/.config/opendeck/profiles/` and never restarts OpenDeck!
  - Staying on one OpenDeck profile keeps all Volume Dials, Custom Dials, Live Statistics, and Start/End SC buttons automatically locked in their exact spots across every page forever.
  - Added `<2ms` live `broadcast_virtual_page_change()` repainting every active `Page Navigator` key on the device via `openaction::get_instance()` when navigating between **Home** and any **Section • Page N** (`Flying`, `On Foot`, `Combat`, `Emotes`, `Mining`, `Salvage`, `Ground`, `Turret`, `Engineering`, `Camera`, or Custom).
- **Rich Per-Page Roles & 3-Way Live Pinning (`Input_HTML/Page_Nav.{html,js}`, `Input_HTML/Settings_Manager.js`):**
  - Each `Page Navigator` slot supports 8 roles per page: **📂 Category**, **➡️ Next**, **⬅️ Back** (with optional Go Home from Page 1 & Wrap Around), **🏠 Home**, **🚀 Citizen** (all 667 SC actions + OLED icon generator), **⌨️ Custom** key combo (Tap/Hold/Timed), **💬 Cmd/Chat** (console & chat presets), or **⬜ Empty**.
  - Added instant **3-way live pinning** (`🔓 Per-Page` | `📌 All Pages` | `📌 Sub-Pages Only`) so `🏠 HOME`, `⬅️ BACK`, and `➡️ NEXT` can stay locked across every category page while keeping the Home Page completely free — with zero restarts!
  - Removed the old OpenDeck-restarting header `📌` hook from `Settings_Manager.js` and removed `--sync-pins` from `src/main.rs`.



### 2026-12-16 — v1.6.1 (Universal All-9-Actions Virtual Page Awareness + Live Title-Bar `📌` Pin + Streamlined Page Navigator)
- **Universal All-9-Actions Virtual Page Storage (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Upgraded `~/.config/opendeck/linux_citizen_pages.json` to store per-page `serde_json::Value` snapshots (`UniversalSlotPages`) for **ALL 9 Linux Citizen actions** (`CitizenKey`, `CustomKey`, `CustomGroupBind`, `TaskKill`, `StartGame`, `Statistics`, `AppVolumeControl`, `ScrollWheelDial`, and `PageNav`) — completely inside Linux Citizen with ZERO OpenDeck profile edits and ZERO OpenDeck restarts.
  - Dropping or configuring ANY action automatically saves it onto the device's **currently active virtual page** (`sync_slot_on_appear` / `persist_if_user_edit`). Switching virtual pages swaps every unpinned button & dial in `<2ms` via `broadcast_virtual_page_change()` + 500ms `page_swap_guard`, showing a sleek dark OLED empty tile on pages where that slot isn't configured yet and ignoring stray presses on blank slots (`is_slot_active_now`).
- **Restored Clean Title-Bar `📌` Pin Toggle Across All 9 Actions (`Input_HTML/Settings_Manager.{css,js}`):**
  - Restored the simple ON/OFF **`📌`** Pin button right in the header of all 9 actions (0ms live in-plugin via `togglePinSlot` — zero restart, zero reload prompt!) plus a compact live active-page badge (`Home` / `Flying • Page 1/2` / `📌 ALL PAGES`).
  - Also fixed `Custom_Key.js` and `Custom_Group.js` to clear and unlock cleanly when swapping onto a blank virtual page.
- **Streamlined `Page Navigator` UI (`Input_HTML/Page_Nav.{html,js}`, `src/models.rs`, `src/actions.rs`):**
  - Removed the 3-way `Lock: Per-Page | All Pages | Sub-Pages` bar (now handled uniformly by the title-bar `📌` button).
  - Removed `💬 Cmd/Chat` and `⬜ Empty` mode tabs, leaving a crisp 3×2 grid (**📂 Category**, **➡️ Next**, **⬅️ Back**, **🏠 Home**, **🚀 Citizen**, **⌨️ Custom**) plus a compact `Clear` button on the top `Page:` switcher bar.
  - Unified `PageNavAction` onto `PageNavSettings` + standard `setSettings` merging `SettingsManager.lastSettings`.


### 2026-12-16 — v1.6.2 (Volume Dial Control — 15 Built-in OLED Audio & Mic Icon Presets)
- **Built-in High-Contrast OLED Audio & Mic Vector Icon Presets (`src/models.rs`, `src/actions.rs`, `Input_HTML/AppVolumeControl.html`):**
  - Added `icon_preset` to `AppVolumeSettings` and a categorized **`Dial Icon:`** dropdown right above the volume slider in `AppVolumeControl.html` with 15 crisp Star Citizen Cyan/White vector icons: **Master Mixer (Faders)**, **Master Rotary Knob**, **Speaker + Sound Waves**, **Stereo Studio Monitors**, **Subwoofer / Bass**, **Gaming Headset**, **Earbuds / IEM**, **Monitor / HDMI Audio**, **Studio Condenser Mic**, **Handheld / Boom Mic**, **Voice Comms / Radio**, **Game Audio**, **Music / Media**, **Audio Equalizer Wave**, and **System Alerts**, plus **`✨ Auto`**.
  - Updated **`✨ Auto`** mode so **`(Master) Default System Output`** automatically renders the distinct **Master Mixer** vector icon while output devices render **Speaker / Headset** and microphones render **Studio Mic** (and playing apps keep their real Linux desktop icons!).
  - Each vector icon scales dynamically between the optional `Title` and `Vol%` bars so nothing ever clips on a physical Stream Deck screen, and dims smoothly behind the red `X` when muted.


### 2026-12-16 — v1.6.3 (Volume Dial Control — Live WYSIWYG OLED SVG Icon Dropdown)
- **True-to-Deck Visual Icon Dropdown (`Input_HTML/AppVolumeControl.html`):**
  - Replaced the native emoji `<select>` with a custom Star Citizen HUD floating dropdown (`#icon-preset-trigger` + `#icon-preset-menu`) that opens cleanly upward so it never clips.
  - Every dropdown option renders a dark `#000a0f` OLED preview tile containing the **1-to-1 pixel-identical** Star Citizen Cyan/White vector SVG that Rust paints onto the physical Stream Deck dial, and the **`Auto`** option dynamically previews the exact resolved icon (Master Mixer, Speaker, Headset, Studio Mic, or real Spotify/Discord/Firefox app icon).


### 2026-12-16 — v1.6.4 (Volume Dial Control — Auto-Reconnect & Greyed-Out Offline Lockout)
- **Live 2.5s Audio Auto-Reconnect Monitor (`src/main.rs`, `src/engine.rs`, `src/audio_control.rs`, `src/actions.rs`):**
  - Added a shared 2.5-second background PipeWire/PulseAudio monitor (`AppVolumeAction::refresh_all_volume_dials`) using ONE `pactl` snapshot across all active dials (zero overhead when idle, deduplicated via `last_avol_renders` so unchanged ticks send zero WebSocket frames).
  - Upgraded `set_app_volume_by_index` & `toggle_app_mute_by_index` to return `bool` success and added `match_apps_in_slice()`, so closing and reopening apps like **Firefox** (which receive a brand-new PipeWire stream index) automatically reconnects both passively within 2.5s AND immediately on the very first twist or press!
- **Greyed-Out & Unusable `OFFLINE` State (`src/actions.rs`, `Input_HTML/AppVolumeControl.html`):**
  - When a bound app or device is not currently detected, the physical Stream Deck dial switches to a desaturated grayscale + dimmed `OFFLINE` badge and completely ignores twists and presses (no pressed icon flash, no stale volume drift) until the app reconnects.
  - Updated `AppVolumeControl.html` to grey out & disable the volume slider and `⏳ OFFLINE` mute button and show a dimmed `OFFLINE` banner row in the list while waiting for the app to reopen.


### 2026-12-16 — v1.6.5 (Live Current & Destination Page Counters on Next / Previous Page Keys)
- **Live OLED Page Indicators (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Added `compute_step_preview()` and `render_page_step_icon_svg()` so every **`➡️ Next`** and **`⬅️ Back`** `Page Navigator` key dynamically displays BOTH which page you are currently on (`PAGE 2/3` / `HOME`) AND the exact page it will jump to (`→ P3`, `← P1`, `← HOME`, or `LAST PG` / `AT HOME` when wrap-around is off).
  - Works seamlessly for **pinned (`📌`) AND unpinned** Next/Back keys, refreshes automatically whenever a category's page count changes, and overlays a crisp live top pill (`2/3 → P3`) if a custom `🖼️` image was uploaded!
- **Property Inspector Live Preview (`Input_HTML/Page_Nav.{html,js}`):**
  - Added a live **`Live Key Readout`** indicator inside the Next/Back options card so you can verify Wrap Around and Go Home from Page 1 routing right inside OpenDeck.


### 2026-12-16 — v1.6.6 (Ultra-Clean Zero-Text Arrow & Page Number Layout on Next / Previous Keys)
- **Minimal OLED Key Design (`src/pages.rs`):**
  - Stripped all text labels (`PAGE`, `NEXT PAGE`, `PREV PAGE`, `LAST PG`, `HOME`) from `render_page_step_icon_svg()` so Next/Back keys show ONLY crisp, high-contrast numbers (`1/3`), a giant bold directional vector arrow (`───▶` / `◀───`), the bold destination page number (`2`, or a clean vector house glyph for Home), and the matching `#00f0ff` bottom bar!


### 2026-12-16 — v1.6.7 (Simplified Next/Back Keys: Current Page + Big Arrow Only)
- **Clean 2-Element Layout (`src/pages.rs`):**
  - Removed the destination number underneath the arrow on `➡️ Next` and `⬅️ Back` keys — now each key cleanly displays ONLY the bold current page counter (`1/3`, or vector house glyph on Home) on top and a giant directional arrow (`───▶` / `◀───`) below it above the `#00f0ff` bar.


### 2026-12-16 — v1.6.8 (Matching Cyan Arrows on Both Next & Previous Keys)
- **Unified Arrow Color (`src/pages.rs`):** Changed the `➡️ Next` key arrow from green (`#00ff9d`) to matching Star Citizen Cyan (`#00f0ff`) so Next and Previous keys match cleanly.


### 2026-12-16 — v1.6.9 (Frosted-White Pressed Background on Page Navigator Next / Previous / Home Keys)
- **Tactile Frosted-White Pressed State (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Added `is_pressed` rendering to `render_page_step_icon_svg()` matching the exact Style 5 OLED frosted-white radial glow, bright border, and `#7cf8ff` cyan highlights used by every other action.
  - Applied the pressed highlight right after `broadcast_virtual_page_change()` inside `PageNavAction::key_down` so pressing Next, Back, or Home visibly illuminates with the frosted-white background while held down and snaps cleanly back to pitch-black OLED on `key_up`.


### 2026-12-16 — v1.7.0 (Streamlined 5-Mode Page Navigator + Exact WYSIWYG Stream Deck Icon Gallery)
- **Removed Redundant `🚀 Citizen` Mode (`Input_HTML/Page_Nav.{html,js}`):**
  - Since real **Citizen Key Bind** actions can now be dropped directly onto any virtual page, removed the redundant `🚀 Citizen` tab and mini-list from `Page Navigator`, collapsing the role selector into a sleek single 5-button row (**📂 Category**, **➡️ Next**, **⬅️ Back**, **🏠 Home**, **⌨️ Custom**).
- **True-to-Deck Suggested OLED Icon Picker (`Input_HTML/Page_Nav.{html,js}`):**
  - Replaced the emoji buttons in the 16-icon Suggested OLED gallery with **1-to-1 live Style 5 OLED previews** rendered via `SCIconGenerator.renderPageNavIcon()` (and `OLED_PageNav_Default.png` for the Book-Flipping Penguin) so every suggested icon looks identical to what displays on the physical Stream Deck!


### 2026-12-16 — v1.7.1 (1-Page Category Default, Live `− 1 +` Page Count Stepper & WYSIWYG Selection Icons)
- **User-Controlled Category Page Count (`Input_HTML/Page_Nav.{html,js}`, `src/pages.rs`):**
  - Removed hardcoded `pages: 2` defaults from `SUGGESTED_PRESETS` and `Page_Nav.js` — every new category now starts cleanly at **1 page** and respects whatever page count you pick (1–20) via a tactile **`−  [ 1 ]  +`** stepper that immediately updates `linux_citizen_pages.json`, the top `Page:` dropdown, and live Next/Back counters (and safely clamps `active_page` in `upsert_section()` if you reduce the page count while viewing a higher page).
- **Exact Stream Deck Icons on Selection Buttons (`Input_HTML/Page_Nav.{html,js}`):**
  - Upgraded the 5 mode selection buttons (`Category`, `Next`, `Back`, `Home`, `Custom`) AND the **`Suggested:`** category selection button + floating dropdown menu to render the exact 1-to-1 Style 5 OLED Stream Deck icons (`SCIconGenerator.renderPageNavIcon` + Book-Flipping Penguin + matching `1/2` cyan arrow thumbnails).


### 2026-12-16 — v1.7.2 (Ultra-Clean 3-Mode Page Navigator + Pure Zero-Text Style 5 Glyph Previews)
- **3-Mode Layout (`Input_HTML/Page_Nav.{html,js}`):**
  - Consolidated Page Navigator into 3 crisp top modes: **Home**, **Next / Prev** (with inline **Previous Page** / **Next Page** toggle inside the settings card), and **Custom** (Suggested or Custom categories with `− 1 +` page stepper).
- **Pure Zero-Text Stream Deck Glyphs (`Input_HTML/SC_Icon_Generator.js`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added `SCIconGenerator.renderGlyphOnlyIcon()` so every mode button (`Home` house, `Next/Prev` arrows, `Custom` wrench), every Suggested Category item, and every tile in the 16-icon gallery renders a razor-sharp pure Style 5 OLED vector glyph with ZERO tiny squished text inside!


### 2026-12-16 — v1.7.3 (Multi-Page Home Screen, Fixed Category Button Disappearing & 40-Icon Style 5 OLED Gallery)
- **Configurable Home Pages (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added `home_pages` (1–20) to `DeviceVirtualDeck` and a tactile **`Home Pages:  −  [ 1 ]  +`** stepper right inside `Page Navigator` → **Home** mode (`setHomePages`), with full Next/Back stepping across `home`, `home::2`, …, `home::N` and live `1/2` arrow counters!
- **Fixed Category Buttons Staying Visible After Press & Partial-Word Ghost Sections (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.js`):**
  - Armed `page_swap_guard` across all device instances BEFORE flipping `active_page` in `broadcast_virtual_page_change()` and blocked a Category button from saving itself onto its own destination page — so pressing a custom category cleanly blanks/hides that button on the category page!
  - Stopped registering partial keystroke strings as ghost sections while typing (now commits cleanly on blur/Enter/Open/Suggested), and added a `🗑️` delete-section button on category pages.
- **Expanded 40-Icon Pure-Glyph OLED Gallery (`Input_HTML/Page_Nav.{html,js}`):**
  - Removed the redundant Book-Flipping Penguin icon from suggestions and expanded the gallery to **40 crisp Star Citizen Style 5 OLED glyphs** (Flight, Quantum, Landing Gear, Docking, VTOL, Engines, Power, Exit Seat, Combat, Missiles, Targeting, Shields, Flares, Radar, Turret, Eject, On Foot, EVA, Medical, Grenade, Mining, Salvage, Tractor/Cargo, Ground, mobiGlas, MFDs, Doors, Lights, Comms, VOIP, Emotes, Camera, Home, Favorites, Engineering, Tools, Party, Timer, Speed Limiter, HUD).



### 2026-12-16 — v1.7.4 (Category Mode Title, Clip-Free 40-Icon Grid & Instant Next/Prev Page Count Sync)
- **Renamed `Custom` Mode to `Category` (`Input_HTML/Page_Nav.{html,js}`, `README.md`):**
  - Updated the 3rd top mode button title and blank-slot prompt from `Custom` to **`Category`** so the 3-button role bar cleanly reads **Home | Next / Prev | Category**.
- **Fixed Icon Gallery Clipping on WebKitGTK (`Input_HTML/Page_Nav.html`):**
  - Replaced CSS `aspect-ratio: 1 / 1` + hover `transform: scale(1.06)` inside the scrollable grid (which collapsed implicit WebKitGTK row tracks and overlapped icon rows) with explicit `grid-auto-rows: 36px; gap: 6px;`, fixed `height: 36px; box-sizing: border-box;` tiles, and centered `30×30px` crisp OLED previews.
- **Instant Next/Prev Page Count Sync on Every Category Change (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`, `Input_HTML/Page_Nav.js`):**
  - Fixed pressing a Category key overwriting an existing category's configured page count with a stale button snapshot (`ensure_section_exists()`), synchronized `page_count` across all saved Category buttons whenever `upsert_section()` updates a section, and preserved existing category page counts when picking a category in `Page_Nav.js`.
  - Switched dynamic Next/Prev `set_image` repaints in `apply_page_nav_icon()` from `Some(0)` to `None` (matching `AppVolumeControl` & `Statistics` so OpenDeck redraws the active hardware state immediately), added `openaction::visible_instances` fallback scanning in `broadcast_virtual_page_change()` & `refresh_page_step_icons()`, and broadcast `updateActiveVirtualPage` to all open Property Inspectors on every page-count edit.


### 2026-12-16 — v1.7.5 (Zero-Duplication Real Action Host for Virtual Pages & Home-Mode Guard)
- **Zero-Duplication Real Action Host (`src/models.rs`, `src/engine.rs`, `src/actions.rs`, `src/main.rs`, `Input_HTML/Settings_Manager.js`, `Input_HTML/Page_Nav.{html,js}`):**
  - Entering any category page (e.g., `Flying • Page 1`) now lets you plug **ANY real Linux Citizen key action** (`Citizen Keybind`, `Custom Keybind`, `Custom Group Bind`, `Live Statistics`, `Start Star Citizen`, `End Star Citizen`, or `Home / Next-Prev / Category`) directly into that exact button spot for *that page only* — no dead blank spots and zero fake duplicate UIs!
  - Added a transparent `?hosted=1` `HostedBridgeSocket` in `Settings_Manager.js` so `Page_Nav.html` seamlessly mounts the **actual** `Citizen_Key.html`, `Custom_Key.html`, `Custom_Group.html`, `Statistics.html`, `Start_Game.html`, or `Task_Kill.html` right inside `#hosted-action-frame` (hiding duplicate headers/gears, keeping a slim `Page:` bar with `↩ Action` & `Clear` on top, and bridging `setSettings` / `setImage` / `togglePinSlot` / `restoreDefaultIcon` cleanly through Page Navigator's single OpenDeck WebSocket).
  - Extracted shared Rust execution helpers (`execute_citizen_key_*`, `execute_custom_key_*`, `execute_group_key_*`, `execute_statistics_key_*`, `execute_start_game_key_*`, `execute_task_kill_key_*`) so standalone actions and hosted virtual-page slots execute the exact same code, auto-initialize each hosted action's real Style 5 OLED Penguin icons, and refresh hosted Live Statistics keys automatically every 2.5s in the background!
- **Fixed Accidental Home-Mode Disguise & Instant PI Sync (`Input_HTML/Page_Nav.js`, `src/engine.rs`, `src/actions.rs`):**
  - Hid the 40-icon category gallery and custom icon text input while in **`Home`** mode so a `Home` key can never accidentally be painted with a `Flying` ship icon and mistaken for a Category button.
  - Added immediate `send_to_property_inspector` pushes inside `broadcast_virtual_page_change()` and `clearVirtualSlot` so clicking a physical Stream Deck category key instantaneously swaps the open Property Inspector to the new page's action or Action Picker.
  - Fixed `PageNavAction::key_down` logs to always report `live.identifier` instead of a stale OpenDeck snapshot ID.


### 2026-12-16 — v1.7.6 (Isolated Per-Category & Home Page Pools)
- **Strict Isolated Page Pools (`src/pages.rs`, `Input_HTML/Page_Nav.js`):**
  - Removed the legacy fallback where pressing **Next** on a 1-page Home screen jumped out of Home into the first Category (`Favorites::1`).
  - **Home** and **every Category** now operate as completely independent, self-contained page pools (`1..=N`): Next and Previous strictly step inside whichever pool (`Home`, `Flying`, `On Foot`, etc.) you are currently viewing and always render its exact `current/total` page counter (`1/1`, `1/3`, `2/4`, etc.), dimming arrows cleanly when a pool only has 1 page or reaches an unwrapped boundary.
  - Stopped auto-enabling `Go Home from Page 1` (`back_to_home_on_first`) when creating a **Previous Page** button so `Prev` stays strictly inside the current category's page pool unless the user opts in.


### 2026-12-16 — v1.7.7 (Category Icon on Next/Prev Keys, Default-Off Wrap & Go Home from Last Page)
- **Default-Off Stepping Options & `Go Home from Last Page` (`src/models.rs`, `src/pages.rs`, `src/actions.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Changed `wrap_around` default from `true` to **`false`** (matching `back_to_home_on_first = false`).
  - Added **`Go Home from Last Page`** (`go_home_on_last`, default **`false`**) to the **Next Page** settings panel — when enabled, pressing Next on the last page (`N/N`) of a category jumps straight back to Home.
- **Active Category Vector Icon on Next/Prev Buttons (`src/pages.rs`, `src/engine.rs`, `src/actions.rs`, `Input_HTML/Page_Nav.js`):**
  - Persisted per-section OLED glyph keys (`section_icons` in `DeviceVirtualDeck`, with automatic fallback to saved Category buttons and category-name inference).
  - Updated `render_page_step_icon_svg()` with all 40 Style 5 OLED vector glyphs so both **Next** and **Previous** keys display the active category's crisp white vector icon (Home house, Flying ship, On Foot pilot, Combat crosshair, Star, etc.) right beside the `1/N` page counter!


### 2026-12-16 — v1.7.8 (Delete Single Page / Delete Category Menu & Guaranteed Default-Off Wrap Around)
- **Single-Page & Whole-Category Deletion (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added `delete_single_page()` (`deleteVirtualPage` event) which cleanly deletes one specific page from either a multi-page **Home** screen (`home::2`) OR a **Category** (`Flying::2`), automatically shifting higher page numbers down (`3 → 2`, `4 → 3`) across every slot in `linux_citizen_pages.json`, keeping Category button `page_count` synced, and removing a 1-page category cleanly if its only page is deleted.
  - Upgraded the `🗑️` button on the top `Page:` bar into a crisp floating **Delete Menu** offering **`📄 Delete This Page`**, **`💥 Delete Whole Category`**, and 1-click deletion for any leftover categories right from Home or any other page!
- **Guaranteed Default-Off Stepping Toggles (`Input_HTML/Page_Nav.js`):**
  - Switching any slot into **`Next / Prev`** mode now explicitly resets `wrap_around`, `back_to_home_on_first`, and `go_home_on_last` to **`false`** so newly created or converted Next/Prev buttons never inherit a stale `wrap_around: true` from older saved slots.


### 2026-12-16 — v1.7.9 (Fresh Slot Drop Reset — Fixes Deleted Buttons Resurrecting Stale Wrap/Pin Settings)
- **Root-Cause Fix for Zombie Slot Resurrection (`src/pages.rs`, `src/actions.rs`):**
  - Previously, when deleting a `Page Navigator` (or any other Linux Citizen action) in OpenDeck and dragging a brand-new copy of the same action onto that exact physical key, `register_or_load_slot()` saw the same `action_uuid` in `linux_citizen_pages.json` and silently resurrected the deleted button's old `pinned_settings` / `wrap_around: true`!
  - All 9 actions now pass `is_brand_new = s.instance_id.is_empty() && !s.default_icons_initialized` into `sync_slot_on_appear()` → `register_or_load_slot()`, cleanly resetting the physical slot history whenever a fresh action is dropped so brand-new Next/Prev buttons ALWAYS start with **Wrap Around OFF**, **Go Home from Page 1 OFF**, **Go Home from Last Page OFF**, and **Pin OFF**!


### 2026-12-16 — v1.7.10 (Clean Icon-Only Top Readout on Single-Page Home & Categories)
- **Single-Page Next/Prev Polish (`src/pages.rs`):**
  - When Home or any Category only has **1 page** (`1/1`), Next and Previous keys now hide the redundant `1/1` text and display **only the crisp centered active Category icon** (House, Ship, On Foot, etc.) above the arrow; multi-page pools (`1/2`, `2/4`, etc.) continue showing both the Category icon and page counter side-by-side.


### 2026-12-16 — v1.7.11 (Smart Pinned Arrows — Auto-Free Next/Prev Slots on 1-Page Home & Categories)
- **Pinned Arrow 1-Page Exception (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Whenever **Home** or any **Category** has only **1 page** (`total <= 1`), any **pinned** `Next` or `Previous` arrow automatically yields its physical slot so you can assign **any** real Linux Citizen action (Citizen Key, Custom Key, Macro, Category, Statistics, Start/End SC) into that spot on that 1-page screen!
  - The underlying pinned `Next` / `Previous` arrow stays 100% preserved (`save_slot_settings_for_active_page()` & `clear_slot_on_active_page()` never unpin or overwrite it) and **automatically snaps right back** the moment you enter any 2+ page category or raise the pool count from `1 → 2+`!
  - Non-arrow pinned keys (like pinned `🏠 Home` and pinned Volume Dials) remain permanently locked across every page including 1-page screens.
  - Added a subtle cyan banner in `Page_Nav.html` whenever viewing a yielded pinned arrow slot so it's immediately clear the pinned arrow is paused for this 1-page screen and will return automatically on 2+ pages.


### 2026-12-16 — v1.7.12 (No-Outer-Scrollbar Page Navigator Viewport Fit)
- **Zero Outer Scrollbar Layout (`Input_HTML/Page_Nav.html`):**
  - Locked `html, body, .hud-container, .pagenav-container` to `100vh` with `overflow: hidden`, tightened vertical spacing across the `Page:` bar, 4-mode pills, config card, and 6-action picker (`58px` tiles), floated `#nav-toast` over the bottom so toasts never shift layout, and switched `#gallery-card` / `.icon-gallery` to `flex: 1 1 auto; min-height: 0; overflow-y: auto;` so everything fits cleanly in the window while ONLY the 40-icon gallery scrolls internally!



### 2026-12-16 — v1.8.0 (Custom Star Citizen HUD Vector Icon System — Zero Default OS Emojis)
- **Shared Custom HUD Vector Library (`Input_HTML/HUD_Icons.js`, `Settings_Manager.css`, `tabs/tab-style.css`):**
  - Created `HUD_Icons.js` featuring 38 bespoke 24×24 Star Citizen Style 5 geometric inline SVG icons (`gear`, `img_default`, `img_pressed`, `img_toggle`, `pin`, `unpin`, `trash`, `undo`, `home`, `folder`, `page`, `category_del`, `refresh`, `restore`, `check`, `cross`, `warn`, `question`, `copy`, `support`, `bolt`, `test`, `search`, `terminal`, `chat`, `text`, `keyboard`, `ship`, `mouse`, `dial`, `slow`, `fast`, `speaker`, `speaker_low`, `speaker_mute`, `mic`, `music`, `monitor`, `window`, `hourglass`) using `currentColor` so every button, hover, glow-green `Set` state, amber warning, and red alert tints automatically in exact harmony with the Stream Deck keys.
- **100% Emoji Removal Across All 9 Action Inspectors & 7 Settings Tabs:**
  - Replaced every OS emoji across `Settings_Manager.js`, `tabs/mini-log.js`, `tabs/{DebugLog,Dependencies,Flatpak,Global,KeyMap,Permissions}.html`, `Citizen_Key.{html,js}`, `Custom_Key.html`, `Custom_Group.{html,js,css}`, `ScrollWheelDial.html`, `Custom_Dial.js`, `AppVolumeControl.html`, `Page_Nav.{html,js}`, `Start_Game.html`, `Task_Kill.html`, and `Statistics.html`.
- **Stream Deck & Backend Vector Consistency (`src/audio_control.rs`, `src/actions.rs`, `src/pages.rs`, `src/engine.rs`):**
  - Replaced legacy OS emoji strings in `audio_control.rs` (`🔈`, `🎧`, `🔊`, `🎙️`, `🌐`, `💬`, `🎵`, `🎥`, `🚀`) with `preset:*` vector tokens so both `AppVolumeControl.html` and physical Stream Deck dials render matching Star Citizen Style 5 OLED SVGs whenever no real desktop PNG icon exists.
  - Cleaned remaining emoji prefixes from backend virtual page dropdown labels (`src/pages.rs`) and pin toast messages (`src/engine.rs`).



### 2026-12-16 — v1.9.0 (Dual-Tab Studio UI Overhaul — WYSIWYG Key Preview, Dedicated Appearance Tab & Left Icon Rail Settings)
- **Dual-Tab Studio Design System (`Input_HTML/Custom_Key.css`, `Settings_Manager.css`, `Custom_Group.css`, `tabs/tab-style.css`):**
  - Replaced legacy high-contrast cyan border cages and radial gradients with a calm, aerospace Slate-Navy tonal design system (`#0e1621` canvas, `#15202e` stepped matte surfaces, `#1c2b3d` interactive controls, `rgba(148,196,238,0.14)` whisper hairlines, `#38bdf8` sky-cyan active focus, `#34d399` emerald-mint bound readouts, `#fbbf24` amber warnings, `#fb7185` coral-red alerts).
- **Unified Studio Header + Dedicated Appearance Tab (`Input_HTML/Settings_Manager.js`, `Settings_Manager.css`, `HUD_Icons.js`):**
  - Every action header now displays a live **34×34 WYSIWYG Stream Deck Key Preview** thumbnail (auto-synced with `img_default` or the action's real Style 5 OLED default PNG), clean action title, **`Action` | `Appearance •`** micro-tabs (hidden automatically on Live Statistics), live virtual page pill, Pin button, and docked Settings Gear.
  - Clicking **`Appearance`** (or clicking the live key thumbnail) reveals 3 spacious visual drop-zone cards (**Default**, **Pressed**, **Toggle**) with 66×66 live previews, `OLED` / `Custom` / `Empty` badges, full-card drag-and-drop, and 1-click **Pick**, **Restore**, and **Clear** controls.
- **Left Icon Rail Settings Studio (`Input_HTML/settings_template.html` + all 8 `Input_HTML/tabs/*.html`):**
  - Replaced the cramped 8-tab horizontal top strip with a sleek `104px` vertical **Left Icon Rail** (`Slot`, `Global`, `Key Map`, `Perms`, `Deps`, `Flatpak`, `Logs`, `About`) with custom vector icons, yellow `!` setup badges, and a clean topbar with a `Done` button.
  - Restyled every single Settings tab (`Local`, `Global`, `KeyMap`, `Permissions`, `Dependencies`, `Flatpak`, `DebugLog`, `About`) to 100% match the Dual-Tab Studio palette.
- **All 9 Action Inspectors Decluttered & Upgraded:**
  - Upgraded `Citizen_Key`, `Custom_Key`, `Custom_Group`, `ScrollWheelDial`, `AppVolumeControl`, `Statistics`, `Start_Game`, `Task_Kill`, and `Page_Nav` with segmented pill controls (`Tap | Hold | Timed`, `Mouse Scroll Wheel | Custom Keys (L/R)`, `All | Devices | Mics | Apps`, `Home | Next-Prev | Category | Action`), clean hero status cards on Start/End Star Citizen, and consistent Dual-Tab Studio modals & floating menus — zero features or settings removed!


### 2026-12-16 — v1.9.1 (Real Action-Set IDs for Hosted Actions & Universal Page Navigator Choices on Blanked Click-and-Dragged Buttons)
- **Real Action-Set IDs (`src/engine.rs`, `src/actions.rs`, `Input_HTML/Page_Nav.js`):**
  - Added `assign_hosted_action_id()` & `normalize_page_nav_identifier()` on `PluginEngine` so any Page Navigator (or morphed virtual slot) hosting a real action receives a sequential ID from **that action's real numbering set** — `CZB-##` (Citizen Key), `CKB-##` (Custom Key), `CGB-##` (Custom Group), `STA-##` (Statistics), `STR-##` (Start SC), or `FKG-##` (End SC) — sharing the counter pool cleanly with standalone dragged buttons via `"hosted:<instance_id>|<page_id>|<action>"` keys while preserving persisted IDs across restarts!
  - Switching a slot back to a navigation role (`Home`, `Next / Prev`, `Category`, or blank) cleanly restores its `PGN-##` identifier.
  - Updated `Page_Nav.js` (`getHostedChildSettings`, `mountRealAction`, `setSlotMode`, `setSettings` & `togglePinSlot` bridges) so hosted child inspectors, the Slot tab (`Local.html`), and `plugin.log` all display the real action-set ID.
- **Universal Page Navigator Morphing on Blanked Click-and-Dragged Buttons (`src/engine.rs`, `src/actions.rs`, `src/pages.rs`, `Input_HTML/Settings_Manager.{js,css}`, `Input_HTML/Page_Nav.{html,js}`):**
  - Whenever ANY click-and-dragged standalone keypad button (`CitizenKey`, `CustomKey`, `CustomGroupBind`, `Statistics`, `StartGame`, `TaskKill`) blanks to empty on another virtual page (or when clicking the new Studio Header **`Page Nav`** icon button to clear/morph the slot on the current page), its inspector automatically mounts `Page_Nav.html?override=1` with full access to **Home**, **Next / Prev**, **Category**, and all **6 Actions**!
  - Persists morphed page configs in `linux_citizen_pages.json` (`"__lc_virtual_nav": true` via `setVirtualSlotOverride`) without touching OpenDeck's native settings, executes presses via shared `execute_page_nav_key_down` / `execute_page_nav_key_up`, refreshes hosted Live Statistics and Next/Prev icons across morphed slots, and snaps right back to the original click-and-dragged action whenever returning to Home (or any page with a native config)!
  - Renamed the hosted-mode return button in `Page_Nav.html` from `Action` to **`Page Nav`** for instant clarity.


### 2026-12-16 — v1.9.2 (Action Title ID Chips & Bulletproof Page Nav Morphing on Click-and-Dragged Actions)
- **Live Slot ID Chip in Every Action Title (`Input_HTML/Settings_Manager.{js,css}`):**
  - Added a crisp cyan monospace `#studio-id-badge` (`CZB-00`, `CKB-01`, `CGB-00`, `STA-00`, `STR-00`, `FKG-00`, `AVC-00`, `CDC-00`, `PGN-00`) directly beside the action title in `.studio-title-line` across all 9 actions — synced automatically on `didReceiveSettings`, `updateSettings`, and `updateActionID` for both standalone and Page Navigator hosted slots.
- **Fixed Click-and-Dragged Sidebar Action Page Nav Morphing (`Input_HTML/Settings_Manager.{js,css}`, `src/engine.rs`):**
  - Fixed URL-encoded pathname detection (`decodeURIComponent(window.location.pathname)`) in both `_lcPageFile` and `getDefaultActionPreviewSrc()` AND added authoritative backend detection via Rust's `pl.native_action_key` inside `updateActiveVirtualPage`, ensuring click-and-dragged sidebar actions (`CitizenKey`, `CustomKey`, `CustomGroupBind`, `Statistics`, `StartGame`, `TaskKill`) ALWAYS open `Page_Nav.html?override=1` automatically when blanked on another virtual page (mounted directly on `document.body` at `z-index: 9500`).
  - Upgraded the header quick-switch control to a labeled **`Page Nav`** pill button (`.studio-morph-btn`) and widened `page_swap_guard` from `500ms` to `1200ms` so page-swap echoes never accidentally save blank snapshots onto destination pages.


### 2026-12-16 — v1.9.3 (Proportional Key Map + Expandable Keys Drawer, Global AUTO & Channel Switch Fix, Studio UI Polish)
- **Key Map Redesign (`Input_HTML/tabs/KeyMap.html`):**
  - Fixed horizontal squishing / vertical stretching next to the Left Icon Rail by centering the keyboard stage with a true physical keyboard aspect ratio (`aspect-ratio: 3.45 / 1`), proportional 16/3/4 grid flexes, crisp keycap typography, compact mouse diagram, and color legend footer.
  - Added an **Expandable Bound-Actions Drawer** (`Expand (N) ▾` / `Collapse ▴` button + clickable readout bar + `Esc` dismiss) showing every Star Citizen action, category, and formatted key combo assigned to any clicked key (with persistent selection ring) OR active search query!
- **Fixed Two Real Bugs in Global Settings (`Input_HTML/tabs/Global.html`, `Input_HTML/Settings_Manager.js`, `src/actions.rs`):**
  - Fixed `ReferenceError` on undefined `logGlobalUI()` and `saveSetting()` calls that broke the **`AUTO`** Star Citizen install discovery button and prevented auto-detected paths from persisting.
  - Fixed a channel-switch race where switching `SC Channel` (e.g. `EPTU -> LIVE`) sent a stale cached `actionmaps_path` right after `switchScChannel`, causing `GlobalHandler` to revert `actionmaps.xml` back to the old channel.
- **Studio Settings Polish (`Input_HTML/Settings_Manager.{css,js}`, `Input_HTML/tabs/{DebugLog,Permissions,Dependencies,Flatpak,Global}.html`):**
  - Slimmed the Settings Left Icon Rail (`104px -> 92px`) and `.perm-info` labels (`94px -> 86px`) to give every Settings tab extra horizontal room.
  - Added `[PAGE]` and `[PIN]` category filters to `DebugLog.html` and harmonized the last remaining `#00ff9d` / `#00f0ff` flashes to Dual-Tab Studio emerald (`#34d399`) and sky-cyan (`#38bdf8`).


### 2026-12-16 — v1.9.4 (Uniform Dual-Tab Studio Page Nav Theme Across Every Action)
- **Unified `Page Nav` Control & Strip Styling (`Input_HTML/Page_Nav.html`, `Input_HTML/Settings_Manager.{css,js}`):**
  - Unified the `Page Nav` button across BOTH standalone click-and-dragged actions (`#studio-morph-btn`) AND `Page Navigator` hosting mode (`#btn-change-action`) onto a single shared `.studio-morph-btn` sky-cyan pill style using the identical `page` vector icon, `24px` height, `6px` radius, and `10.5px` typography.
  - Matched `Page_Nav.html`'s `.page-bar` surface, `8px` radius, `6px` spacing, monospace `.slot-badge`, and `font-family: inherit` directly to the Dual-Tab Studio header across all 9 actions.
  - Added `.lc-hosted-child` styling so real actions hosted inside `Page Navigator` (`#hosted-action-frame`) drop their outer padding and duplicate gradient background — eliminating the double-boxed seam and making hosted and standalone actions visually indistinguishable.
  - Synchronized `?v=194` cache-busting query strings across all 9 action HTML files.


### 2026-12-16 — v1.9.5 (Fixed Pin Toggle Loop & Unpinning on 1-Page Yielded Arrows)
- **Root-Cause Fix (`src/engine.rs`, `src/pages.rs`, `Input_HTML/Settings_Manager.js`):**
  - Previously, when pinning a `Next` or `Previous` arrow while on a 1-page Home or 1-page Category (`On Foot::1`), `resolve_universal_slot_for_page()` yielded the arrow and returned `pinned = false`, causing `build_active_page_payload()` to immediately flip the Pin button back OFF right after `togglePinSlot` turned it ON — trapping repeated clicks in a `pinned=true` loop where the button never lit green and could not be unpinned.
  - Added `slot_pinned` (`pinned || !yielded_arrow.is_empty()`) to `updateActiveVirtualPage`, updated `SettingsManager.updatePinAndPageUI()` & `togglePinSlot()` to track `slot_pinned` / `yielded_pinned_arrow` cleanly (while keeping `pinned_to_slot = false` for non-arrow overrides placed on 1-page screens so the underlying pinned arrow stays protected for 2+ page pools), and cleared `rec.pinned_settings = None` cleanly on unpin in `set_slot_pinned_live()`.


### 2026-12-16 — v1.9.6 (Fixed Category Page Count Updates & Protected Pinned Slots From Normal Setting Edits)
- **Category Page Count Always Applies Live (`Input_HTML/Page_Nav.js`, `src/actions.rs`, `src/engine.rs`):**
  - Fixed `onPageCountChanged()` skipping `upsertVirtualSection` whenever a Category button still had an empty `section_name` (unnamed default `"Custom"` category), and updated `did_receive_settings`, `setVirtualSlotOverride`, and `execute_page_nav_key_down` to sanitize `"" -> "Custom"`, sync `upsert_section()`, and re-broadcast immediately when editing the currently active category so pinned Next/Prev arrows wake up live (`1/N`).
- **Setting Edits Can Never Accidentally Unpin a Pinned Button (`Input_HTML/Page_Nav.js`, `src/pages.rs`):**
  - Fixed `Page_Nav.js` `getLiveSettings()` spreading stale local `let lastSettings` over `SettingsManager.lastSettings` (which silently reset `pinned_to_slot: true -> false` whenever you adjusted page count or arrow direction on a pinned button).
  - Hardened `save_slot_settings_for_active_page()` in `src/pages.rs` so normal `did_receive_settings` edits NEVER overwrite `rec.pinned` — pinning/unpinning is controlled exclusively by `togglePinSlot` and `clearVirtualSlot`.


### 2026-12-16 — v1.9.7 (Unpinned Category Buttons Always Disappear Inside Their Own Category)
- **Auto-Free Category Slot When Unpinned (`src/pages.rs`):**
  - Closed the `if !sec_raw.is_empty()` loophole in `save_slot_settings_for_active_page()` so unpinned Category buttons (including unnamed default `"Custom"` categories AND morphed standalone slots) can never save themselves inside their own destination category.
  - Added a matching guard in `resolve_universal_slot_for_page()` so any unpinned Category button automatically disappears (blanks to ready-to-assign Action Picker) when inside its own category while pinned Category buttons remain locked across every page.


### 2026-12-16 — v1.9.8 (Dual-Tab Studio Custom Checkboxes Across All UI Panels)
- **Themed Custom Checkboxes (`Input_HTML/Custom_Key.css`, `Input_HTML/tabs/tab-style.css`, `Page_Nav.html`, `Custom_Group.html`, `AppVolumeControl.html`):**
  - Replaced default WebKitGTK white/grey native checkboxes with custom-styled `15×15px` Dual-Tab Studio checkboxes (`appearance: none`) featuring deep `#0a111a` inset surfaces, subtle slate hairline borders, sky-cyan `#38bdf8` checked fills with crisp dark-navy vector checkmarks, hover/focus glows, and subtle press feedback — while preserving hidden checkboxes inside `AppVolumeControl`'s `.sc-toggle` pills.


### 2026-12-16 — v1.10.0 (Visual Virtual Deck Map Inside Page Navigator)
- **Visual Virtual Deck Map Backend (`src/pages.rs`, `src/engine.rs`):**
  - Added `build_deck_map_snapshot()` to compile a live hardware grid snapshot (keys + dials, real OLED/custom icons, live Next/Prev step SVGs, titles, real action-set IDs, pin badges, and 1-page yielded arrow indicators) for any previewed virtual page using live mounted OpenDeck instances (`collect_live_instances_for_device`).
  - Added cross-UUID `swap_virtual_slots()` and `copy_virtual_slot_to_page()` (via `adapt_slot_value_for_target()`, automatically wrapping/unwrapping hosted actions and `__lc_virtual_nav` overrides when moving actions across different physical OpenDeck action UUIDs), plus `deck_map_toggle_pin()`, `deck_map_clear_slot()`, `export_device_deck_json()`, and hardware-portable `import_device_deck_json()` (auto-remapping device ID prefixes across different Stream Decks!).
  - Wired `requestDeckMapSnapshot`, `swapVirtualSlots`, `copyVirtualSlotToPage`, `deckMapTogglePin`, `deckMapClearSlot`, `exportVirtualLayout`, and `importVirtualLayout` in `common_events()`.
- **Deck Map Inside Page Navigator (`Input_HTML/Page_Nav.{html,js}`, `Input_HTML/HUD_Icons.js`, `Input_HTML/Settings_Manager.js`):**
  - Added a **`Map`** toggle button directly on Page Navigator's top `.page-bar` (always accessible from Page Nav mode, Hosted Action mode, and blanked/morphed click-and-dragged buttons!).
  - Built `#deck-map-panel` featuring scrollable Page Pills (with emerald live indicator on the hardware's active page), 1-click **`Jump Deck`**, auto-column visual keypad grid with **HTML5 drag-and-drop key swapping**, compact Dials strip, bottom selected-slot bar for **`Copy → [Page] [Slot]`**, **`Pin / Unpin`**, and **`Clear`**, plus a clean **Backup / Restore JSON** modal (Copy JSON, Download `.json`, Load `.json` file, or Paste & Restore) with bespoke `grid` and `download` vector HUD icons.


### 2026-12-16 — v1.10.1 (Deck Map Full Physical Hardware Grid Alignment — Shows All 8/15/32 Keys in Exact Positions)
- **Full Physical Deck Slot Rendering (`src/pages.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Previously, `build_deck_map_snapshot()` only emitted physical slots that already had a Linux Citizen action mounted on them in OpenDeck, so an 8-key Stream Deck+ with 4 mounted Linux Citizen actions collapsed into a 4-key single row instead of showing all 8 physical slots (`2×4`).
  - Added read-only `detect_physical_deck_layout()` (reading `<config_dir>/opendeck/profiles/<device>/<profile>.json` via `dirs::config_dir()` with graceful index-based fallback) so Deck Map ALWAYS renders every physical key (`Key 1..N`) and dial (`Dial 1..N`) in its exact hardware grid position (`3×2` Mini, `4×2` Stream Deck+, `5×3` MK.2, `8×4` XL) — showing unmounted OpenDeck slots cleanly as muted `Open Slot` placeholders (or `Other` plugin labels) that guide you to drop Page Navigator onto them in OpenDeck!


### 2026-12-16 — v1.10.2 (Drag Actions onto Fresh Open Slots & 60fps FLIP Slide-Out-of-the-Way Animations Across All UIs)
- **Drag & Copy onto Fresh Open Slots (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added `staged_for_activation: bool` to `UniversalSlotPages` so dragging or copying any key in Deck Map onto a fresh unmounted OpenDeck `Open Slot` (e.g., `Key 2`, `Key 4`, `Key 6`, `Key 7`) immediately moves/stages the action into that slot with a crisp amber `Link Key` badge.
  - Updated `register_or_load_slot()` so the very moment you drop a `Page Navigator` (or any Linux Citizen keypad action) onto that physical key in OpenDeck, it automatically claims the staged configuration (adapting across action UUIDs cleanly) and activates live on hardware with zero OpenDeck restarts!
- **60fps FLIP Slide-Out-of-the-Way Drag Engine Across the Entire UI (`Input_HTML/Smooth_Drag.js`, `Page_Nav.{html,js}`, `Custom_Group.{html,js}`, `Statistics.{html,js}`):**
  - Created shared `Smooth_Drag.js` pointer-event + FLIP animation engine replacing clunky native HTML5 drag ghosts across all 3 draggable UI surfaces:
    - **Deck Map Grid (`enableSwapGrid`):** Grabbed tiles lift smoothly with a glowing cyan elevation shadow while hovered target tiles physically glide across the grid into the vacated slot and a glowing emerald landing socket marks the drop spot, settling with a `185ms` spring transition on release.
    - **Custom Group Bind Macro Steps (`enableReorder`):** Dragging any unlocked macro step glides neighboring steps smoothly up/down out of the way in real time without interfering with inline inputs or buttons.
    - **Live Statistics Telemetry Grid (`enableReorder`):** Dragging any stat card smoothly slides sibling cards across rows/columns into their new slots and auto-saves the layout.



### 2026-12-16 — v1.10.3 (Fixed Zombie Slot Resurrection When Dragging onto Fresh Open Slots)
- **Stale Unmounted Slot Cleanup (`src/pages.rs`):**
  - Fixed `swap_virtual_slots()` and `copy_virtual_slot_to_page()` so dragging or copying onto an unmounted `Open Slot` (`!is_live && !staged_for_activation`) wipes any old deleted historical record from earlier sessions before swapping — preventing previously deleted buttons (e.g. old `End SC` or `Category` slots) from resurrecting out of thin air.
  - Updated `adapt_slot_value_for_target()` to unwrap a hosted action back into its clean native standalone payload when dragged back onto its own native action UUID (e.g. hosted `stats` returning to a native `Statistics` slot).


### 2026-12-16 — v1.10.4 (1-Click Fill Empty OpenDeck Keys With Page Navigator)
- **Automatic Blank `Page Navigator` Population (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added `fill_empty_opendeck_keys()` (`fillEmptyOpenDeckKeys` event) which scans the active device profile (`<config_dir>/opendeck/profiles/<device>/<profile>.json` via `dirs::config_dir()`), creates a `.json.bak` safety backup, and fills ONLY `null` (empty) key slots with clean blank `Page Navigator` instances (`nav_mode: ""`, pitch-black OLED empty slot) while leaving all existing Linux Citizen keys and other OpenDeck plugins 100% untouched.
  - Added a **`+ Fill Empty (N)`** button + inline confirmation bar inside Deck Map's toolbar (shown automatically only when empty OpenDeck key slots exist, hidden once all keys are linked; users can delete any key in OpenDeck later if they want that spot for another plugin).


### 2026-12-16 — v1.10.5 (Fixed Pinned Key/Dial Transfer in Deck Map + Full Dial Drag-Swap & Blank Dial Fill)
- **Pinned Button & Dial Hardware Transfer Fix (`src/engine.rs`, `src/actions.rs`):**
  - Fixed why dragging a pinned button (like `Home`) or pinned dial (`Master Volume` / `Spotify`) updated `linux_citizen_pages.json` without repainting the destination physical slot: `broadcast_virtual_page_change()` had an early `if pinned { continue; }` intended only for fast page flips.
  - Added `broadcast_virtual_page_change_full()` used by Deck Map edits (`swapVirtualSlots`, `copyVirtualSlotToPage`, `deckMapTogglePin`, `deckMapClearSlot`, `importVirtualLayout`) which pushes settings and repaints BOTH pinned and unpinned keys & dials live — including syncing `avol_settings`, calling `AppVolumeAction::refresh_single_dial_live()` for Volume Dials, and refreshing Live Statistics SVGs immediately!
- **Full Dial Drag-and-Drop & Blank Dial Support (`src/pages.rs`, `src/actions.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Enabled dial ↔ dial swapping and cross-page dial copying in `swap_virtual_slots()` & `copy_virtual_slot_to_page()` (only blocking keypad ↔ dial swaps), wired `SmoothDrag.enableSwapGrid` onto `#dm-dials-grid` with the same 60fps slide-out-of-the-way animation, displayed clean app names (`Master Out`, `Spotify`, `Default Mic`, `Empty`) on Deck Map dial tiles, and rendered unassigned blank Volume Dials cleanly as pitch-black OLED empty slots.
  - Extended `fill_empty_opendeck_keys()` (`+ Fill Empty`) to also populate any `null` empty dial slots (`sliders`) with clean blank `Volume Dial Control` instances alongside blank `Page Navigator` keys.


### 2026-12-16 — v1.10.6 (Blank OLED Dial Rendering & Full-Deck Map Viewport Fit)
- **Blank Unassigned Volume Dial Display (`src/actions.rs`):**
  - Updated `AppVolumeAction::render_dial_svg_static()` so unassigned dials (`application_name == ""`) without a custom user upload (`img_default.is_empty() || auto_default_icon`) paint a clean pitch-black OLED empty slot instead of an idle penguin icon.
- **No-Scroll 8-Key + 4-Dial Deck Map Fit (`Input_HTML/Page_Nav.html`):**
  - Tightened `.dm-tile`, `.dm-grid-wrap`, and `.dm-dials-section` vertical density so all 8 Stream Deck+ keys (2×4) AND all 4 dials sit visible together at once inside OpenDeck's inspector viewport.


### 2026-12-16 — v1.10.7 (Surgical Deck Map Slot Sync — Fixes Overwrites & Zero Dial OFFLINE Flash)
- **Fixed Moved Actions Getting Overwritten (`src/actions.rs`, `src/engine.rs`, `src/pages.rs`):**
  - Fixed `StatisticsAction::send_to_plugin` (`requestLiveStats`) and `did_receive_settings` overwriting virtual overrides (`__lc_virtual_nav: true`) every 2 seconds whenever another key (like a `Prev` arrow) was dragged onto a standalone `Statistics` slot in Deck Map.
  - Added surgical `sync_specific_slots_live()` in `src/engine.rs` so Deck Map swaps, copies, pins, and clears ONLY update the 1–2 slots that actually changed instead of hammering `setSettings` across every untouched key and dial on the deck.
  - Fixed `AppVolumeAction::refresh_single_dial_live()` reading a nonexistent `"apps"` key from `cached_audio_apps` (which caused all Volume Dials to briefly flash `OFFLINE` on every Deck Map swap); it now queries `find_matching_apps()` cleanly and updates the slot's own cache entry.
  - Fixed `adapt_slot_value_for_target()` and `broadcast_virtual_page_change_inner()` so every physical key and dial always preserves its own `identifier` (`AVC-02` vs `AVC-03`, `PGN-##`) during same-UUID swaps.


### 2026-12-16 — v1.10.8 (Deck Map Full Action Transfer — Carries Exact IDs, Page Counts & All Settings)
- **Exact Action ID Transfer (`src/pages.rs`, `src/engine.rs`):**
  - Updated `adapt_slot_value_for_target()` with `preserve_id: bool` (`true` on drag-swap, `false` on cross-page Copy so copies still receive a unique ID) so moved keys & dials carry their exact `identifier` (`PGN-##`, `CZB-##`, `AVC-##`, etc.) to their new slot.
  - Added `PluginEngine::swap_slot_ids()` so swapping two slots in Deck Map also swaps their live entries in all 9 ID DashMaps (including `"hosted:<slot>|<page>|<action>"` entries for hosted sub-actions), and fixed pinned Next/Prev arrows always normalizing their `identifier` before syncing so `Key 8` never carries an empty `identifier: ""`.
- **Page Amount & Full-Settings Transfer (`src/pages.rs`, `Input_HTML/Page_Nav.js`, `Input_HTML/Settings_Manager.js`):**
  - Synced `page_count` on moved `Category` and `Home` buttons against live `deck.sections` and `deck.home_pages`, fixed `getKnownSectionPageCount("")` to resolve default unnamed `"Custom"` categories cleanly, copied `auto_default_icon`/`auto_pressed_icon` & inner `hosted_settings.instance_id`/`pinned_to_slot` on hosted moves, and synced `page_settings[page_id]` alongside `pinned_settings` on pinned moves so stale settings never hide underneath.
  - Updated `SettingsManager.updateUI()` to replace `lastSettings` cleanly on full OpenDeck/Rust settings snapshots instead of merging stale fields from a previous slot occupant, and synced `#studio-id-badge` live on swaps.


### 2026-12-16 — v1.10.9 (Auto-Populate Blank Keys & Dials on Fresh Empty OpenDeck Sessions)
- **Zero-Touch Fresh Deck Initialization (`src/pages.rs`, `src/main.rs`):**
  - Added `check_and_autofill_blank_decks_on_startup()` called at plugin boot: whenever OpenDeck starts with a **100% empty** active device profile (all `keys` and `sliders` are `null`, e.g. brand-new install or after deleting every action to start fresh), Linux Citizen automatically resets stale virtual slot history for that device, populates every key with a clean pitch-black blank **`Page Navigator`** and every dial with a clean pitch-black blank **`Volume Dial Control`**, writes a 30-second anti-loop cooldown lock, and cleanly reloads OpenDeck once so every key and dial is immediately ready for Deck Map and drag-and-drop!
  - Profiles that already have **any** action (Linux Citizen OR another plugin) are never modified on startup, so deleting individual keys/dials for other plugins stays permanently respected (while **`+ Fill Empty (N)`** inside Deck Map remains 1 click away whenever desired).


### 2026-12-16 — v1.10.10 (Pure Opt-In `+ Fill Empty` — Zero Unprompted Profile Edits on Startup)
- **Zero-Surprise Profile Safety (`src/main.rs`, `src/pages.rs`):**
  - Removed automatic startup profile scanning/auto-fill so Linux Citizen NEVER modifies or reloads any OpenDeck profile unless the user explicitly clicks **`+ Fill Empty (N)` → `Fill & Reload`** inside Deck Map (protecting users who maintain separate blank or third-party OpenDeck profiles for other apps).
  - Keeps the full opt-in `+ Fill Empty (N)` workflow (blank `Page Navigator` keys + blank `Volume Dial Control` dials, safety backups in `opendeck/linux_citizen_profile_backups/`, and detached `process_group(0)` reloader).



### 2026-12-16 — v1.11.0 (Dedicated "Linux Citizen" OpenDeck Profile, Star Citizen Starter Pack & Auto-Switch on Launch)
- **1-Click Dedicated `"Linux Citizen"` OpenDeck Profile (`src/pages.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Added **Starter** modal right inside Deck Map (`#dm-starter-modal`) with 1-click creation of a brand-new, isolated `<config_dir>/opendeck/profiles/<device>/Linux Citizen.json` matched to the user's exact physical hardware (`keys.len()` + `sliders.len()` — 6/8/15/32 keys + 0–4 dials), pre-wired with blank `Page Navigator` keys and blank `Volume Dial Control` dials so every slot immediately supports multi-page switching and 60fps Deck Map drag-and-drop.
  - **100% Non-Destructive:** `Default.json` and every other OpenDeck profile (plus their virtual page slots in `linux_citizen_pages.json`) stay completely untouched; staging files live safely inside `opendeck/linux_citizen_profile_backups/` and native Linux installs reload cleanly via a `.process_group(0)` detached helper.
- **Built-In Star Citizen Pilot Starter Pack & Instant Presets (`src/pages.rs`, `src/engine.rs`):**
  - Added `apply_deck_preset()` + Style 5 OLED SVG generator (`render_starter_oled_svg()`) with **SC Pilot Starter** (Home + Flying 2p + Combat 2p + On Foot 2p + Industrial 1p + Start/End SC + Live CPU Temp + `r_DisplayInfo 1` FPS console macro + Master Output / Default Mic / `StarCitizen.exe` Volume Dials, all using verified real Star Citizen XML action IDs) and **Blank Multi-Page Canvas** (pinned Home + Prev/Next).
  - Supports both dedicated `"Linux Citizen"` profile creation AND instant `<50ms` zero-restart preset application on the active profile.
- **Automatic Profile Switch When Star Citizen Runs (`src/main.rs`, `src/pages.rs`, `src/engine.rs`):**
  - Added opt-in `auto_switch_sc_profile` toggle (saved per device in `linux_citizen_pages.json`). When enabled and `"Linux Citizen.json"` exists, the lightweight 2.5s background monitor watches `StarCitizen.exe`: launching Star Citizen automatically switches OpenDeck to `"Linux Citizen"`, and exiting Star Citizen automatically restores the user's previous profile.


### 2026-12-16 — v1.11.1 (Auto-Create Missing `"Linux Citizen"` Profile on OpenDeck Launch)
- **Zero-Touch Startup Profile Provisioning (`src/pages.rs`, `src/main.rs`, `Input_HTML/Page_Nav.html`):**
  - Added `ensure_linux_citizen_profiles_on_startup()` called automatically when OpenDeck starts the plugin: checks every hardware device folder in `<config_dir>/opendeck/profiles/<device_id>/` and, if `"Linux Citizen.json"` does not yet exist, atomically creates it matched to the exact hardware key & dial counts (pre-wired with blank `Page Navigator` keys and blank `Volume Dial Control` dials), populates its `"Linux Citizen"` virtual pages with the **Star Citizen Pilot Starter Pack**, and turns on **Auto-switch when Star Citizen runs**.
  - **100% Non-Destructive:** If `"Linux Citizen.json"` already exists, startup does nothing (preserving all user customizations). `Default.json`, every other OpenDeck profile, and their virtual page slots/sections in `linux_citizen_pages.json` are never modified, and zero OpenDeck restart is required.


### 2026-12-16 — v1.11.2 (Fixed Starter CPU Temp, Star Citizen Wine/LUG Audio Dial & Industrial Keys)
- **Fixed Starter CPU Temp Key (`src/pages.rs`, `src/stats.rs`):**
  - Fixed starter pack `"display_stat": "CPU Temp"` → `"CPUTemp"` (matching `StatisticsSettings` / `update_stat_button_ui()`) and made `src/stats.rs` accept both `"CPUTemp"` and `"CPU Temp"` so live CPU temperature renders and refreshes every 2.5s immediately.
- **Fixed Star Citizen Volume Dial Detection Under Wine / LUG / Proton (`src/audio_control.rs`, `src/actions.rs`, `src/pages.rs`):**
  - Updated `list_playing_applications()` to inspect `application.name`, `application.process.binary`, `media.name`, AND `/proc/<pid>/cmdline` (for Wine/LUG `wine64-preloader` / `FMOD` / `Wwise` streams), normalizing Star Citizen audio streams cleanly to `"Star Citizen"` with the `game_audio` icon.
  - Added normalized alphanumeric `.exe`-agnostic matching in `match_apps_in_slice()` so `"Star Citizen"`, `"StarCitizen.exe"`, and `"StarCitizen"` always reconnect reliably when the game launches.
  - Updated the starter dial from `("StarCitizen.exe", "auto")` to `("Star Citizen", "game_audio")` and added a gentle startup self-heal in `ensure_linux_citizen_profiles_on_startup()` so existing `v1.11.0`/`v1.11.1` `"Linux Citizen"` starter packs upgrade automatically without losing user edits.
- **Bound Industrial Starter Keys (`src/pages.rs`):**
  - Replaced the two unbound `NONE` Industrial starter actions (`v_toggle_mining_mode`, `v_toggle_salvage_mode`) with out-of-the-box bound Star Citizen actions (`v_operator_mode_cycle_forward` / `OP MODE` and `v_toggle_mining_laser_type` / `LASER MODE`).


### 2026-12-16 — v1.11.3 (Interactive Click-to-Select & Active Highlight on Live Statistics Cards)
- **Active Stat Card Highlight & 1-Click Key Switching (`Input_HTML/Statistics.html`, `Input_HTML/Statistics.js`):**
  - Highlighted whichever telemetry card is currently displayed on the physical Stream Deck key with our signature Glow Green border/tint and an **`ON KEY`** badge (preserved cleanly alongside Amber/Red thermal & load alert borders).
  - Clicking any telemetry square immediately switches the physical Stream Deck key to that metric (syncing both the `Show:` dropdown and the active card highlight live), while dragging (`>5px`) continues to smoothly FLIP-reorder cards without accidental clicks.
  - On the dual **GPU (Temp / Load)** card, clicking the Temp or Load value directly selects `GPUTemp` or `GPULoad`, clicking the card body toggles between them, and the badge shows **`KEY · TEMP`** or **`KEY · LOAD`**.


### 2026-12-16 — v1.11.4 (Star Citizen & RSI Launcher Deep Wine/LUG/Proton Audio Detection)
- **Unified Star Citizen + RSI Launcher Volume Dial Detection (`src/audio_control.rs`):**
  - Added `is_sc_or_launcher_audio_props()` inspecting stream metadata (`application.name`, `application.process.binary`, `media.name`, `node.name`, `application.icon_name`) AND walking up to 4 parent PIDs in `/proc/<pid>` (`cmdline`, `cwd`, and `WINEPREFIX=`/`STEAM_COMPAT_DATA_PATH=`/`LUTRIS_`/`UMU_` in `environ`) plus a PID-less Wine/Wwise/FMOD bridge fallback when `StarCitizen.exe` or `RSI Launcher.exe` is running.
  - Both **RSI Launcher** (Electron/Chromium under Wine) and **Star Citizen** (`wine64-preloader` / `ALSA plug-in` / `Wwise` / `StarCitizen.exe`) now normalize to **`Star Citizen`** with the `game_audio` icon so one dial smoothly controls both the launcher and live game audio!


### 2026-12-16 — v1.11.5 (Universal Hardware-Adaptive Starter Pack Across All Stream Deck & OpenDeck Sizes)
- **Zero-Clipping Multi-Hardware Scaling (`src/pages.rs`):**
  - Updated `apply_deck_preset()` to use exact hardware `key_count` (never inflating above physical keys):
    - **1–3 key devices (Stream Deck Pedal / tiny pads):** Skips pinned nav overhead and places direct high-value actions (`Flight Ready`, `Landing Gear`, `Decoy`) straight on the physical switches.
    - **4–7 key devices (Stream Deck Mini 6-key):** Auto-paginates **Home** (`home`, `home::2`, `home::3`) alongside every category and updates `Home`'s `page_count` automatically so zero starter buttons (`Start SC`, `End SC`, `CPU Temp`) are ever clipped off!
    - **8-key devices (Stream Deck+ / Neo):** 1-page Home + compact 1–2 page categories + exact physical dials (`0` on Neo, `4` on Stream Deck+).
    - **15-key MK.2 & 32-key XL:** Single-page categories + 6 extra one-tap cockpit favorites on MK.2 Home (12 on XL Home) while leaving generous blank slots for personal customization.
    - **Dial-only controllers (`0` keys, `N` dials):** Cleanly skips keypad generation and wires audio dials without error.


### 2026-12-16 — v1.11.6 (Auto-Switch Profile on RSI Launcher OR Star Citizen Launch)
- **Launcher + Game Auto-Switch (`src/main.rs`, `src/engine.rs`, `Input_HTML/Page_Nav.html`):**
  - Expanded the 2.5s OpenDeck profile auto-switch watcher to trigger on **either** `RSI Launcher.exe` **or** `StarCitizen.exe` via `find_running_sc_process().is_some()`.
  - Added a ~7.5-second (3-tick) exit grace window before restoring the previous profile so the handoff when RSI Launcher closes and `StarCitizen.exe` launches stays seamlessly locked on `"Linux Citizen"` with zero flicker.


### 2026-12-16 — v1.11.7 (Fixed OpenDeck `switchProfile` WebSocket Payload Schema)
- **Fixed Live Auto-Switch Wire Format (`src/main.rs`, `src/engine.rs`):**
  - Wrapped `device` and `profile` inside `"payload": { "device": ..., "profile": ... }` on OpenDeck's `switchProfile` WebSocket event (previously sent flat at the top level, which OpenDeck silently ignored!).


### 2026-12-16 — v1.11.8 (Removed Experimental Auto-Profile-Switch; Kept Clean Dedicated `"Linux Citizen"` Profile & Starter Pack)
- **Cleanup (`src/main.rs`, `src/engine.rs`, `src/pages.rs`, `Input_HTML/Page_Nav.{html,js}`):**
  - Removed the non-functional `switchProfile` WebSocket auto-switcher, `Switch Now` button, and auto-switch checkbox/state so the **Starter** modal and background monitor stay lean, clean, and 100% reliable (users simply select the auto-created **`Linux Citizen`** profile in OpenDeck directly).


### 2026-12-16 — v1.12.0 (Full Codebase & UI Housekeeping Audit — Bug Fixes, Theme Polish, Readability & Docs Sync)
- **Rust Backend P0/P1 Bug Fixes (`src/pages.rs`, `src/stats.rs`, `src/actions.rs`, `src/engine.rs`, `src/main.rs`, `src/paths.rs`):**
  - **Fixed Starter Pack `FPS INFO` Macro (`src/pages.rs`):** Corrected `"value"` → `"text": "r_DisplayInfo 1"` (`"close_console": true`) to match `GroupEntry` and added an automatic startup migration in `ensure_linux_citizen_profiles_on_startup()` so existing `"Linux Citizen"` starter packs self-heal automatically.
  - **Fixed `ServerPing` IPv6 / IPv4-Mapped Parsing & Multi-GPU `nvidia-smi` (`src/stats.rs`):** Used `rsplit_once(':')` for `[::ffff:1.2.3.4]:port`, `.lines().next()` on `nvidia-smi`, exact `pid={},` matching on `ss -tunp`, and `async_host_command` across telemetry probes for Flatpak compatibility.
  - **Fixed Volume Dial SVG XML Escaping & Notch Echoes (`src/actions.rs`):** XML-escaped `&`, `<`, `>`, `"`, `'` in `AppVolumeAction::render_dial_svg_static()` so device/app names with `&` never render blank, and armed `page_swap_guard` on `dial_rotate` so twisting a dial doesn't trigger a redundant `pactl` poll + disk write echo on every notch.
  - **Virtual Override Safety & Profile Portability (`src/actions.rs`, `src/engine.rs`, `src/pages.rs`):** Guarded all remaining standalone actions' `did_receive_settings` with `get_active_virtual_override()`, added `StartGame`/`TaskKill` to `blank_settings_for_uuid()`, removed `TaskKillAction`'s weaker `pgrep -x` `requestGameStatus` shadow, added `extract_profile_name_from_instance_id()` so profiles containing dots (e.g. `"SC 4.5"`) never truncate, updated `import_device_deck_json()` to remap both profile name and nested `hosted_settings.instance_id`, fixed Deck Map Pin/Clear toast messages, added `PGN` count to the Support Bundle, aligned `udev_rules` detail check with `uaccess` ACLs, used exact group-token matching in `check_input_group()`, removed dead code/legacy arm and sole `.unwrap()`, and anonymized doc-comment example serial.
- **Frontend UI Bug Fixes & Theme Uniformity (`Input_HTML/`):**
  - Fixed `Citizen_Key.js` missing `updatePathStatus` warning handler and `clearAction()` restoring the wrong default icon when hosted inside Page Navigator (now uses `SettingsManager.restoreDefaultIcon()`).
  - Fixed `Start_Game.js` & `Task_Kill.js` calling nonexistent `SettingsManager.logToBackend` → `SettingsManager.logToPlugin`.
  - Fixed `updateActionID` event level in `AppVolumeControl.html`, `Custom_Dial.js`, and `Statistics.js`, and stopped `Custom_Key.js`, `Custom_Group.js`, `AppVolumeControl.html`, and `Statistics.js` from clobbering `identifier` with `"--"` on save.
  - Fixed false red "Missing Permissions" flash on `iframeReady` before live scan completes (`Settings_Manager.js`, `tabs/Permissions.html`, `tabs/Flatpak.html`).
  - Fixed unstyled `action-category` → `category-header` in `Custom_Group.js`, preserved custom dropdown chevrons + right padding on `#scChannel` (`tabs/Global.html`), `.dm-copy-select` (`Page_Nav.html`), and `.log-input-small` (`tabs/DebugLog.html`), unified `#path-warning` in `Custom_Group.html`, added `nav_mode` display in `tabs/Local.html`, and replaced remaining literal `✕`/`○` modal/dial placeholders with `HUDIcons` vectors.
- **Readability, Font Sizing, Cache-Busters, Comments & Docs (`Input_HTML/`, `README.md`, `About.html`):**
  - Upgraded all tiny `7px`–`9.5px` labels, pills, XML subtitles, mouse keys, KeyMap keys, and Settings Studio descriptions to crisp, higher-contrast readable sizes without clipping or scrollbars; wrapped `DebugLog.html`'s filter bar cleanly; shortened verbose `Statistics.html` card headers so none ellipsis-truncate at 480px.
  - Unified all HTML/JS cache-busting params to `?v=1120`, standardized `FOR HUMANS` / `FOR FUTURE AIs` headers, updated `About.html` release date (`December 16, 2026`), and refreshed `README.md` to reflect all `v1.12.0` features.



### 2026-12-16 — v1.13.0 (Cross-Distro Linux Portability Overhaul & Round-2 Regression Fixes)
- **Universal Cross-Distro Linux Portability (`.github/workflows/release.yml`, `src/paths.rs`, `src/audio_control.rs`, `src/stats.rs`, `src/engine.rs`, `Input_HTML/tabs/{Permissions,Dependencies,Flatpak}.html`, `README.md`):**
  - **Static `x86_64-unknown-linux-musl` Release Binary (`.github/workflows/release.yml`):** Eliminated `GLIBC_2.39` floor from GitHub release binaries (removed unused `libxdo-dev`/`libudev-dev`/`pkg-config`), enabling native zero-dependency execution across Ubuntu 22.04 LTS, Linux Mint 21, Pop!_OS 22.04, Debian 12, SteamOS, openSUSE Leap, and NixOS without `nix-ld`.
  - **PulseAudio 15 / Ubuntu 22.04 / Mint 21 Volume Dial Support (`src/audio_control.rs`):** Added `pactl_list_items()` with automatic plain-text `pactl list` parser fallback whenever `pactl -f json` fails, whitespace-safe `%` parsing, Flatpak host-audio fallback for Star Citizen/RSI Launcher streams, and NixOS/Flatpak/XDG icon search paths (`$XDG_DATA_DIRS`, `~/.local/share/icons`, `~/.nix-profile/share/icons`, `/run/host/usr/share/icons`, `/run/current-system/sw/share/icons`).
  - **Atomic Fedora (Silverblue / Kinoite / Bazzite / Aurora), SteamOS, NixOS & AppImage Support (`src/paths.rs`, `src/engine.rs`, `tabs/Permissions.html`, `tabs/Dependencies.html`):**
    - Updated Permissions All-in-One Fix command to materialize `/usr/lib/group` `input` group on Atomic Fedora, add `TAG+="uaccess", OPTIONS+="static_node=uinput"` to `99-uinput.rules`, and scope `udevadm trigger --subsystem-match=misc --sysname-match=uinput` (no USB device reset!).
    - Added `/run/host/etc/os-release` detection, `steamos` and `nixos` package commands, `host_command_exists("pactl")` for Flatpak accuracy, and `uaccess`-aware `check_input_group()`.
    - Upgraded OpenDeck reload (`fillEmptyOpenDeckKeys` / `createLinuxCitizenProfile`) via `resolve_opendeck_relaunch()` (`$APPIMAGE` → `/proc/<ppid>/exe` → `PATH`, killing exact parent PID, and never killing OpenDeck if no launchable binary is verified).
    - Broadened Star Citizen auto-discovery & Wine runner scanning to include LUG Helper (`~/.config/starcitizen-lug/config` & `~/.local/share/starcitizen-lug/runners`), Heroic, Steam/Proton `compatdata/*/pfx`, native & Flatpak Lutris/Bottles (sorted newest-first), and case-sensitive `user/client` + legacy `USER/Client` paths.
  - **Non-English Locale & Hardware Telemetry Portability (`src/paths.rs`, `src/stats.rs`):** Added `async_host_command_c()` (`LC_ALL=C` natively and `--env=LC_ALL=C` in Flatpak) across `sensors`, `nvidia-smi`, `ping`, `ps`, `ss`; rejected `[N/A]`/`[Not Supported]` NVIDIA outputs; expanded `/proc/diskstats` to `sd*`, `vd*`, `nvme*n*`, `mmcblk*`; expanded `/sys/class/hwmon` to `temp1..=20` + `nct6687`/`zenpower3`/`zenergy`/`cros_ec`/`thinkpad_hwmon`; moved `/proc/net/dev` outside `game_running` (skipping `lo`/`docker*`/`veth*`/`br-*`/`virbr*`/`podman*`); filtered zombies/wrappers in `find_sc_pid_from_proc()`; and capped `ss -tunp` server ping probes to 3 deduplicated public IPs.
- **Round-2 Regression & Bug Fixes (`src/models.rs`, `src/input.rs`, `src/pages.rs`, `src/engine.rs`, `src/actions.rs`, `Input_HTML/**`):**
  - **Custom Group Bind Safety (`src/models.rs`, `src/input.rs`, `Custom_Group.js`):** Added `GroupEntryType::None` so unconfigured `+ Step` placeholders never break serde deserialization; filtered `"none"` steps on save; disabled `Set Keybind` until ≥1 step is configured; added `"No actions found."` empty state in Citizen modal.
  - **Caps Lock & End Star Citizen Reliability (`src/input.rs`, `src/actions.rs`, `Task_Kill.{html,js}`):** Mapped `"caps"|"capslock"` → `KEY_CAPSLOCK`; upgraded default End Star Citizen command to `pkill -9 -if 'StarCitizen\.exe'` (works past Linux's 15-char `comm` limit); cleanly reaped spawned Start/End child processes so zero zombies accumulate.
  - **Volume Dial Fixes (`src/actions.rs`, `AppVolumeControl.html`):** Replaced `dial_rotate`'s 1.2s `page_swap_guard` with precise volume-only echo detection (PI edits never drop after spinning a knob, and startup no longer logs duplicate `CONNECTED`/`OFFLINE` lines); fixed `setAppVolume` slider to repaint the dial immediately; fixed blank dials reverting to Penguin Knob; added `star citizen` → `game_audio` auto preview, safe `textContent` rendering, and Settings-open dimming.
  - **Starter Pack & Deck Map Integrity (`src/pages.rs`, `src/engine.rs`, `Page_Nav.{html,js}`):** Replaced all 7 unbound (`NONE`) starter actions with verified default-bound Star Citizen actions (`v_view_cycle_fwd`, `v_power_toggle_thrusters`, `v_operator_mode_cycle_forward`, `v_target_toggle_pin_index_1`, `v_power_toggle_shields`, `v_weapon_gimbals_state_toggle`, `holster`, `v_salvage_toggle_gimbal_mode`); fixed `parse_slot_meta()` to inspect exact controller segment; scoped `export_device_deck_json()` by active profile and preserved other profiles on `import_device_deck_json()` (remapping `home_profile` too); fixed `deck_map_toggle_pin()` unpin overwrite; forced `apply_deck_preset("blank")` back to `home`; scoped `page_swap_guard` to `only_ids` and released all holds (`live`, `macro`, `latch`, `rot`) on page flips; added inline confirmation banner before destructive Starter/Blank overwrites, Escape dismissal, disabled Copy/Download JSON while generating, synced `auto_*_icon` flags on hosted child saves, and escaped `curProf` via `textContent`.
  - **UI & Input Fixes (`Input_HTML/**`):** Fixed inverted Mouse Y-axis across all 4 mouse diagrams (`Custom_Key`, `Custom_Group`, `Custom_Dial`, `KeyMap`); fixed `Statistics.html` `ON KEY` badge overlap; fixed `tabs/Local.html` stale-field merge; fixed `tabs/DebugLog.html` wrapped-toolbar flex sizing + added `[PERM]`/`[DEPS]`/`[CONFIG]`/`[SYS]` filters; guarded `tabs/Global.html` focused inputs; fixed `Citizen_Key.js` initial header ID & live bind header refresh; reset Shift/Caps on `Custom_Key.js` clear + guarded empty apply; fixed `Custom_Dial.js` safe slot ID & Shift/Caps modal caps; added safe clipboard fallbacks (`Permissions`, `Dependencies`, `Flatpak`, `Start_Game`, `Task_Kill`), image drop validation + `img.onerror` + `imagePickerError` toast + WebSocket `readyState === 1` guards in `Settings_Manager.js`; unified cache-busters to `?v=1130`.



### 2026-12-16 — v1.14.0 (Page Dial Control — 3rd Custom Dial Control Mode with Live OLED Display)
- **Page Dial Control Backend (`src/models.rs`, `src/pages.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Extended `ScrollWheelSettings` (`dial_mode = "page_dial"`) with `page_turn_mode` (`"all_pages"` | `"current_category"` | `"categories"`), `page_press_mode` (`"home"` | `"next_category"` | `"none"`), `page_wrap_around` (default `true`), `page_reverse_dir` (default `false`), and `auto_default_icon`/`auto_pressed_icon` flags.
  - Added `step_page_dial()`, `press_page_dial()`, and `render_page_dial_svg()` in `src/pages.rs`: paints a live 144×144 Style 5 OLED Minimal dial screen showing the active category name, its matching vector glyph, directional cyan `◀`/`▶` chevrons (dimming cleanly at edges when Wrap Around is OFF), live page/category counter, and frosted-white press glow.
  - Updated `PluginEngine::apply_custom_dial_icon()`, `broadcast_virtual_page_change_inner()`, `refresh_page_step_icons()`, and `summarize_slot_for_deck_map()` so both pinned & unpinned **Page Dial Control** encoders repaint in `<2ms` on every page/category switch and show live previews in Deck Map.
- **Page Dial Control UI (`Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`, `Input_HTML/tabs/Local.html`, `manifest.json`):**
  - Upgraded Custom Dial Control's mode bar to 3 tabs: **`Scroll Wheel`** | **`Custom Keys`** | **`Page Dial Control`**.
  - Added live Active Page readout with quick `◀` / `Home` / `▶` test buttons, 3-way **Twist Behavior** (`All Pages` | `Current Category` | `Categories Only`), 3-way **Dial Press Action** (`Go Home` | `Next Category` | `Disabled`), and **Wrap Around** / **Reverse Direction** toggles — all fitting cleanly without a scrollbar.



### 2026-12-16 — v1.14.1 (Page Dial Control — Configurable Turn Sensitivity)
- **Detent-Threshold Accumulator (`src/models.rs`, `src/engine.rs`, `src/actions.rs`):**
  - Added `page_dial_sensitivity: i32` (`1..=6`, default `1` = instant 1 click/page) to `ScrollWheelSettings` with backwards-compatible `#[serde(default)]`.
  - Added per-dial `page_dial_accum: DashMap<String, (i32, SystemTime)>` to `PluginEngine`: accumulates physical dial clicks in the active direction until reaching `page_dial_sensitivity` clicks before flipping a page (preserving remainder on fast flicks, and resetting automatically after 1.5s idle, on direction reversal, on dial press, on settings change, or on `will_disappear`).
- **Page Dial Control Sensitivity Slider (`Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`, `Input_HTML/tabs/Local.html`):**
  - Added an intuitive **Sensitivity** slider (`slow` ← `6 clicks` .. `1 click` → `fast`) with a live green readout badge right inside the Page Dial Control Options card — compactly styled with zero scrollbar and echoed in the Slot tab (`tabs/Local.html`).



### 2026-12-16 — v1.15.0 (Starter Profile v2 — Dial 4 Page Dial Control, Wrap Around Off by Default & 6 Packed Categories)
- **Wrap Around Off by Default (`src/models.rs`, `Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`):**
  - Changed `ScrollWheelSettings.page_wrap_around` default from `true` → `false` across Rust serde/Default and the Page Dial Control UI so turning past the first or last page stops cleanly at the boundary unless the user opts in.
- **Linux Citizen Starter Profile v2 (`src/pages.rs`, `Input_HTML/Page_Nav.html`):**
  - Added `starter_page_dial_index()`, `make_opendeck_page_dial_entry()`, and `starter_page_dial_settings()`: places **Page Dial Control** (`com.linuxcitizen.starcitizen.ScrollWheelDial`) natively on **Dial 4** (or the last dial on 1–3 dial controllers), pre-configured with **All Pages**, **Press = Go Home**, **3 clicks/page sensitivity**, **Wrap Around OFF**, and **Pinned**.
  - Removed pinned `Prev`/`Next` arrow keys on dial-equipped decks (keeping them only on keypad-only decks like Mini/Neo/MK.2/XL), freeing up 2 extra physical keys on every single page (`7/7` full action slots per page on Stream Deck+!).
  - Expanded the Star Citizen Starter Pack to **6 categories (83 verified default-bound Star Citizen commands + 3 live telemetry stats + FPS console macro + Start/End SC)**: **Flying** (14), **Combat** (14), **On Foot** (14), **Industrial** (14), **Ship Ops** (7), and **Social & Cam** (7), plus a 2-page Home Hub (`Home 1/2`: 6 categories + Start SC; `Home 2/2`: CPU Temp, GPU Temp, RAM, FPS Info, Starmap, mobiglas, End SC).



### 2026-12-16 — v1.15.1 (Page Dial Default `Current Category` + Home Page 1 Categories & Home Page 2 Live Statistics)
- **Default Twist Behavior = `Current Category` (`src/models.rs`, `src/pages.rs`, `Input_HTML/ScrollWheelDial.html`, `Input_HTML/Custom_Dial.js`, `Input_HTML/tabs/Local.html`):**
  - Switched `page_turn_mode` default from `"all_pages"` → `"current_category"` across Rust serde/Default, Starter Pack, and UI (placed **`Current Category`** first and active in the Twist Behavior bar).
- **Clean 2-Page Home Hub (`src/pages.rs`, `Input_HTML/Page_Nav.html`):**
  - Added `starter_stat_key()` and a 7th **`System`** category (`Start Star Citizen`, `FPS Info`, `Starmap`, `mobiglas`, `Internet Ping`, `Server Ping`, `End Star Citizen`).
  - Dedicated **Home Page 1 (`home`)** purely to **Categories** (`Flying`, `Combat`, `On Foot`, `Industrial`, `Ship Ops`, `Social & Cam`, `System` — 7/7 full on Stream Deck+) and **Home Page 2 (`home::2`)** purely to a **Live Statistics Dashboard** (`CPU`, `CPU Temp`, `GPU Load`, `GPU Temp`, `GPU VRAM`, `RAM`, `Network` — 7/7 full on Stream Deck+, with extra stats on MK.2/XL).



### 2026-12-16 — v1.15.2 (Full 8/8 Starter Profile — Zero Pinned Nav Keys on Dial Decks + Turrets Category)
- **Full Keypad Utilization on Dial Decks (`src/pages.rs`, `Input_HTML/Page_Nav.html`):**
  - Removed the redundant pinned `HOME` key on Key 0 for dial-equipped hardware (`has_page_dial`), since Dial 4's **Page Dial Control** already snaps straight Home on dial press! All `0..k_cnt` physical keys (`8/8` on Stream Deck+) are now dedicated to real Star Citizen categories, actions, and telemetry (keypad-only decks still keep pinned `Home` + `Prev`/`Next`).
  - Expanded the Star Citizen Starter Pack to **8 categories (100 verified default-bound actions + 8-tile Live Stats wall)**: added the **Turrets** category (8 commands: Gyro, VJoy/FPS, Recenter, Next/Prev Turret, Turret Seat, Precision ADS, Exit Turret), expanded Flying / Combat / On Foot / Industrial to **16 commands each** (2 full 8-key pages), Ship Ops / Social & Cam / System to **8 commands each** (1 full 8-key page), **Home Page 1** to all **8 Categories**, and **Home Page 2** to **8 Live Statistics** (`CPU`, `CPUTemp`, `GPULoad`, `GPUTemp`, `GPUVRAM`, `AllRAM`, `SysTemp`, `Network`).



### 2026-12-16 — v1.15.3 (Giant High-Contrast OLED Readability — Page Dial & Live Statistics)
- **Page Dial Control OLED (`src/pages.rs`):**
  - Redesigned `render_page_dial_svg_locked()` to move the category vector icon + bold uppercase category title into a crisp top header bar, freeing the entire center of the 144×144 OLED for a **giant `42–66px` ultra-bold page counter (`1/2`, `2/2`, `1/12`)** flanked by boundary-aware cyan chevrons (`<` / `>`) — **3× larger** and readable at a glance!
- **Live Statistics OLED (`src/stats.rs`):**
  - Rebuilt `update_stat_button_ui()` in pure Style 5 pitch-black OLED with `fit_condensed_font()` width-safe auto-sizing, bold `24–28px` high-contrast headers, and smart single-line vs. stacked 2-line value layouts:
    - Single-value metrics (`CPU Temp`, `GPU Temp`, `Sys Temp`, `GPU Load`, `CPU` idle, `Net Ping`, `SC Ping`, `Uptime`) render at **up to `64px`** (`54°C`, `42%`, `14ms`).
    - Multi-value metrics (`RAM`, `VRAM`, `CPU` in-game, `Network`, `SC Disk`, `Sys Disk`) stack cleanly on **2 giant lines (`34–52px`)** with compact units (`11.4G / OF 32 GB`, `4.2G / OF 12 GB`, `DN 12.4M / UP 1.2M`, `SC 34% / SYS 52%`) — **2–3× bigger** with zero horizontal clipping!



### 2026-12-16 — v1.16.0 (Smart Start ⇄ End Star Citizen Key + Upgraded Starter Profile Home Page 1)
- **Smart Auto-Switch Start / End Star Citizen (`src/paths.rs`, `src/models.rs`, `src/engine.rs`, `src/actions.rs`, `src/main.rs`):**
  - Added `is_sc_game_running()` in `src/paths.rs` (`StarCitizen.exe` check via zero-fork `/proc` scan on native Linux or `flatpak-spawn` in Flatpak) and `auto_end_when_running: bool` (default `true`) + optional `end_command: String` to `StartGameSettings`.
  - When `auto_end_when_running` is ON and `StarCitizen.exe` is running, any standalone OR Page-Navigator-hosted **Start Star Citizen** key automatically morphs into **End Star Citizen** (`OLED_End_Default.png` / `OLED_End_Pressed.png`) and terminates `StarCitizen.exe` on press — then automatically reverts to **Start Star Citizen** when the game exits via `StartGameAction::refresh_start_game_keys()` (2.5s deduped monitor in `src/main.rs`, zero redundant `setImage` frames).
- **Starter Profile Home Page 1 & Start_Game UI (`src/pages.rs`, `Input_HTML/Start_Game.{html,js}`, `Input_HTML/Page_Nav.html`):**
  - Replaced the 8th Home Page 1 slot (`System` category) with the smart **Start ⇄ End Star Citizen** key directly on **Home Page 1** alongside all 7 gameplay categories (**Flying**, **Combat**, **On Foot**, **Industrial**, **Ship Ops**, **Turrets**, **Social & Cam**), keeping **Home Page 2** as the full 8-tile Live Statistics wall.
  - Added the **Auto-switch to End Star Citizen while running** toggle & live `RUNNING — PRESS TO END` status badge to `Start_Game.html` / `Start_Game.js`.



### 2026-12-16 — v1.16.1 (Starter Profile Pilot Edition — 3-Page Categories & Full Pilot Command Suite)
- **Expanded Starter Profile (`src/pages.rs`):**
  - Added `starter_citizen_key_mode()` (so hold-sensitive SC bindings like **Quantum Drive**, **NAV/SCM**, **Drink/Eat**, **OxyPen Radial**, **Space Brake**, **Autoland**, **VOIP PTT**, **Freelook**, **Holster**, and **Self-Destruct** automatically use live `hold` mode!) and `"fps_off_macro"` (`r_DisplayInfo 0`) alongside `"fps_macro"` (`r_DisplayInfo 1`).
  - Expanded core categories to the **3-page sweet spot** (`131` verified official SC XML action IDs + FPS On/Off macros + 8 Live Stats + smart Start ⇄ End SC):
    - **Flying (3×8):** Flight Ready, Power Ship, Gears Up/Dn, Hail ATC, NAV/SCM, Quantum Drive, Starmap, Ship Lights, VTOL, Cruise, Decouple, Space Brake, Wing Config, Autoland, Docking, Dock Cam, Enter/Use, Exit Seat, Hail Target, 3rd View, Look Back, Night Vision, mobiGlas, FPS Info.
    - **Ship Ops (3×8):** Power All/Engines/Shields/Weapons toggles, Shields/Engines/Weapons `+` and `-`, Power Reset, Power Plant Throttle `+`/`-`, Port Locks, MFD Next, Self-Destruct, plus Page 3 auto-sync engineering extras (`Cooler +`, `Cooler -`, `Ship Doors`, `Door Locks`, `Shld Front`, `Shld Back`, `Shld Bal`, `FPS Off`).
    - **On Foot (3×8):** mobiGlas, Starmap, Helmet On/Off, Wipe Helmet, MedPen, OxyPen Radial, Drink/Eat, Flashlight, Enter/Use, Exit Seat, Inventory, Reload, Primary, Sidearm, Grenade, Holster, Heal Other, Inner Thought, Loot View, Custom Wpn, Fire Mode, 3rd Person, EVA Brake, FPS Info.
    - **Combat (3×8):** Master Mode, Hostile/Attacker/Friendly/Reticle/Sub-Target cycling, Pins, Hail Target, Decoy/Noise + Burst +/-, Missiles Arm/Reset, Quick Shields+/Weapons+, Emerg Exit, Eject.
    - **Industrial (2×8)**, **Turrets (1×8)**, **Social & Cam (2×8)** (added Hail Target, FPS On/Off, Cycle Lobby, mobiGlas, Starmap, VOIP Prox).



### 2026-12-16 — v1.16.2 (Zero-Duplicate Starter Profile + On Foot `F12` Hide Chat)
- **Zero Cross-Category Duplicates (`src/pages.rs`):**
  - Eliminated all 14 cross-category duplicate actions across the 7 gameplay categories (**136 unique slot assignments**, `0` cross-category repeats, `0` unknown XML IDs).
  - Placed **`Hide Chat` (`toggle_chat`, `F12`)** right on **On Foot Page 1** alongside `mobiGlas`, `Helmet On/Off`, `Wipe Helmet`, `MedPen` (tap `4`), `OxyPen Radial` (hold `4`), `Drink/Eat`, and `Flashlight` so distracting visor chat can be toggled off in one tap.
  - Replaced every removed duplicate with authentic category-native Star Citizen bindings (`Boost`, `Speed Limiter +/-`, `Accel Limiter +/-`, `Reset G-Meter`, `Aim Mode`, `Auto-Target`, `Launch Missile`, `Bomb Target`, `Secondary Weapon`, `Repool Ammo`, `Scan Target`, `Reset Salvage Gimbal`, `MFD Prev`, `Audio Channel`, `FoV Zoom+`, etc.).



### 2026-12-16 — v1.16.3 (Always Start on Home Page 1 on Profile Switch & Startup)
- **Serialized Profile Lifecycle Home Reset (`src/engine.rs`, `src/actions.rs`):**
  - Added `ProfileLifecycleState` (`live_slots`, `last_profile`, `reset_armed`) guarded by a `std::sync::Mutex` on `PluginEngine`, plus `note_slot_appeared()` (called at the top of `sync_slot_on_appear`) and `note_slot_disappeared()` (called across all 9 `will_disappear` handlers).
  - Guarantees that switching into the `"Linux Citizen"` profile (even from a profile like `"Default"` with zero Linux Citizen actions) or launching OpenDeck fresh ALWAYS resets `active_page` to `"home"` (Home Page 1) atomically before any key or dial loads — without ever interrupting normal virtual page flips or single-key edits!



### 2026-12-16 — v1.17.0 (Bulletproof Pre-Release Audit & Hardening — 4-Agent Verification Pass)
- **Rust Concurrency, State Safety & Performance (`src/engine.rs`, `src/actions.rs`, `src/pages.rs`):**
  - Fixed P0 potential Tokio deadlock in `handle_toggle_release()` by dropping the `DashMap` `RefMut` guard before awaiting `set_image`.
  - Added `page_flipped_on_down` guard across all 7 keypad actions so releasing a finger after a virtual page flip never fires the destination page's `key_up` or corrupts its `img_toggle` state; also unconditionally release live/macro holds in `execute_page_nav_key_up`.
  - Fixed `broadcast_virtual_page_change_inner`: corrected dial hold cleanup keys (`rot:{id}:left/right`), cleared `last_start_game_mode` & `page_dial_accum`, and handled standalone `StartGame` icon repainting on page flips.
  - Added `auto_end_pressed` tracking in `StartGame` so `img_toggle` never misfires if `StarCitizen.exe` exits in `<80ms`; added encoder UUID mismatch guards in `swap_virtual_slots` and `copy_virtual_slot_to_page`.
  - Added in-memory RAM cache (`VIRTUAL_PAGES_CACHE`) in `src/pages.rs` + `OnceLock` cache on `render_empty_virtual_slot_svg()`, eliminating idle disk I/O completely and speeding up page flips ~50×.
  - Upgraded `reload_binds()` to diff expected vs. current binds in place without `resolved_binds.clear()` (detecting reverted/removed overrides too), tuned `should_debounce()` from 150ms → 60ms, synchronized multi-stream audio mute toggles, clamped imported JSON page counts (`1..=20`), and sanitized AppImage relaunch env (`env -u APPIMAGE -u APPDIR -u ARGV0 -u OWD`) with PID-exit safety.
- **Keybind, Scancode & Starter Profile Accuracy (`src/keybinds.rs`, `src/input.rs`, `src/pages.rs`, `Star_Citizen_Default_Keybinds.md`, `Input_HTML/SC_Actions_Data.js`):**
  - Fixed `MouseY_Up`/`MouseY_Down` double-negation (`+100`/`-100`) and atomic `move_mouse(dx, dy)`; fixed continuous dial hold for Modifier+Scroll combos; added `mouse4`/`mouse5`, `mouse1_2`, `f13..f24`, `lwin`/`rwin`, `capslock`, `numlock`, `apps`, `tilde`, `np_decimal`, `np_equal`.
  - Fixed multi-`<rebind>` `parse_actionmaps()` blocks so an empty `<rebind input="kb1_ "/>` no longer discards a subsequent non-empty mouse/keyboard rebind in the same `<action>`.
  - Fixed 4 literal `\n` action names in `Star_Citizen_Default_Keybinds.md` & `SC_Actions_Data.js`, replaced Director-Mode-dependent `view_fov_in`/`view_restore_defaults` on Starter Social & Cam Page 2 with `headtrack_enabled`/`foip_recalibrate`, and switched hold-sensitive Starter actions (`v_dock_toggle_view`, `pl_exit`, `v_invoke_ping`, `pc_interaction_mode`, `v_power_throttle_up/down`, `turret_remote_exit`, `foip_viewownplayer`, MK.2/XL `v_master_mode_cycle_long`) to live `"hold"` mode.
  - Added automated `#[cfg(test)]` Rust unit test suite (`cargo test --offline`, 7/7 passing) validating every single bound action across all 667 Star Citizen catalog rows, all Starter Profile actions, `split_key_sequence`, `map_label_to_info`, multi-`<rebind>` XML parsing, and `LC_ALL=C` `sensors` parsing.
- **Cross-Distro Linux Hardening (`src/paths.rs`, `src/picker.rs`, `src/audio_control.rs`, `src/stats.rs`, `Input_HTML/tabs/Permissions.html`, `Dependencies.html`):**
  - Fixed `LC_ALL=C` `sensors` parser (`+54.0°C` and `+54.0 C`), blank-line chip reset, `Package id 0`/`Tctl` preservation, dGPU vs iGPU sysfs isolation, `/proc`-only native SC detection, `Game.log` skip once cached, and `GB/s` formatting.
  - Fixed PulseAudio 15 `%` token parsing, Flatpak `host_command_exists`, Flatpak `/run/host/etc/os-release` fallback, NixOS/Flatpak icon paths, `${HOME}`/`~` expansion, `crashhandler`/shell exclusion in `find_running_sc_process`, and `ashpd` portal fallback if `current_folder` fails.
  - Wrapped Permissions terminal commands in `sh -c '...'` with `groupadd -r input` fallback (100% compatible with `fish`, `bash`, and `zsh`), added `udevadm` reload/trigger and a NixOS `configuration.nix` hint row, and synced `Dependencies.html` install commands on cached global scans too.
- **Frontend UI, Tooltips, Logging, Theme & Packaging (`Input_HTML/**`, `README.md`, `manifest.json`, `Cargo.toml`, `.github/workflows/release.yml`):**
  - Added missing `.dm-confirm-bar` CSS in `Page_Nav.html`, replaced native `window.confirm()` in `DebugLog.html` with inline two-click confirmation, fixed dual-Shift highlight & load-time Shift/Caps state, fixed modal keyboard casing & ASCII `-`, added HTML escaping & `Num*` labels, wired `SettingsManager.logToPlugin` across Page Navigator & Deck Map, added comprehensive tooltips across all PIs/keyboards/Statistics cards/modals, bumped tiny sub-`10px` labels to `10px`, unified all cache-busters to `?v=1170`, updated `README.md` with install steps + NixOS + troubleshooting, hardened `.github/workflows/release.yml`, and normalized public release version to **`1.2`** (`v1.2` GitHub release following `v1.0` -> `v1.1`).

