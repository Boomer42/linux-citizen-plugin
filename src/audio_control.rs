// src/audio_control.rs

use serde::{Serialize, Deserialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub index: u32,
    pub name: String,
    pub volume_percent: f32,
    pub is_master: bool,
    pub is_muted: bool,
    pub icon_uri: Option<String>,
}

fn extract_real_icon(binary: &str) -> Option<String> {
    let bin = binary.to_lowercase();
    let mut names_to_check = vec![bin.clone()];
    // Add common aliases
    if bin.contains("firefox") { names_to_check.push("firefox".into()); }
    if bin.contains("spotify") { names_to_check.push("spotify".into()); }
    if bin.contains("chrome") { names_to_check.push("google-chrome".into()); }
    if bin.contains("brave") { names_to_check.push("brave-browser".into()); }
    if bin.contains("discord") { names_to_check.push("discord".into()); }
    if bin.contains("obs") { names_to_check.push("obs".into()); }
    
    let mut search_dirs: Vec<String> = Vec::new();
    if let Some(data_dir) = dirs::data_local_dir() {
        for sub in ["icons/hicolor/scalable/apps", "icons/hicolor/128x128/apps", "icons/hicolor/64x64/apps"] {
            search_dirs.push(data_dir.join(sub).to_string_lossy().to_string());
        }
    }
    for dir in [
        "/usr/share/icons/hicolor/scalable/apps",
        "/usr/share/icons/hicolor/128x128/apps",
        "/usr/share/icons/hicolor/64x64/apps",
        "/usr/share/icons/hicolor/48x48/apps",
        "/usr/share/icons/breeze/apps/48",
        "/usr/share/icons/Adwaita/scalable/apps",
        "/usr/share/pixmaps",
    ] {
        search_dirs.push(dir.to_string());
    }

    for name in names_to_check {
        for dir in &search_dirs {
            for ext in ["svg", "png"] {
                let path = format!("{}/{}.{}", dir, name, ext);
                if let Ok(bytes) = std::fs::read(&path) {
                    use base64::{Engine as _, engine::general_purpose};
                    let b64 = general_purpose::STANDARD.encode(&bytes);
                    let mime = if ext == "svg" { "image/svg+xml" } else { "image/png" };
                    return Some(format!("data:{};base64,{}", mime, b64));
                }
            }
        }
    }
    None
}

pub fn list_playing_applications() -> Result<Vec<AppInfo>, String> {
    let mut app_infos = Vec::new();
    
    // Add Master Volume using pactl json
    if let Ok(out) = Command::new("pactl").arg("-f").arg("json").arg("list").arg("sinks").output() {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            if let Some(arr) = json.as_array() {
                for sink in arr {
                    // We just want the default sink, but pactl json doesn't denote default.
                    // We'll take the first RUNNING sink or just all sinks as devices.
                    // Actually, "Master Volume" is fine. We'll just grab the first one or named ones.
                    let name_str = sink.get("description").and_then(|v| v.as_str()).unwrap_or("Master Volume");
                    let name = format!("(Device) {}", name_str);

                    let mut icon = "🔈".to_string();
                    if name_str.to_lowercase().contains("a50") || name_str.to_lowercase().contains("headset") || name_str.to_lowercase().contains("headphones") {
                        icon = "🎧".to_string();
                    } else if name_str == "Master Volume" {
                        icon = "🔊".to_string();
                    }
                    
                    let mut vol: f32 = 100.0;
                    if let Some(vols) = sink.get("volume").and_then(|v| v.as_object()) {
                        if let Some(ch) = vols.values().next() {
                            if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                                vol = pct.trim_end_matches('%').parse().unwrap_or(100.0);
                            }
                        }
                    }
                    let is_muted = sink.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
                    let index = sink.get("index").and_then(|v| v.as_u64()).unwrap_or(999999) as u32;
                    app_infos.push(AppInfo {
                        index,
                        name,
                        volume_percent: vol,
                        is_master: true,
                        is_muted,
                        icon_uri: Some(icon),
                    });
                }
            }
        }
    }

    // Add apps using pactl list sink-inputs json
    if let Ok(out) = Command::new("pactl").arg("-f").arg("json").arg("list").arg("sink-inputs").output() {
        if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            if let Some(arr) = json.as_array() {
                for input in arr {
                    let index = input.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    
                    let mut name = "Unknown App".to_string();
                    let mut icon = "🔈".to_string();
                    if let Some(props) = input.get("properties").and_then(|v| v.as_object()) {
                        if let Some(app_name) = props.get("application.name").and_then(|v| v.as_str()) {
                            name = app_name.to_string();
                        } else if let Some(media_name) = props.get("media.name").and_then(|v| v.as_str()) {
                            name = media_name.to_string();
                        }
                        
                        if let Some(binary) = props.get("application.process.binary").and_then(|v| v.as_str()) {
                            if let Some(real_icon) = extract_real_icon(binary) {
                                icon = real_icon;
                            } else {
                                let bin = binary.to_lowercase();
                                if bin.contains("firefox") || bin.contains("chrome") || bin.contains("brave") || bin.contains("edge") || bin.contains("web") { icon = "🌐".to_string(); }
                                else if bin.contains("discord") || bin.contains("teamspeak") || bin.contains("slack") { icon = "💬".to_string(); }
                                else if bin.contains("spotify") || bin.contains("vlc") || bin.contains("mpv") { icon = "🎵".to_string(); }
                                else if bin.contains("obs") { icon = "🎥".to_string(); }
                                else if bin.contains("starcitizen") || bin.contains("rsi") { icon = "🚀".to_string(); }
                            }
                        }
                    }
                    if name == "WEBRTC VoiceEngine" || name.to_lowercase().contains("discord") { 
                        name = "Discord / Voice".into(); 
                        if icon == "🔈" || icon == "💬" { if let Some(r) = extract_real_icon("discord") { icon = r; } else { icon = "💬".to_string(); } }
                    }
                    if name == "audio-src" || name.to_lowercase().contains("spotify") {
                        name = "Spotify".into();
                        if icon == "🔈" || icon == "🎵" { if let Some(r) = extract_real_icon("spotify") { icon = r; } else { icon = "🎵".to_string(); } }
                    }
                    
                    let mut vol: f32 = 100.0;
                    if let Some(vols) = input.get("volume").and_then(|v| v.as_object()) {
                        if let Some(ch) = vols.values().next() {
                            if let Some(pct) = ch.get("value_percent").and_then(|v| v.as_str()) {
                                vol = pct.trim_end_matches('%').parse().unwrap_or(100.0);
                            }
                        }
                    }
                    let is_muted = input.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
                    
                    app_infos.push(AppInfo { index, name, volume_percent: vol, is_master: false, is_muted, icon_uri: Some(icon) });
                }
            }
        }
    }

    Ok(app_infos)
}

pub fn toggle_app_mute(app_name_filter: &str) -> Result<String, String> {
    if let Ok(apps) = list_playing_applications() {
        for app in apps {
            if app.name.to_lowercase().contains(&app_name_filter.to_lowercase()) || app.name == app_name_filter {
                let target_mute = if app.is_muted { "0" } else { "1" };
                if app.is_master {
                    let _ = Command::new("pactl").arg("set-sink-mute").arg(app.index.to_string()).arg(target_mute).output();
                } else {
                    let _ = Command::new("pactl").arg("set-sink-input-mute").arg(app.index.to_string()).arg(target_mute).output();
                }
            }
        }
    }
    Ok("Mute toggled".into())
}

pub fn set_app_volume(app_name_filter: &str, target_volume_percent: f32) -> Result<String, String> {
    let vol_str = format!("{}%", target_volume_percent as u32);
    
    if let Ok(apps) = list_playing_applications() {
        for app in apps {
            if app.name.to_lowercase().contains(&app_name_filter.to_lowercase()) || app.name == app_name_filter {
                if app.is_master {
                    let _ = Command::new("pactl").arg("set-sink-volume").arg(app.index.to_string()).arg(&vol_str).output();
                } else {
                    let _ = Command::new("pactl").arg("set-sink-input-volume").arg(app.index.to_string()).arg(&vol_str).output();
                }
            }
        }
    }
    Ok("Volume updated".into())
}
