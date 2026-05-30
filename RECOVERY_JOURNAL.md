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
