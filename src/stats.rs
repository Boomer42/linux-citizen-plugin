//! =========================================================================================
//! src/stats.rs — LIVE PC & STAR CITIZEN TELEMETRY + SVG BUTTON PAINTER
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This file powers the "Live Statistics" button—your mini spaceship dashboard!
//!   1. `collect_live_stats()` asks Linux how hard your PC and Star Citizen are working
//!      (CPU load, RAM used, CPU/GPU/motherboard temps, NVIDIA VRAM, drive read/write speed,
//!      internet ping, live Star Citizen game server ping, session uptime, and your Citizen
//!      handle scraped from `Game.log`).
//!   2. `update_stat_button_ui()` draws whichever stat you picked onto a crisp 144x144 SVG
//!      picture and automatically shrinks the text size so long numbers never get cut off.
//!
//! FOR FUTURE AIs:
//! - Hardware specs (CPU thread count via `nproc`, total RAM via `/proc/meminfo`) are queried
//!   dynamically at runtime—never hardcode thread counts, RAM totals, or drive labels.
//! - Rate-based stats (CPU %, Disk I/O, Network Up/Down, SC Process I/O) calculate deltas
//!   against the previous sample stored in `engine.last_net_bytes` (`DashMap`).
//! - Server ping inspects `ss -tunp` column 6 (index 5), strips IPv6 `[::ffff:...]` brackets,
//!   skips RFC1918/loopback IPs, and pings the first live Star Citizen server IP.
//! - FPS scraping from `Game.log` was intentionally removed (SC 3.23+ no longer writes FPS).

use crate::engine::PluginEngine;
use crate::models::StatisticsSettings;
use base64::{engine::general_purpose, Engine as _};
use openaction::{Instance, OpenActionResult};
use std::io::{Read, Seek};
use std::time::{Duration, SystemTime};

/// Turns raw bytes-per-second into a clean readable speed like `"12.4 MB/s"` or `"420 KB/s"`.
pub fn format_bytes(bytes_per_sec: f64) -> String {
    if bytes_per_sec > 1048576.0 {
        format!("{:.1} MB/s", bytes_per_sec / 1048576.0)
    } else if bytes_per_sec > 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

/// Gathers a fresh snapshot of system + Star Citizen telemetry directly from Linux `/proc`
/// files and standard CLI tools (`nproc`, `sensors`, `nvidia-smi`, `ping`, `ps`, `ss`).
pub fn collect_live_stats(engine: &PluginEngine) -> serde_json::Value {
    let mut stats = serde_json::json!({
        "game_running": false,
        "nickname": "Unknown",
        "uptime": "--",
        "memory": "--",
        "cpu": "--",
        "cpu_sys_pct": 0,
        "cpu_threads": 1,
        "total_ram_gb": 0,
        "net_down": "0 B/s",
        "net_up": "0 B/s",
        "path_valid": engine.is_path_valid(),
        "cpu_temp": "--",
        "gpu_temp": "--",
        "sys_temp": "--",
        "sys_ram_gb": "--",
        "internet_ping": "--",
        "server_ping": "--",
        "gpu_vram": "--",
        "game_io": "-- / --",
        "sys_io": "-- / --"
    });

    if let Ok(out) = std::process::Command::new("nproc").output() {
        if let Ok(s) = String::from_utf8(out.stdout) {
            if let Ok(n) = s.trim().parse::<u64>() {
                stats["cpu_threads"] = serde_json::json!(n);
            }
        }
    }

    // RAM metrics
    let mut total_ram_gb = 0.0_f64;
    let mut sys_ram_gb = 0.0_f64;
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        let mut mem_total = 0.0_f64;
        let mut mem_avail = 0.0_f64;
        for line in meminfo.lines() {
            if line.starts_with("MemTotal:") {
                mem_total = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0.0)
                    / 1024.0
                    / 1024.0;
                total_ram_gb = mem_total.round();
            }
            if line.starts_with("MemAvailable:") {
                mem_avail = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0.0)
                    / 1024.0
                    / 1024.0;
            }
        }
        sys_ram_gb = mem_total - mem_avail;
    }
    stats["total_ram_gb"] = serde_json::json!(total_ram_gb);
    stats["sys_ram_gb"] = serde_json::Value::String(format!("{:.1}", sys_ram_gb));

    // Temperature metrics via lm-sensors
    let mut amdgpu_found = false;
    let mut sys_temp_found = false;
    if let Ok(out) = std::process::Command::new("sensors").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if line.starts_with("Package id 0:")
                || line.starts_with("Tctl:")
                || line.starts_with("Tdie:")
                || line.starts_with("Core 0:")
            {
                for p in line.split_whitespace() {
                    if p.starts_with('+') && p.contains("°C") {
                        stats["cpu_temp"] =
                            serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C"));
                        break;
                    }
                }
            }
            if line.starts_with("gigabyte_wmi")
                || line.starts_with("MB Temperature")
                || line.starts_with("acpitz")
                || line.starts_with("nct6775")
                || line.starts_with("asus")
            {
                sys_temp_found = true;
            }
            if sys_temp_found
                && (line.starts_with("temp1:")
                    || line.starts_with("SYSTIN:")
                    || line.starts_with("System:"))
            {
                for p in line.split_whitespace() {
                    if p.starts_with('+') && p.contains("°C") {
                        stats["sys_temp"] =
                            serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C"));
                        sys_temp_found = false;
                        break;
                    }
                }
            }
            if line.starts_with("amdgpu") {
                amdgpu_found = true;
            }
            if amdgpu_found
                && (line.starts_with("edge:")
                    || line.starts_with("junction:")
                    || line.starts_with("temp1:"))
            {
                for p in line.split_whitespace() {
                    if p.starts_with('+') && p.contains("°C") {
                        stats["gpu_temp"] =
                            serde_json::Value::String(p.trim_start_matches('+').replace("°C", "C"));
                        amdgpu_found = false;
                        break;
                    }
                }
            }
        }
    }

    // NVIDIA GPU (Overrides AMD if present)
    if let Ok(out) = std::process::Command::new("nvidia-smi")
        .arg("--query-gpu=temperature.gpu,memory.used,memory.total")
        .arg("--format=csv,noheader,nounits")
        .output()
    {
        let temp = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !temp.is_empty() && !temp.contains("failed") && !temp.contains("command not found") {
            let parts: Vec<&str> = temp.split(',').map(|s| s.trim()).collect();
            if parts.len() >= 3 {
                stats["gpu_temp"] = serde_json::Value::String(format!("{}C", parts[0]));
                if let (Ok(used), Ok(total)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>()) {
                    stats["gpu_vram"] = serde_json::Value::String(format!(
                        "{:.1} / {:.1} GB",
                        used / 1024.0,
                        total / 1024.0
                    ));
                }
            }
        }
    }

    // Internet Ping
    if let Ok(po) = std::process::Command::new("ping")
        .arg("-c")
        .arg("1")
        .arg("-W")
        .arg("1")
        .arg("1.1.1.1")
        .output()
    {
        let ps = String::from_utf8_lossy(&po.stdout);
        if let Some(idx) = ps.find("time=") {
            if let Some(end) = ps[idx..].find(" ms") {
                stats["internet_ping"] =
                    serde_json::Value::String(format!("{}ms", &ps[idx + 5..idx + end]));
            }
        }
    }

    // Disk IO (Overall primary block devices)
    if let Ok(diskstats) = std::fs::read_to_string("/proc/diskstats") {
        let mut s_r = 0u64;
        let mut s_w = 0u64;
        for line in diskstats.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 14 {
                let name = parts[2];
                if (name.starts_with("sd") && name.len() == 3)
                    || (name.starts_with("nvme") && name.len() == 7 && name.ends_with("n1"))
                {
                    s_r += parts[5].parse::<u64>().unwrap_or(0);
                    s_w += parts[9].parse::<u64>().unwrap_or(0);
                }
            }
        }
        let now = SystemTime::now();
        if let Some(mut last) = engine.last_net_bytes.get_mut("sys_disk_io") {
            let (l_r, l_w, l_time) = *last;
            let dur = now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
            *last = (s_r, s_w, now);
            if dur > 0.0 {
                let r_spd = (s_r.saturating_sub(l_r)) as f64 * 512.0 / dur;
                let w_spd = (s_w.saturating_sub(l_w)) as f64 * 512.0 / dur;
                stats["sys_io"] = serde_json::Value::String(format!(
                    "{} / {}",
                    format_bytes(r_spd),
                    format_bytes(w_spd)
                ));
            }
        } else {
            engine.last_net_bytes.insert("sys_disk_io".to_string(), (s_r, s_w, now));
        }
    }

    // Global CPU Load
    if let Ok(stat) = std::fs::read_to_string("/proc/stat") {
        if let Some(line) = stat.lines().next() {
            if line.starts_with("cpu ") {
                let parts: Vec<u64> =
                    line.split_whitespace().skip(1).filter_map(|s| s.parse().ok()).collect();
                if parts.len() >= 4 {
                    let idle = parts[3] + *parts.get(4).unwrap_or(&0);
                    let total: u64 = parts.iter().sum();

                    if let Some(mut last) = engine.last_net_bytes.get_mut("cpu_stat") {
                        let (l_total, l_idle, _) = *last;
                        *last = (total, idle, SystemTime::now());
                        let total_diff = total.saturating_sub(l_total) as f64;
                        let idle_diff = idle.saturating_sub(l_idle) as f64;
                        if total_diff > 0.0 {
                            let cpu_usage = 100.0 * (1.0 - (idle_diff / total_diff));
                            stats["cpu_sys_pct"] = serde_json::json!(cpu_usage.round() as u64);
                        }
                    } else {
                        engine
                            .last_net_bytes
                            .insert("cpu_stat".to_string(), (total, idle, SystemTime::now()));
                    }
                }
            }
        }
    }

    // Star Citizen process-specific metrics
    let pid_output = std::process::Command::new("pgrep").arg("-f").arg("StarCitizen.exe").output();
    if let Ok(o) = pid_output {
        let pid_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !pid_str.is_empty() {
            let first_pid = pid_str.lines().next().unwrap_or("").trim();
            if !first_pid.is_empty() {
                stats["game_running"] = serde_json::json!(true);

                // Game Process Specific IO
                if let Ok(io_txt) = std::fs::read_to_string(format!("/proc/{}/io", first_pid)) {
                    let mut g_r = 0u64;
                    let mut g_w = 0u64;
                    for line in io_txt.lines() {
                        if line.starts_with("read_bytes:") {
                            g_r = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
                        }
                        if line.starts_with("write_bytes:") {
                            g_w = line.split_whitespace().nth(1).unwrap_or("0").parse().unwrap_or(0);
                        }
                    }
                    let now = SystemTime::now();
                    if let Some(mut last) = engine.last_net_bytes.get_mut("sc_process_io") {
                        let (l_r, l_w, l_time) = *last;
                        let dur =
                            now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
                        *last = (g_r, g_w, now);
                        if dur > 0.0 {
                            let r_spd = (g_r.saturating_sub(l_r)) as f64 / dur;
                            let w_spd = (g_w.saturating_sub(l_w)) as f64 / dur;
                            stats["game_io"] = serde_json::Value::String(format!(
                                "{} / {}",
                                format_bytes(r_spd),
                                format_bytes(w_spd)
                            ));
                        }
                    } else {
                        engine.last_net_bytes.insert("sc_process_io".to_string(), (g_r, g_w, now));
                    }
                }

                if let Ok(po) = std::process::Command::new("ps")
                    .arg("-p")
                    .arg(first_pid)
                    .arg("-o")
                    .arg("rss,etime,%cpu")
                    .arg("--no-headers")
                    .output()
                {
                    let txt = String::from_utf8_lossy(&po.stdout).trim().to_string();
                    let pts: Vec<&str> = txt.split_whitespace().collect();
                    if pts.len() >= 3 {
                        if let Ok(kb) = pts[0].parse::<u64>() {
                            stats["memory"] = serde_json::Value::String(format!(
                                "{:.1}",
                                kb as f64 / 1024.0 / 1024.0
                            ));
                        }
                        stats["uptime"] = serde_json::Value::String(pts[1].to_string());
                        let cpu_raw = pts[2].parse::<f64>().unwrap_or(0.0);
                        let threads = stats["cpu_threads"].as_u64().unwrap_or(1).max(1) as f64;
                        stats["cpu"] =
                            serde_json::Value::String(format!("{:.0}%", (cpu_raw / threads).min(100.0)));
                    }
                }

                if let Ok(net_txt) = std::fs::read_to_string("/proc/net/dev") {
                    let mut total_rx = 0u64;
                    let mut total_tx = 0u64;
                    for line in net_txt.lines().skip(2) {
                        let parts: Vec<&str> = line.split_whitespace().collect();
                        if parts.len() > 9 {
                            total_rx += parts[1].parse::<u64>().unwrap_or(0);
                            total_tx += parts[9].parse::<u64>().unwrap_or(0);
                        }
                    }
                    let now = SystemTime::now();
                    if let Some(mut last) = engine.last_net_bytes.get_mut("sys") {
                        let (l_rx, l_tx, l_time) = *last;
                        let dur =
                            now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
                        if dur > 0.0 {
                            let rx_speed = (total_rx.saturating_sub(l_rx)) as f64 / dur;
                            let tx_speed = (total_tx.saturating_sub(l_tx)) as f64 / dur;
                            stats["net_down"] = serde_json::Value::String(format_bytes(rx_speed));
                            stats["net_up"] = serde_json::Value::String(format_bytes(tx_speed));
                        }
                        *last = (total_rx, total_tx, now);
                    } else {
                        engine.last_net_bytes.insert("sys".into(), (total_rx, total_tx, now));
                    }
                }

                // Active SC game server ping via established socket inspection
                if let Ok(o) = std::process::Command::new("ss").arg("-tunp").output() {
                    let s = String::from_utf8_lossy(&o.stdout);
                    for line in s.lines() {
                        if line.contains(first_pid) && line.contains("ESTAB") {
                            let parts: Vec<&str> = line.split_whitespace().collect();
                            if parts.len() > 5 {
                                let mut remote_ip = parts[5].split(':').next().unwrap_or("");
                                if remote_ip.starts_with("[::ffff:") {
                                    remote_ip =
                                        remote_ip.trim_start_matches("[::ffff:").trim_end_matches(']');
                                } else if remote_ip.starts_with('[') {
                                    remote_ip =
                                        remote_ip.trim_start_matches('[').trim_end_matches(']');
                                }
                                if remote_ip != "127.0.0.1"
                                    && !remote_ip.starts_with("192.168")
                                    && !remote_ip.starts_with("10.")
                                    && remote_ip.len() > 3
                                {
                                    if let Ok(po) = std::process::Command::new("ping")
                                        .arg("-c")
                                        .arg("1")
                                        .arg("-W")
                                        .arg("1")
                                        .arg(remote_ip)
                                        .output()
                                    {
                                        let ps = String::from_utf8_lossy(&po.stdout);
                                        if let Some(idx) = ps.find("time=") {
                                            if let Some(end) = ps[idx..].find(" ms") {
                                                stats["server_ping"] = serde_json::Value::String(
                                                    format!("{}ms", &ps[idx + 5..idx + end]),
                                                );
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Citizen nickname scraped once from the tail of Game.log
    if let Some(p) = engine.actionmaps_path.get("path") {
        let mut log_path = std::path::PathBuf::from(p.value());
        if log_path.is_file() {
            for _ in 0..6 {
                log_path.pop();
            }
        }
        log_path.push("Game.log");
        if log_path.exists() {
            if let Some(n) = engine.cached_nickname.get("name") {
                stats["nickname"] = serde_json::Value::String(n.value().clone());
            }
            if let Ok(mut file) = std::fs::File::open(&log_path) {
                let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                if stats["nickname"] == "Unknown" {
                    let to_read = 1024 * 1024;
                    let start = len.saturating_sub(to_read);
                    let _ = file.seek(std::io::SeekFrom::Start(start));
                    let mut buf = Vec::new();
                    if file.read_to_end(&mut buf).is_ok() {
                        let content = String::from_utf8_lossy(&buf);
                        if let Some(pos) = content.rfind("nickname=\"") {
                            let sub = &content[pos + 10..];
                            if let Some(end) = sub.find('\"') {
                                let name = sub[..end].to_string();
                                engine.cached_nickname.insert("name".into(), name.clone());
                                stats["nickname"] = serde_json::Value::String(name);
                            }
                        }
                    }
                }
            }
        }
    }
    stats
}

/// Paints the user's chosen metric onto a 144x144px Star Citizen Cyan/Navy SVG image and sends
/// it straight to the Stream Deck key (auto-scaling font sizes so nothing clips off the edge).
pub async fn update_stat_button_ui(
    i: &Instance,
    s: &StatisticsSettings,
    stats: &serde_json::Value,
) -> OpenActionResult<()> {
    if s.display_stat == "None" || s.display_stat.is_empty() {
        let _ = i.set_image(Some(String::new()), None).await;
        return Ok(());
    }

    let val = match s.display_stat.as_str() {
        "Uptime" => stats["uptime"].as_str().unwrap_or("--").to_string(),
        "AllRAM" => format!(
            "{}/{}/{}",
            stats["memory"].as_str().unwrap_or("--"),
            stats["sys_ram_gb"].as_str().unwrap_or("--"),
            stats["total_ram_gb"].as_f64().unwrap_or(32.0)
        ),
        "CPUTemp" => stats["cpu_temp"].as_str().unwrap_or("--").to_string(),
        "GPUTemp" => stats["gpu_temp"].as_str().unwrap_or("--").to_string(),
        "SysTemp" => stats["sys_temp"].as_str().unwrap_or("--").to_string(),
        "CPU" => format!(
            "{} / {}%",
            stats["cpu"].as_str().unwrap_or("--"),
            stats["cpu_sys_pct"].as_u64().unwrap_or(0)
        ),
        "Network" => format!(
            "{} / {}",
            stats["net_down"].as_str().unwrap_or("--"),
            stats["net_up"].as_str().unwrap_or("--")
        ),
        "InternetPing" => stats["internet_ping"].as_str().unwrap_or("--").to_string(),
        "ServerPing" => stats["server_ping"].as_str().unwrap_or("--").to_string(),
        "GPUVRAM" => stats["gpu_vram"].as_str().unwrap_or("--").to_string(),
        "GameIO" => stats["game_io"].as_str().unwrap_or("--").to_string(),
        "SysIO" => stats["sys_io"].as_str().unwrap_or("--").to_string(),
        _ => "--".to_string(),
    };

    let display_title = match s.display_stat.as_str() {
        "AllRAM" => "GM/SYS/TOT",
        "CPUTemp" => "CPU TEMP",
        "GPUTemp" => "GPU TEMP",
        "SysTemp" => "SYS TEMP",
        "CPU" => "CPU (GM/SYS)",
        "Network" => "NET DN / UP",
        "InternetPing" => "INT PING",
        "ServerPing" => "SRV PING",
        "GPUVRAM" => "GPU VRAM",
        "GameIO" => "SC IO (R/W)",
        "SysIO" => "SYS IO (R/W)",
        _ => s.display_stat.as_str(),
    };

    // ARCHITECTURE NOTE: Dynamic SVG Layout Scaling Math
    // Scale font sizes based on character count (~0.6x width factor) so values never clip past 144px.
    let char_count = val.chars().count().max(1) as f64;
    let font_size = ((136.0 / (char_count * 0.6)).floor() as u32).clamp(11, 36);

    let title_char_count = display_title.chars().count().max(1) as f64;
    let title_font_size = ((136.0 / (title_char_count * 0.6)).floor() as u32).clamp(10, 22);

    let bg_svg = if !s.img_default.is_empty() {
        format!(
            "<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />",
            s.img_default
        )
    } else {
        "<rect width='144' height='144' fill='#00111a' />".to_string()
    };

    let title_bg = if !s.img_default.is_empty() {
        "<rect x='0' y='32' width='144' height='26' fill='#00111a' opacity='0.85' />"
    } else {
        ""
    };
    let vol_bg = if !s.img_default.is_empty() {
        "<rect x='0' y='82' width='144' height='28' fill='#00111a' opacity='0.85' />"
    } else {
        ""
    };

    let svg = format!(
        "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>{} {} <text x='72' y='55' font-size='{}' fill='#62a1af' text-anchor='middle' font-weight='bold'>{}</text> {} <text x='72' y='105' font-size='{}' fill='#00f0ff' text-anchor='middle' font-weight='900'>{}</text></svg>",
        bg_svg,
        title_bg,
        title_font_size,
        display_title.to_uppercase(),
        vol_bg,
        font_size,
        val
    );
    let b64 = general_purpose::STANDARD.encode(svg);
    let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await;
    Ok(())
}
