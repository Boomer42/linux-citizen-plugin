# Linux Citizen — Star Citizen OpenDeck Plugin (`v1.2`)

Turn your Stream Deck (or any OpenDeck-compatible controller) into a dedicated **Star Citizen** cockpit on Linux — built to work out of the box across **Ubuntu, Mint, Pop!_OS, Debian, Fedora, Bazzite, Arch, CachyOS, SteamOS, openSUSE, NixOS, Flatpak, and AppImage** on both **Wayland and X11**.

---

## Features

### Ready-to-Fly Starter Setup
- **Auto-Created "Linux Citizen" Profile:** On first launch, the plugin creates a dedicated **`Linux Citizen`** profile sized to your exact deck (Mini, Stream Deck+, MK.2, XL, Pedal, or Loupedeck) — **never touching your `Default` profile**.
  - **Home Page 1:** 7 organized Star Citizen categories (**Flying**, **Combat**, **On Foot**, **Industrial**, **Ship Ops**, **Turrets**, **Social & Cam**) packed with 136 ready-to-use controls (plus a quick **Start / End Star Citizen** key).
  - **Home Page 2:** An 8-tile live PC & game stats dashboard (CPU, GPU, VRAM, temps, RAM, and network).
  - **Dials (on dial decks):** Master Volume, Microphone, Star Citizen Audio, and a **Page Dial** on Dial 4 so you can twist through pages and press to jump Home.
- **Instant Virtual Pages & Deck Map:** Switch between multi-page categories instantly with no OpenDeck restarts. Pin favorite buttons or dials so they stay visible on every page, or open the **Deck Map** to drag-and-drop buttons around, copy keys across pages, and back up/restore your layout.

### Deck Actions (9 Included)
- **Page Navigator:** Build your own Home pages and custom categories (up to 20 pages each), flip forward/back, or assign any Linux Citizen action onto a button for that page only.
- **Citizen Key Bind:** Pick from all **667 official Star Citizen actions** — automatically stays in sync with your in-game keybinds (with instant **LIVE / PTU / EPTU** switching), generates matching dark OLED icons, and supports **Tap**, **Hold**, or **Timed Hold** presses.
- **Custom Key Bind:** Click keys on an on-screen keyboard and mouse diagram (including full Numpad support) to bind any custom shortcut, with **Tap**, **Hold**, or **Timed Hold** modes.
- **Custom Group Bind (Macros):** Chain multiple keybinds, delays, Star Citizen console commands (like `r_DisplayInfo 1` for FPS), or quick chat callouts & emotes (`o7`, `/salute`, `/wave`) onto one button, with drag-and-drop reordering.
- **Custom Dial Control:** Turn any physical dial into:
  - **Page Dial Control** — twist to flip pages (with adjustable sensitivity) and press to jump Home.
  - **Mouse Scroll Wheel** — smooth adjustable scroll speed.
  - **Custom Keybinds** — bind left twist, right twist, dial press, or toggle hold to any key or Star Citizen action.
- **Volume Dial Control:** Control volume and press-to-mute for **Master Output**, **Microphones**, or individual apps like **Star Citizen**, **Discord**, **Spotify**, and **Firefox**. Automatically greys out as **OFFLINE** when an app closes and reconnects the moment you reopen it, with 15 crisp audio/mic dial icons to choose from.
- **Live Statistics:** Put big, easy-to-read live telemetry right on your deck keys — **CPU**, **GPU Load/Temp/VRAM**, **System Temp**, **RAM**, **Network Speed**, **Internet & SC Server Ping**, **Disk I/O**, and **Session Uptime**. Colors automatically shift from cyan to amber to red if temps or ping spike, and clicking any stat tile switches your key immediately.
- **Start Star Citizen (Smart Start / End Key):** Launches Star Citizen with one press (supports LUG Helper, Lutris, Bottles, Steam/Proton, or your own custom command) and prevents accidental double-launches. While the game is running, the same key automatically switches to **End Star Citizen** so you can close it from the same spot.
- **End Star Citizen:** Dedicated one-press emergency close button for a frozen Star Citizen client, with a live running/stopped indicator.

### Easy Customization & Built-In Diagnostics
- **Per-Key Appearance Tab:** Pick, drag-and-drop, or restore custom **Default**, **Pressed**, and **Toggle** icons on any button or dial with a live preview.
- **Interactive Key Map:** Visually inspect your Star Citizen keyboard & mouse bindings and search to highlight any key.
- **Built-In Setup Helper:** One-click copyable commands for Linux permissions, missing tools, and Flatpak setup, plus a live debug log with a 1-click privacy-safe bug report copy button.

---

## Installation & Permissions Setup

### 0. Download & Install the Plugin
- **Easy 1-Click Install (Recommended):** Download `com.linuxcitizen.starcitizen.streamDeckPlugin` from [GitHub Releases](https://github.com/Boomer42/linux-citizen-plugin/releases), then open **OpenDeck → Settings → Plugins → Install from file** and select it.
- **Manual Terminal Install (`.tar.gz`):**
  1. Download the latest `Linux_Citizen_Plugin_vX.Y.tar.gz` from [GitHub Releases](https://github.com/Boomer42/linux-citizen-plugin/releases).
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
