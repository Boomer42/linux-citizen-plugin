# Linux Citizen — Star Citizen OpenDeck Plugin (`v1.2`)

A native Linux tactical cockpit plugin for **Star Citizen** on **OpenDeck** — built as a 100% static musl binary with zero glibc version lock-in so it runs out of the box on **Ubuntu 22.04/24.04**, **Linux Mint**, **Pop!_OS**, **Debian 12+**, **Fedora Workstation / Atomic Silverblue / Kinoite / Bazzite / Aurora**, **Arch / CachyOS / SteamOS**, **openSUSE Leap / Tumbleweed**, **NixOS**, **Flatpak**, and **AppImage** (Wayland & X11). Built in pure Rust with low-latency `/dev/uinput` hardware scancodes, live `actionmaps.xml` syncing, dynamic SVG telemetry, and a clean **Dual-Tab Studio** Slate-Navy UI with custom geometric vector HUD icons (zero OS emojis).

---

## Features (9 Deck Actions)

- **Page Navigator, Visual Deck Map & Auto-Created `"Linux Citizen"` Profile:**
  - **Automatic Hardware-Adaptive Starter Profile:** On first OpenDeck launch (if missing), Linux Citizen automatically creates a dedicated **`Linux Citizen`** OpenDeck profile sized to your exact hardware (Pedal, Mini 6-key, Stream Deck+ / Neo 8-key, MK.2 15-key, XL 32-key, or Loupedeck/dial pads) with a ready-to-fly **Star Citizen Pilot Starter Pack** — featuring **Home Page 1** dedicated to **7 zero-duplicate multi-page Star Citizen categories** (**Flying**, **Combat**, **On Foot**, **Industrial**, **Ship Ops**, **Turrets**, **Social & Cam** — 136 unique verified SC 4.x bindings including `F12` Hide Chat and automatic live `Hold` mode on hold-sensitive bindings) plus the smart **Start ⇄ End Star Citizen** key, **Home Page 2** dedicated to an **8-tile Live Statistics dashboard** (CPU, CPU Temp, GPU Load, GPU Temp, GPU VRAM, RAM, Sys Temp, Network), Master/Mic/Star Citizen audio dials, and **Page Dial Control pre-configured on Dial 4** (`Current Category`, 3 clicks/page, Wrap Around OFF, Push = Go Home) so dial decks drop Home/Prev/Next keys entirely and unlock 100% of physical keys (`8/8` on Stream Deck+) — **never touching `Default` or any other profile**. Switching into `Linux Citizen` or launching OpenDeck always lands cleanly on **Home Page 1**.
  - **In-Plugin Virtual Pages (`<2ms` flip, zero restart):** Organize unlimited multi-page categories (`Home` 1–20 pages + any Suggested or Custom category 1–20 pages) inside `linux_citizen_pages.json`. Pin favorite keys & dials across all pages with one click; pinned `Prev`/`Next` arrows automatically yield their spots on 1-page screens so no key is wasted.
  - **Visual Virtual Deck Map (`Map` button):** Inspect every virtual page in your exact physical hardware grid, **60fps FLIP drag-and-drop** swap keys & dials (carrying exact IDs & settings), Copy to Page, Pin/Clear remotely, Backup/Restore JSON, load Starter/Blank presets in `<50ms`, or opt-in **`+ Fill Empty`** on existing profiles.
  - **Zero-Duplication Action Host & Universal Morphing:** Any blank Page Navigator slot (or cleared standalone button) lets you plug in any real Linux Citizen action for *that page only* — mounting the real settings UI and Rust handlers with zero duplicate code.

- **Citizen Key Bind:** Search 667 official Star Citizen actions, auto-synced every 5 seconds with your in-game `actionmaps.xml` (falling back automatically to `Star_Citizen_Default_Keybinds.md`). Automatically assigns crisp **Style 5 OLED Minimal** Default and frosted-white Pressed icons for every action, supports inline **Tap**, **Hold (Live)**, and **Timed Hold** modes, plus 1-click **LIVE / PTU / EPTU / TECH-PREVIEW** channel switching.
- **Custom Key Bind:** Full 16-column virtual keyboard + mouse trigger picker with true Linux Numpad (`KEY_KP*`, including `n+`), inline **Tap / Hold / Timed** press modes, and custom Default / Pressed / Toggle icons.
- **Custom Group Bind:** Multi-step macro builder with **60fps FLIP drag-and-drop** reordering, independent per-step **Tap / Hold / Timed** press modes, and a **Text/Cmd** step type with filtered Star Citizen console presets (`r_DisplayInfo 1/2/3/0`, `r_DisplaySessionInfo`, `r_VSync`, `sys_MaxFPS`, `quit`) and quick chat/emote callouts (`o7`, `/salute`, `/wave`).
- **Custom Dial Control:** Turn any rotary encoder into a **1x–10x Mouse Scroll Wheel**, **Custom Left / Right Keybinds** (with smooth continuous-rotation Hold + mutually exclusive Dial Press / Dial Toggle), or **Page Dial Control** (twist to scrub **All Pages**, **Current Category**, or **Categories Only** with configurable **1–6 Clicks/Page Sensitivity**, optional Wrap Around & Reverse Direction, press for **Go Home** / **Next Category** / **Disabled**, and a live Style 5 OLED category glyph & page counter display!).
- **Volume Dial Control:** Bind any PipeWire / PulseAudio app (Spotify, Discord, Firefox, plus deep Wine/LUG/Proton **Star Citizen & RSI Launcher** process-tree detection), output device (**`(Master) Default System Output`** + speakers/headsets), or microphone (**`(Mic) Default Microphone`** + hardware mics) to a physical dial for gain/volume control and press-to-mute, with **live auto-reconnect & greyed-out `OFFLINE` state**, a **15-icon WYSIWYG OLED Audio & Mic Icon dropdown**, automatic desktop icons, and custom icon uploads.
- **Live Statistics:** Real-time giant-typography (`2–3×` larger) dynamic SVG telemetry for CPU load/temp, GPU load/temp/VRAM (NVIDIA via `nvidia-smi` + pure-Rust AMD `/sys/class/drm` metrics + Intel thermal/VRAM where exposed by the kernel), System/MB temp (pure-Rust `/sys/class/hwmon` fallback), RAM, Disk I/O, Network bandwidth (up to `GB/s`), Internet & SC Server Ping, and Uptime — with Cyan → Amber → Red thermal/load alert color shifting, **click-to-display** telemetry squares with Glow Green **`ON KEY`** highlight, and **60fps FLIP drag-reordering**.
- **Start Star Citizen (Smart Start ⇄ End Key):** Launches your Star Citizen prefix automatically via your detected LUG / Lutris Wine runner (with duplicate-launch protection), OR edit the command inline to launch via **LUG Helper**, **Lutris**, **Bottles**, **Steam/Proton**, or `gamemoderun`. By default (`Auto-switch to End Star Citizen while running`), the same physical key automatically morphs its OLED icon and press action into **End Star Citizen** while `StarCitizen.exe` is running, then reverts to **Start Star Citizen** once the game exits!
- **End Star Citizen:** Emergency terminator (`pkill -9 -if 'StarCitizen\.exe'`) with an editable command box, live running-state badge, and auto-assigned **OLED Minimal Penguin** Default & frosted-white Pressed icons.

### Dual-Tab Studio & Settings Overlay
- **Action / Appearance Dual-Tab Studio:** Every action features a clean **Action | Appearance** header with a live **34×34 WYSIWYG Key Preview**, **Pin** toggle, and dedicated **Appearance** drop-zone cards (**Default / Pressed / Toggle**) with **Pick / Restore / Clear** buttons — powered by pure-Rust **XDG Desktop Portal (`ashpd`)** with automatic fallback to `kdialog`, `zenity`, and `yad`.
- **8-Tab Left Icon Rail Settings Studio:** Click the animated Gear button on any action to open **Slot**, **Global**, **Key Map**, **Perms**, **Deps**, **Flatpak**, **Logs**, and **About**, with bright yellow **`!`** setup badges that clear live once configured.
- **Key Map Tab:** Interactive proportional keyboard & mouse diagram with live search-to-highlight, category filtering, and an expandable Bound-Actions drawer showing every resolved Star Citizen keybind.
- **Live Debug Log & Support Bundle:** Auto-live `[UI]` vs. `[BACKEND]` event log with rolling 7-day / 100 MB retention and 1-click **Copy** privacy-safe Support Report (`$HOME` automatically redacted).

---

## Installation & Permissions Setup

### 0. Download & Install the Plugin
1. Download the latest `Linux_Citizen_Plugin_vX.Y.Z.tar.gz` from [GitHub Releases](https://github.com/Boomer42/linux-citizen-plugin/releases).
2. Quit OpenDeck completely (including its system tray icon).
3. Extract into your OpenDeck plugins directory:
   - **Native / AppImage OpenDeck:**
     ```bash
     mkdir -p ~/.config/opendeck/plugins
     tar -xzf Linux_Citizen_Plugin_*.tar.gz -C ~/.config/opendeck/plugins/
     ```
   - **Flatpak OpenDeck:**
     ```bash
     mkdir -p ~/.var/app/me.amankhanna.opendeck/config/opendeck/plugins
     tar -xzf Linux_Citizen_Plugin_*.tar.gz -C ~/.var/app/me.amankhanna.opendeck/config/opendeck/plugins/
     ```
4. Launch OpenDeck — on first startup, Linux Citizen automatically generates a hardware-matched **`Linux Citizen`** profile without modifying your `Default` profile!

Linux Citizen uses Linux's `/dev/uinput` virtual input driver so keybinds work natively on **Wayland** and **X11** without X11-only hacks.

### 1. Native Linux OpenDeck Permissions (bash, zsh & fish compatible)
Run the **All-in-One Setup** command (also 1-click copyable inside **Settings → Permissions**):

```bash
sh -c 'sudo modprobe uinput && echo uinput | sudo tee /etc/modules-load.d/uinput.conf >/dev/null && (grep -q "^input:" /etc/group || grep "^input:" /usr/lib/group | sudo tee -a /etc/group >/dev/null || sudo groupadd -r input) && sudo usermod -aG input "$USER" && echo "KERNEL==\"uinput\", MODE=\"0660\", GROUP=\"input\", TAG+=\"uaccess\", OPTIONS+=\"static_node=uinput\"" | sudo tee /etc/udev/rules.d/99-uinput.rules >/dev/null && sudo udevadm control --reload-rules && sudo udevadm trigger --subsystem-match=misc --sysname-match=uinput'
```

*(Works across `bash`, `zsh`, and `fish` on Debian/Ubuntu/Mint, Arch/CachyOS, Fedora Workstation & Atomic Silverblue/Bazzite, and openSUSE — `TAG+="uaccess"` grants instant `/dev/uinput` access on most distros without even logging out!)*

**NixOS Users:** Add the following to `/etc/nixos/configuration.nix` and run `sudo nixos-rebuild switch`:
```nix
hardware.uinput.enable = true;
users.users.<your-username>.extraGroups = [ "input" ];
```

### 2. Flatpak OpenDeck Users
Linux Citizen automatically detects Flatpak (`/.flatpak-info`) and provides a dedicated **Settings → Flatpak** tab with both **Flatseal / KDE GUI** and **Terminal** instructions.

- **Via Flatseal (or KDE System Settings → Flatpak Permissions):**
  1. Select **OpenDeck** (`me.amankhanna.opendeck`).
  2. Under **Device**, toggle ON **All devices (e.g. webcam)** (`device=all`) for `/dev/uinput`.
  3. Under **Session Bus → Talks**, add `org.freedesktop.Flatpak` so custom Start/End commands can run via `flatpak-spawn --host`.
  4. *(Optional)* Under **Filesystem → Other files**, add your Star Citizen drive/folder if it lives on a secondary mount.
  5. Fully quit (including tray icon) and restart OpenDeck.

- **Via Terminal:**
  ```bash
  flatpak override --user --device=all --talk-name=org.freedesktop.Flatpak me.amankhanna.opendeck
  ```
  *(Once enabled, Linux Citizen automatically bridges Start/End Star Citizen, game detection, and Volume Dial Control to your host OS via `flatpak-spawn --host`.)*

### 3. Global Setup (Auto-Discovery & Smart Paths)
On first launch, Linux Citizen checks common Linux Star Citizen paths (**LUG Helper** `~/.config/starcitizen-lug/config`, **Lutris** native & Flatpak, **Bottles** native & Flatpak, **Heroic**, **Steam/Proton** `compatdata`, and `~/.wine`) and scans both lowercase `user/client` and legacy `USER/Client` on case-sensitive filesystems. If your game lives on a custom drive:
1. Click the **`⚙️` Gear Icon** on any action and open the **Global** tab.
2. Click **BROWSE** next to **Install Root** (or paste the folder path and press `Enter`).
3. Smart Path discovery locates `drive_c`, `RSI Launcher.exe`, and `actionmaps.xml`, and lets you switch between **LIVE / PTU / EPTU / TECH-PREVIEW** in one click.

### 4. Customizing Default Keybinds
You can edit `Star_Citizen_Default_Keybinds.md` in any text editor to add or adjust fallback bindings — the plugin parses it dynamically on startup.

---

## Troubleshooting
- **Key presses aren't registering in Star Citizen:** Open **Settings → Permissions** and click **TEST**. If `/dev/uinput` reports unavailable, run the All-in-One command above (or grant Flatpak `--device=all`) and log out/in once if your user was newly added to the `input` group.
- **Volume Dial shows `OFFLINE` for Star Citizen or a browser:** Volume Dial Control automatically grey-outs while an app has no active PipeWire/PulseAudio audio stream and reconnects live within 2.5 seconds once the app produces audio. Confirm `pactl` is installed in **Settings → Dependencies**.
- **File Picker button doesn't open:** Linux Citizen uses XDG Desktop Portal (`ashpd`) first, then falls back to `kdialog`, `zenity`, or `yad`. Check **Settings → Dependencies** for a 1-click install command for your distro, or paste paths directly and press `Enter`.
- **Sharing a Bug Report:** Open **Settings → Logs** and click **Copy** — it generates a privacy-safe Support Bundle (with your home directory automatically redacted).

---

## Technical Architecture
- **Backend:** Pure Rust (`openaction`, `mouse-keyboard-input`, `ashpd` / `zbus`, `tokio`, `dashmap`) compiled statically via `x86_64-unknown-linux-musl` in CI with zero glibc/GTK/Qt/libdbus dynamic library dependencies, backed by an automated `cargo test` suite validating all 667 Star Citizen keybinds and scancode mappings.
- **Virtual Pages Engine:** In-memory RAM-cached `VirtualPagesStore` with atomic writes to `linux_citizen_pages.json` (`<1ms` page flips, zero idle disk I/O).
- **Audio & Localization:** Automatic `pactl -f json` + PulseAudio 15 plain-text fallback (Ubuntu 22.04 / Mint 21 / Pop!_OS 22.04), `$XDG_DATA_DIRS` + NixOS/Flatpak icon search paths, and `LC_ALL=C` command isolation so non-English locales parse cleanly.
- **Telemetry:** Direct Linux kernel reads (`/proc/stat`, `/proc/meminfo`, `/proc/diskstats`, `/proc/net/dev`, `/sys/class/hwmon`, `/sys/class/thermal`, `/sys/class/drm`) with automatic fallback if `sensors`, `ping`, or `pgrep` aren't installed.
- **Frontend:** Dual-Tab Studio Slate-Navy HTML5/CSS/JS UI with custom vector HUD icons (`HUD_Icons.js`), 60fps FLIP drag-and-drop (`Smooth_Drag.js`), and dynamic Style 5 OLED SVG/PNG deck icons.

**Developed by Boomer42**
*Fly safe, Citizen.*
