//! =========================================================================================
//! src/picker.rs — UNIVERSAL LINUX FILE, FOLDER & IMAGE PICKER (FEDORA / FLATPAK / ALL DISTROS)
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! Different Linux distros include different file dialog tools (Fedora Workstation & Flatpak
//! use XDG Desktop Portal, KDE uses `kdialog`, older GNOME uses `zenity`, XFCE often uses `yad`).
//! This file tries them in smart order so clicking BROWSE, XML, or custom icon buttons works
//! out-of-the-box on Fedora, Bazzite, Silverblue, CachyOS, Arch, Ubuntu, Mint, and Flatpak—
//! with zero extra packages required!
//!
//! FOR FUTURE AIs:
//! - Priority order:
//!     1. `org.freedesktop.portal.FileChooser` via pure-Rust `ashpd` (`zbus` + `tokio`) — keeps a
//!        real persistent D-Bus session connection open until the user chooses or cancels, with zero
//!        GTK/Qt dynamic C library dependencies!
//!     2. `kdialog` (KDE Plasma native).
//!     3. `zenity` (GNOME / GTK native).
//!     4. `yad` (lightweight GTK fallback).
//! - Distinguishes `PickerOutcome::Cancelled` (user closed the dialog on purpose — STOP!) from
//!   `PickerOutcome::Unavailable` (tool missing/failed — try next fallback!).
//! - Uses a global `PICKER_OPEN` atomic RAII guard so rapid double-clicks cannot stack dialogs.
//! - Callers in `src/engine.rs` MUST spawn `open_native_picker()` inside `tokio::spawn(...)` so
//!   the OpenDeck WebSocket message loop stays responsive while a dialog is open.

use crate::paths::{find_in_path, log_event};
use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};
use ashpd::desktop::ResponseError;
use base64::{engine::general_purpose, Engine as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::process::Command;

static PICKER_OPEN: AtomicBool = AtomicBool::new(false);

struct PickerGuard;
impl Drop for PickerGuard {
    fn drop(&mut self) {
        PICKER_OPEN.store(false, Ordering::Release);
    }
}

/// What kind of item we are asking the user to choose.
#[derive(Clone, Copy, Debug)]
pub enum PickerKind {
    /// Star Citizen Install Root directory.
    Folder,
    /// Star Citizen `actionmaps.xml` file.
    XmlFile,
    /// Custom button/dial icon image (PNG, JPG, WebP, GIF, SVG).
    ImageFile,
}

/// Outcome of a single picker backend attempt.
#[derive(Debug)]
pub enum PickerOutcome {
    /// User picked a valid filesystem path.
    Selected(String),
    /// Dialog opened cleanly, and the user clicked Cancel / closed it (do NOT chain fallbacks!).
    Cancelled,
    /// This picker backend is missing or could not run (safe to try the next fallback).
    Unavailable,
}

/// Checks whether the XDG Desktop Portal service (`org.freedesktop.portal.Desktop`)
/// is running or activatable on the user's D-Bus session bus (true on Fedora Workstation,
/// Silverblue, Bazzite, KDE Plasma, Ubuntu, Arch/CachyOS, and Flatpak).
pub async fn check_xdg_portal_available() -> bool {
    let probe = async {
        let conn = ashpd::zbus::Connection::session().await.ok()?;
        let dbus = ashpd::zbus::fdo::DBusProxy::new(&conn).await.ok()?;
        let bus_name: ashpd::zbus::names::BusName<'_> =
            "org.freedesktop.portal.Desktop".try_into().ok()?;
        if dbus.name_has_owner(bus_name).await.unwrap_or(false) {
            return Some(true);
        }
        let activatable = dbus.list_activatable_names().await.unwrap_or_default();
        Some(
            activatable
                .iter()
                .any(|n| n.as_str() == "org.freedesktop.portal.Desktop"),
        )
    };
    tokio::time::timeout(Duration::from_secs(2), probe)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// Opens the best available Linux file/folder/image dialog using the universal fallback chain:
/// XDG Desktop Portal (`ashpd`) -> `kdialog` -> `zenity` -> `yad`.
pub async fn open_native_picker(kind: PickerKind) -> PickerOutcome {
    if PICKER_OPEN
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        log_event("BACKEND", "FILE", "INFO", "File picker already open; ignoring duplicate request.");
        return PickerOutcome::Cancelled;
    }
    let _guard = PickerGuard;

    // 1. Native XDG Desktop Portal via pure-Rust `ashpd` (Fedora GNOME, Silverblue, Bazzite, KDE, Ubuntu, Arch & Flatpak!)
    match try_xdg_portal(kind).await {
        PickerOutcome::Selected(p) => {
            log_event("BACKEND", "FILE", "INFO", &format!("XDG Portal selected ({:?}): {}", kind, p));
            return PickerOutcome::Selected(p);
        }
        PickerOutcome::Cancelled => {
            log_event("BACKEND", "FILE", "INFO", &format!("XDG Portal cancelled by user ({:?}).", kind));
            return PickerOutcome::Cancelled;
        }
        PickerOutcome::Unavailable => {}
    }

    // 2. KDE Plasma native `kdialog`
    match try_kdialog(kind).await {
        PickerOutcome::Selected(p) => {
            log_event("BACKEND", "FILE", "INFO", &format!("kdialog selected ({:?}): {}", kind, p));
            return PickerOutcome::Selected(p);
        }
        PickerOutcome::Cancelled => return PickerOutcome::Cancelled,
        PickerOutcome::Unavailable => {}
    }

    // 3. GNOME / GTK `zenity`
    match try_zenity(kind).await {
        PickerOutcome::Selected(p) => {
            log_event("BACKEND", "FILE", "INFO", &format!("zenity selected ({:?}): {}", kind, p));
            return PickerOutcome::Selected(p);
        }
        PickerOutcome::Cancelled => return PickerOutcome::Cancelled,
        PickerOutcome::Unavailable => {}
    }

    // 4. Lightweight GTK `yad`
    match try_yad(kind).await {
        PickerOutcome::Selected(p) => {
            log_event("BACKEND", "FILE", "INFO", &format!("yad selected ({:?}): {}", kind, p));
            return PickerOutcome::Selected(p);
        }
        PickerOutcome::Cancelled => return PickerOutcome::Cancelled,
        PickerOutcome::Unavailable => {}
    }

    log_event(
        "BACKEND",
        "FILE",
        "WARN",
        "No Linux file picker available (xdg-desktop-portal, kdialog, zenity, yad all unavailable). User can paste path directly or drag-and-drop icons.",
    );
    PickerOutcome::Unavailable
}

/// Opens the native desktop file chooser via `org.freedesktop.portal.FileChooser` (`ashpd`).
async fn try_xdg_portal(kind: PickerKind) -> PickerOutcome {
    let build_req = || match kind {
        PickerKind::Folder => SelectedFiles::open_file()
            .title("Select Star Citizen Install Root")
            .modal(true)
            .directory(true),
        PickerKind::XmlFile => SelectedFiles::open_file()
            .title("Select Star Citizen actionmaps.xml")
            .modal(true)
            .filter(FileFilter::new("Star Citizen XML").glob("*.xml"))
            .filter(FileFilter::new("All Files").glob("*")),
        PickerKind::ImageFile => SelectedFiles::open_file()
            .title("Select Custom Button Icon")
            .modal(true)
            .filter(
                FileFilter::new("Images")
                    .glob("*.png")
                    .glob("*.jpg")
                    .glob("*.jpeg")
                    .glob("*.webp")
                    .glob("*.gif")
                    .glob("*.svg"),
            )
            .filter(FileFilter::new("All Files").glob("*")),
    };

    let req = if let Some(home) = dirs::home_dir() {
        build_req().current_folder(&home).unwrap_or_else(|_| build_req())
    } else {
        build_req()
    };

    let request = match req.send().await {
        Ok(r) => r,
        Err(e) => {
            log_event(
                "BACKEND",
                "FILE",
                "WARN",
                &format!("XDG Portal open_file unavailable ({:?}); falling back to CLI picker.", e),
            );
            return PickerOutcome::Unavailable;
        }
    };

    match request.response() {
        Ok(selected) => {
            if let Some(uri) = selected.uris().first() {
                if let Ok(path_buf) = uri.to_file_path() {
                    return PickerOutcome::Selected(path_buf.to_string_lossy().into_owned());
                }
            }
            PickerOutcome::Cancelled
        }
        Err(ashpd::Error::Response(ResponseError::Cancelled))
        | Err(ashpd::Error::Portal(ashpd::PortalError::Cancelled(_))) => PickerOutcome::Cancelled,
        Err(e) => {
            log_event(
                "BACKEND",
                "FILE",
                "WARN",
                &format!("XDG Portal response error ({:?}); falling back to CLI picker.", e),
            );
            PickerOutcome::Unavailable
        }
    }
}

async fn try_kdialog(kind: PickerKind) -> PickerOutcome {
    if find_in_path("kdialog").is_none() {
        return PickerOutcome::Unavailable;
    }

    let start_dir = dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());

    let out = match kind {
        PickerKind::Folder => {
            Command::new("kdialog")
                .args(["--getexistingdirectory", &start_dir, "--title", "Select Star Citizen Install Root"])
                .output()
                .await
        }
        PickerKind::XmlFile => {
            Command::new("kdialog")
                .args(["--getopenfilename", &start_dir, "actionmaps.xml|Star Citizen XML (*.xml)"])
                .output()
                .await
        }
        PickerKind::ImageFile => {
            Command::new("kdialog")
                .args([
                    "--getopenfilename",
                    &start_dir,
                    "*.png *.jpg *.jpeg *.webp *.gif *.svg|Image Files",
                ])
                .output()
                .await
        }
    };

    parse_cli_picker_output(out)
}

async fn try_zenity(kind: PickerKind) -> PickerOutcome {
    if find_in_path("zenity").is_none() {
        return PickerOutcome::Unavailable;
    }

    let out = match kind {
        PickerKind::Folder => {
            Command::new("zenity")
                .args(["--file-selection", "--directory", "--title=Select Star Citizen Install Root"])
                .output()
                .await
        }
        PickerKind::XmlFile => {
            Command::new("zenity")
                .args([
                    "--file-selection",
                    "--title=Select Star Citizen actionmaps.xml",
                    "--file-filter=XML files | *.xml",
                ])
                .output()
                .await
        }
        PickerKind::ImageFile => {
            Command::new("zenity")
                .args([
                    "--file-selection",
                    "--title=Select Custom Button Icon",
                    "--file-filter=Images | *.png *.jpg *.jpeg *.webp *.gif *.svg",
                ])
                .output()
                .await
        }
    };

    parse_cli_picker_output(out)
}

async fn try_yad(kind: PickerKind) -> PickerOutcome {
    if find_in_path("yad").is_none() {
        return PickerOutcome::Unavailable;
    }

    let out = match kind {
        PickerKind::Folder => {
            Command::new("yad")
                .args(["--file", "--directory", "--title=Select Star Citizen Install Root"])
                .output()
                .await
        }
        PickerKind::XmlFile => {
            Command::new("yad")
                .args(["--file", "--title=Select Star Citizen actionmaps.xml", "--file-filter=*.xml"])
                .output()
                .await
        }
        PickerKind::ImageFile => {
            Command::new("yad")
                .args([
                    "--file",
                    "--title=Select Custom Button Icon",
                    "--file-filter=Images | *.png *.jpg *.jpeg *.webp *.gif *.svg",
                ])
                .output()
                .await
        }
    };

    parse_cli_picker_output(out)
}

fn parse_cli_picker_output(res: std::io::Result<std::process::Output>) -> PickerOutcome {
    match res {
        Ok(o) if o.status.success() => {
            let path = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if path.is_empty() {
                PickerOutcome::Cancelled
            } else {
                PickerOutcome::Selected(path)
            }
        }
        Ok(o) => {
            // Exit status 1 is standard "user clicked Cancel" in kdialog/zenity/yad.
            if o.status.code() == Some(1) {
                PickerOutcome::Cancelled
            } else {
                PickerOutcome::Unavailable
            }
        }
        Err(_) => PickerOutcome::Unavailable,
    }
}

/// Reads an image file from disk (up to 15 MB) and returns `(filename, data_uri)` ready for the UI canvas.
pub fn read_image_as_data_uri(path: &str) -> Result<(String, String), String> {
    let p = std::path::Path::new(path);
    let meta = std::fs::metadata(p).map_err(|e| format!("Cannot read image metadata: {}", e))?;
    if meta.len() > 15 * 1024 * 1024 {
        return Err("Image exceeds 15 MB limit.".to_string());
    }
    let bytes = std::fs::read(p).map_err(|e| format!("Cannot read image file: {}", e))?;
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    let filename = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("icon")
        .to_string();
    let uri = format!("data:{};base64,{}", mime, general_purpose::STANDARD.encode(&bytes));
    Ok((filename, uri))
}
