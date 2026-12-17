//! =========================================================================================
//! src/stats.rs — LIVE PC & STAR CITIZEN TELEMETRY + SVG BUTTON PAINTER
//! =========================================================================================
//!
//! FOR HUMANS (NO CODING REQUIRED):
//! This file powers the "Live Statistics" button—your mini spaceship dashboard!
//!   1. `collect_live_stats_async()` asks Linux how hard your PC and Star Citizen are working
//!      (CPU load, RAM used, CPU/GPU/motherboard temps, NVIDIA/AMD/Intel GPU load & VRAM,
//!      drive read/write speed, internet ping, live Star Citizen game server ping, session
//!      uptime, and your Citizen handle scraped from `Game.log`). All external checks run
//!      IN PARALLEL in the background so they never slow down your Stream Deck buttons.
//!   2. `update_stat_button_ui()` draws whichever stat you picked onto a crisp 144x144 SVG
//!      picture, automatically shifting from Cyan -> Amber -> Red when temps, RAM/VRAM, load,
//!      or ping cross warning/critical thresholds, shrinks long numbers so nothing clips, and
//!      skips redrawing if the text & alert color haven't changed since the last tick.
//!
//! FOR FUTURE AIs:
//! - Hardware thread count is cached once via `OnceLock<u64>` (`available_parallelism()`),
//!   avoiding repeated `nproc` spawns.
//! - External probes (`sensors`, `nvidia-smi`, `ping 1.1.1.1`, `pgrep StarCitizen.exe`) run
//!   concurrently via `tokio::join!` using async `tokio::process::Command` so the OpenAction
//!   event loop is never blocked.
//! - AMD/Intel GPU metrics (`mem_info_vram_used`, `mem_info_vram_total`, `gpu_busy_percent`,
//!   `hwmon*/temp1_input`) are read directly from `/sys/class/drm/card*/device/` with zero
//!   subprocesses whenever `nvidia-smi` didn't already populate a metric.
//! - Alert severity (`normal` / `warn` / `crit`) is computed once in Rust (`compute_alert_levels`)
//!   and sent in `stats["alerts"]` so both Stream Deck SVGs and `Statistics.html` stay 1-to-1.
//! - SVG deduplication tracks `(display_stat, val, color, has_bg)` per button in `engine.last_stat_renders`.
//! - FPS scraping from `Game.log` was intentionally removed (SC 3.23+ no longer writes FPS).

use crate::engine::PluginEngine;
use crate::models::StatisticsSettings;
use crate::paths::async_host_command_c;
use base64::{engine::general_purpose, Engine as _};
use openaction::{Instance, OpenActionResult};
use std::collections::HashSet;
use std::io::{Read, Seek};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

/// Cached logical CPU thread count (queried once at startup, never changes at runtime).
static CPU_THREADS: OnceLock<u64> = OnceLock::new();

fn get_cpu_threads() -> u64 {
    *CPU_THREADS.get_or_init(|| {
        std::thread::available_parallelism()
            .map(|n| n.get() as u64)
            .unwrap_or(1)
    })
}

/// Turns raw bytes-per-second into a clean readable speed like `"1.4 GB/s"`, `"12.4 MB/s"`, or `"420 KB/s"`.
pub fn format_bytes(bytes_per_sec: f64) -> String {
    if bytes_per_sec >= 1_073_741_824.0 {
        format!("{:.1} GB/s", bytes_per_sec / 1_073_741_824.0)
    } else if bytes_per_sec >= 1_048_576.0 {
        format!("{:.1} MB/s", bytes_per_sec / 1_048_576.0)
    } else if bytes_per_sec >= 1024.0 {
        format!("{:.1} KB/s", bytes_per_sec / 1024.0)
    } else {
        format!("{:.0} B/s", bytes_per_sec)
    }
}

/// Extracts a Celsius temperature string (e.g. `"54.0C"`) from any `lm-sensors` line whether it
/// prints UTF-8 (`+54.0°C`) or 7-bit ASCII under `LC_ALL=C` (`+54.0 C`).
pub fn extract_sensors_temp_c(line: &str) -> Option<String> {
    let (_, after_colon) = line.split_once(':')?;
    let val = parse_leading_f64(after_colon.trim())?;
    if val > -50.0 && val < 200.0 {
        Some(format!("{:.1}C", val))
    } else {
        None
    }
}

/// Parses the leading floating-point number from strings like `"78.5C"`, `"134.2ms"`, or `"88%"`.
fn parse_leading_f64(s: &str) -> Option<f64> {
    let trimmed = s.trim().trim_start_matches('+');
    let end = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(trimmed.len());
    if end == 0 {
        None
    } else {
        trimmed[..end].parse::<f64>().ok()
    }
}

/// Evaluates a numeric metric against `(warn_threshold, crit_threshold)` and returns
/// `"normal"`, `"warn"`, or `"crit"`.
fn classify_level(value: Option<f64>, warn: f64, crit: f64) -> &'static str {
    match value {
        Some(v) if v >= crit => "crit",
        Some(v) if v >= warn => "warn",
        _ => "normal",
    }
}

/// Maps a severity level (`"normal"`, `"warn"`, `"crit"`) to its HUD hex color.
fn level_to_hex(level: &str) -> &'static str {
    match level {
        "crit" => "#ff3c3c",   // Alert Red
        "warn" => "#ffcc00",   // Tactical Amber
        _ => "#00f0ff",        // Star Citizen Cyan
    }
}

/// Reads AMD / Intel GPU VRAM, busy %, and temperature directly from Linux `/sys/class/drm/card*`
/// (zero subprocesses, microsecond latency). Prefers the card with the largest dedicated VRAM
/// so hybrid iGPU + dGPU systems pick the discrete graphics card.
fn read_sysfs_gpu_metrics() -> (Option<String>, Option<f64>, Option<u64>, Option<String>) {
    let mut best_total_bytes: u64 = 0;
    let mut best_vram_str: Option<String> = None;
    let mut best_vram_pct: Option<f64> = None;
    let mut best_busy_pct: Option<u64> = None;
    let mut best_temp_str: Option<String> = None;

    let entries = match std::fs::read_dir("/sys/class/drm") {
        Ok(e) => e,
        Err(_) => return (None, None, None, None),
    };

    for entry in entries.flatten() {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        // Match only top-level DRM card devices (`card0`, `card1`, ...), not outputs (`card0-DP-1`).
        if !name_str.starts_with("card") || name_str.contains('-') {
            continue;
        }
        let dev = entry.path().join("device");
        if !dev.exists() {
            continue;
        }

        let used_bytes = std::fs::read_to_string(dev.join("mem_info_vram_used"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let total_bytes = std::fs::read_to_string(dev.join("mem_info_vram_total"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let busy_pct = std::fs::read_to_string(dev.join("gpu_busy_percent"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());

        // Optional hwmon temperature fallback (millidegrees C -> e.g. "54.0C")
        let mut card_temp: Option<String> = None;
        if let Ok(hwmons) = std::fs::read_dir(dev.join("hwmon")) {
            for hw in hwmons.flatten() {
                if let Ok(raw) = std::fs::read_to_string(hw.path().join("temp1_input")) {
                    if let Ok(milli_c) = raw.trim().parse::<f64>() {
                        if milli_c > 0.0 {
                            card_temp = Some(format!("{:.1}C", milli_c / 1000.0));
                            break;
                        }
                    }
                }
            }
        }

        let candidate_total = total_bytes.unwrap_or(0);
        let has_any_metric = total_bytes.is_some() || busy_pct.is_some() || card_temp.is_some();
        if !has_any_metric {
            continue;
        }

        // Prefer the GPU with the largest VRAM pool (resetting subordinate fields cleanly so an
        // iGPU's load/temp never leaks into a discrete GPU when the dGPU wins!)
        let dgpu_wins = candidate_total > best_total_bytes;
        let fallback_first = best_total_bytes == 0 && best_busy_pct.is_none() && best_temp_str.is_none();
        if dgpu_wins || fallback_first {
            if candidate_total > 0 {
                best_total_bytes = candidate_total;
            }
            if let (Some(u), Some(t)) = (used_bytes, total_bytes) {
                if t > 0 {
                    let used_gb = u as f64 / 1_073_741_824.0;
                    let total_gb = t as f64 / 1_073_741_824.0;
                    best_vram_str = Some(format!("{:.1} / {:.1} GB", used_gb, total_gb));
                    best_vram_pct = Some((u as f64 / t as f64) * 100.0);
                }
            } else if dgpu_wins {
                best_vram_str = None;
                best_vram_pct = None;
            }
            best_busy_pct = busy_pct;
            best_temp_str = card_temp;
        }
    }

    (best_vram_str, best_vram_pct, best_busy_pct, best_temp_str)
}

/// Pure-Rust CPU & System/Motherboard temperature fallback directly from Linux `/sys/class/hwmon`
/// and `/sys/class/thermal` (zero `lm-sensors` package required!).
///
/// FOR HUMANS:
/// Stock Fedora, Ubuntu, and Mint installs often don't come with the `sensors` (`lm-sensors`)
/// command installed. This reads your CPU and motherboard thermal sensors straight from the Linux
/// kernel so Live Statistics still displays accurate temps out of the box.
fn read_hwmon_temps() -> (Option<String>, Option<String>) {
    let mut cpu_temp: Option<String> = None;
    let mut sys_temp: Option<String> = None;

    let read_millideg = |path: &std::path::Path| -> Option<f64> {
        let raw = std::fs::read_to_string(path).ok()?;
        let c = raw.trim().parse::<f64>().ok()? / 1000.0;
        if c > 0.0 && c < 130.0 {
            Some(c)
        } else {
            None
        }
    };

    if let Ok(entries) = std::fs::read_dir("/sys/class/hwmon") {
        let mut dirs: Vec<std::path::PathBuf> = entries.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for dir in dirs {
            let name = std::fs::read_to_string(dir.join("name"))
                .unwrap_or_default()
                .trim()
                .to_lowercase();
            if name.is_empty() {
                continue;
            }

            let is_cpu_driver = matches!(
                name.as_str(),
                "k10temp"
                    | "zenpower"
                    | "zenpower3"
                    | "zenergy"
                    | "coretemp"
                    | "cpu_thermal"
                    | "x86_pkg_temp"
                    | "fam15h_power"
                    | "cros_ec"
            );
            let is_sys_driver = name.starts_with("nct67")
                || name.starts_with("nct66")
                || name.starts_with("it87")
                || name.starts_with("gigabyte")
                || name.starts_with("asus")
                || name.starts_with("msi")
                || name == "acpitz"
                || name == "dell_smm"
                || name == "thinkpad"
                || name == "thinkpad_hwmon"
                || name == "cros_ec"
                || name == "spd5118";

            if !is_cpu_driver && !is_sys_driver {
                continue;
            }

            // Collect (label, temp_c) pairs for temp1..temp20 (covers modern AM5/LGA1851 super-I/O chips)
            let mut readings: Vec<(String, f64)> = Vec::new();
            for idx in 1..=20 {
                let input_path = dir.join(format!("temp{}_input", idx));
                if let Some(c) = read_millideg(&input_path) {
                    let lbl = std::fs::read_to_string(dir.join(format!("temp{}_label", idx)))
                        .unwrap_or_default()
                        .trim()
                        .to_lowercase();
                    readings.push((lbl, c));
                }
            }
            if readings.is_empty() {
                continue;
            }

            if is_cpu_driver && cpu_temp.is_none() {
                let preferred = readings
                    .iter()
                    .find(|(l, _)| {
                        l == "tctl"
                            || l == "tdie"
                            || l.starts_with("package id")
                            || l == "core 0"
                            || l.contains("cpu")
                    })
                    .or_else(|| readings.first());
                if let Some((_, c)) = preferred {
                    cpu_temp = Some(format!("{:.1}C", c));
                }
            }

            if is_sys_driver && sys_temp.is_none() {
                let preferred = readings
                    .iter()
                    .find(|(l, _)| {
                        l == "systin"
                            || l.contains("system")
                            || l.contains("mb")
                            || l.contains("motherboard")
                            || l.contains("board")
                            || l.contains("ambient")
                    })
                    .or_else(|| readings.first());
                if let Some((_, c)) = preferred {
                    sys_temp = Some(format!("{:.1}C", c));
                }
            }
        }
    }

    // Secondary kernel fallback: /sys/class/thermal/thermal_zone* (common on laptops & Intel boards)
    if cpu_temp.is_none() || sys_temp.is_none() {
        if let Ok(zones) = std::fs::read_dir("/sys/class/thermal") {
            for entry in zones.flatten() {
                let p = entry.path();
                let fname = entry.file_name().to_string_lossy().into_owned();
                if !fname.starts_with("thermal_zone") {
                    continue;
                }
                let ztype = std::fs::read_to_string(p.join("type"))
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                let Some(c) = read_millideg(&p.join("temp")) else {
                    continue;
                };
                if cpu_temp.is_none()
                    && (ztype.contains("x86_pkg_temp") || ztype.contains("cpu") || ztype == "tcpu")
                {
                    cpu_temp = Some(format!("{:.1}C", c));
                } else if sys_temp.is_none() && (ztype == "acpitz" || ztype.contains("pch") || ztype.contains("soc")) {
                    sys_temp = Some(format!("{:.1}C", c));
                }
            }
        }
    }

    (cpu_temp, sys_temp)
}

/// Pure-Rust TCP connect latency probe (`1.1.1.1:443`) used if `ping` is missing or blocked.
async fn probe_tcp_ping_ms(addr: &str) -> Option<String> {
    let start = std::time::Instant::now();
    let res = tokio::time::timeout(
        Duration::from_millis(1000),
        tokio::net::TcpStream::connect(addr),
    )
    .await;
    if matches!(res, Ok(Ok(_))) {
        Some(format!("{:.1}ms", start.elapsed().as_secs_f64() * 1000.0))
    } else {
        None
    }
}

/// Pure-Rust `/proc` scanner to locate the real `StarCitizen.exe` process while skipping
/// zombies (`State: Z`) and shell/grep wrapper commands.
fn find_sc_pid_from_proc() -> Option<String> {
    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().into_owned();
        if !fname.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let p = entry.path();
        if let Ok(status) = std::fs::read_to_string(p.join("status")) {
            if status.lines().any(|l| l.starts_with("State:") && l.contains("\tZ")) {
                continue;
            }
        }
        if let Ok(raw) = std::fs::read(p.join("cmdline")) {
            let cmdline = String::from_utf8_lossy(&raw);
            let first = cmdline.split('\0').next().unwrap_or("");
            let first_base = std::path::Path::new(first)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(first);
            if matches!(first_base, "sh" | "bash" | "zsh" | "dash" | "pgrep" | "pkill" | "grep") {
                continue;
            }
            if cmdline.contains("StarCitizen.exe") && !cmdline.contains("CrashHandler") {
                return Some(fname);
            }
        }
    }
    None
}

/// Returns `true` if `ip` is a public routable IPv4/IPv6 address suitable for server ping probing
/// (excludes loopback, RFC1918 private ranges, link-local `169.254.*`/`fe80:*`, and unspecified).
fn is_public_server_ip(ip: &str) -> bool {
    if ip.len() <= 3
        || ip == "127.0.0.1"
        || ip == "::1"
        || ip == "0.0.0.0"
        || ip == "::"
        || ip.starts_with("127.")
        || ip.starts_with("192.168.")
        || ip.starts_with("10.")
        || ip.starts_with("169.254.")
        || ip.to_ascii_lowercase().starts_with("fe80:")
    {
        return false;
    }
    if let Some(rest) = ip.strip_prefix("172.") {
        if let Some(oct2) = rest.split('.').next().and_then(|s| s.parse::<u8>().ok()) {
            if (16..=31).contains(&oct2) {
                return false;
            }
        }
    }
    true
}

/// Gathers a fresh snapshot of system + Star Citizen telemetry without blocking OpenDeck's
/// async event loop by running external probes (`sensors`, `nvidia-smi`, `ping`, `pgrep`)
/// concurrently via `tokio::join!`.
pub async fn collect_live_stats_async(engine: &PluginEngine) -> serde_json::Value {
    let threads = get_cpu_threads();
    let mut stats = serde_json::json!({
        "game_running": false,
        "nickname": "Unknown",
        "uptime": "--",
        "memory": "--",
        "cpu": "--",
        "cpu_sys_pct": 0,
        "cpu_threads": threads,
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
        "gpu_vram_pct": 0.0,
        "gpu_load": "--",
        "gpu_load_pct": 0,
        "game_io": "-- / --",
        "sys_io": "-- / --",
        "alerts": {}
    });

    // Launch external probes concurrently (Flatpak-safe + `LC_ALL=C` locale-safe!).
    // On native Linux we skip `pgrep` completely because `find_sc_pid_from_proc()` reads `/proc`
    // directly in <1ms with full zombie/CrashHandler/shell filtering.
    let (sensors_res, nvidia_res, ping_res, pid_res) = tokio::join!(
        async_host_command_c("sensors").output(),
        async_host_command_c("nvidia-smi")
            .arg("--query-gpu=temperature.gpu,memory.used,memory.total,utilization.gpu")
            .arg("--format=csv,noheader,nounits")
            .output(),
        async_host_command_c("ping")
            .arg("-c")
            .arg("1")
            .arg("-W")
            .arg("1")
            .arg("1.1.1.1")
            .output(),
        async {
            if crate::paths::is_running_in_flatpak() {
                Some(async_host_command_c("pgrep").arg("-if").arg("StarCitizen\\.exe").output().await)
            } else {
                None
            }
        },
    );

    // 1. RAM metrics directly from Linux /proc/meminfo (microseconds, zero subprocesses)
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

    // 2. Temperature metrics from lm-sensors (handles both UTF-8 `+54.0°C` and `LC_ALL=C` `+54.0 C`!)
    // Resets chip block flags on blank lines so one sensor chip never bleeds into the next.
    let mut amdgpu_found = false;
    let mut sys_temp_found = false;
    let mut cpu_pkg_found = false;
    if let Ok(out) = sensors_res {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if line.trim().is_empty() {
                amdgpu_found = false;
                sys_temp_found = false;
                continue;
            }
            let is_primary_cpu = line.starts_with("Package id 0:")
                || line.starts_with("Tctl:")
                || line.starts_with("Tdie:");
            if is_primary_cpu || (!cpu_pkg_found && line.starts_with("Core 0:")) {
                if let Some(t) = extract_sensors_temp_c(line) {
                    stats["cpu_temp"] = serde_json::Value::String(t);
                    if is_primary_cpu {
                        cpu_pkg_found = true;
                    }
                }
            }
            if line.starts_with("gigabyte_wmi")
                || line.starts_with("MB Temperature")
                || line.starts_with("acpitz")
                || line.starts_with("nct6775")
                || line.starts_with("nct6687")
                || line.starts_with("asus")
            {
                sys_temp_found = true;
            }
            if sys_temp_found
                && (line.starts_with("temp1:")
                    || line.starts_with("SYSTIN:")
                    || line.starts_with("System:"))
            {
                if let Some(t) = extract_sensors_temp_c(line) {
                    stats["sys_temp"] = serde_json::Value::String(t);
                    sys_temp_found = false;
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
                if let Some(t) = extract_sensors_temp_c(line) {
                    stats["gpu_temp"] = serde_json::Value::String(t);
                    amdgpu_found = false;
                }
            }
        }
    }

    // 2b. Pure-Rust /sys/class/hwmon & /sys/class/thermal fallback (works when lm-sensors isn't installed!)
    if stats["cpu_temp"].as_str() == Some("--") || stats["sys_temp"].as_str() == Some("--") {
        let (hw_cpu, hw_sys) = read_hwmon_temps();
        if stats["cpu_temp"].as_str() == Some("--") {
            if let Some(t) = hw_cpu {
                stats["cpu_temp"] = serde_json::Value::String(t);
            }
        }
        if stats["sys_temp"].as_str() == Some("--") {
            if let Some(t) = hw_sys {
                stats["sys_temp"] = serde_json::Value::String(t);
            }
        }
    }

    // 3. NVIDIA GPU temp, VRAM & Load % (first valid GPU line; reject [N/A] / [Not Supported]!)
    let mut nvidia_populated = false;
    if let Ok(out) = nvidia_res {
        if out.status.success() {
            let raw_stdout = String::from_utf8_lossy(&out.stdout);
            let temp = raw_stdout.lines().next().unwrap_or("").trim().to_string();
            if !temp.is_empty() && !temp.contains("failed") && !temp.contains("command not found") {
                let parts: Vec<&str> = temp.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 3 {
                    let is_valid_token = |s: &str| {
                        !s.is_empty() && !s.contains("N/A") && !s.contains("Not Supported")
                    };
                    if is_valid_token(parts[0]) {
                        if let Ok(t_val) = parts[0].parse::<f64>() {
                            stats["gpu_temp"] = serde_json::Value::String(format!("{:.0}C", t_val));
                            nvidia_populated = true;
                        }
                    }
                    if is_valid_token(parts[1]) && is_valid_token(parts[2]) {
                        if let (Ok(used), Ok(total)) =
                            (parts[1].parse::<f64>(), parts[2].parse::<f64>())
                        {
                            stats["gpu_vram"] = serde_json::Value::String(format!(
                                "{:.1} / {:.1} GB",
                                used / 1024.0,
                                total / 1024.0
                            ));
                            if total > 0.0 {
                                stats["gpu_vram_pct"] = serde_json::json!((used / total) * 100.0);
                            }
                            nvidia_populated = true;
                        }
                    }
                    if parts.len() >= 4 && is_valid_token(parts[3]) {
                        if let Ok(util) = parts[3].parse::<u64>() {
                            stats["gpu_load_pct"] = serde_json::json!(util);
                            stats["gpu_load"] = serde_json::Value::String(format!("{}%", util));
                            nvidia_populated = true;
                        }
                    }
                }
            }
        }
    }

    // 3b. AMD & Intel GPU fallback directly via Linux /sys/class/drm/card*/device/ (zero subprocesses)
    if !nvidia_populated {
        let (vram_str, vram_pct, busy_pct, sysfs_temp) = read_sysfs_gpu_metrics();
        if let Some(v) = vram_str {
            stats["gpu_vram"] = serde_json::Value::String(v);
        }
        if let Some(p) = vram_pct {
            stats["gpu_vram_pct"] = serde_json::json!(p);
        }
        if let Some(b) = busy_pct {
            stats["gpu_load_pct"] = serde_json::json!(b);
            stats["gpu_load"] = serde_json::Value::String(format!("{}%", b));
        }
        if stats["gpu_temp"].as_str() == Some("--") {
            if let Some(t) = sysfs_temp {
                stats["gpu_temp"] = serde_json::Value::String(t);
            }
        }
    }

    // 4. Internet Ping (Cloudflare 1.1.1.1, with pure-Rust TCP latency fallback if `ping` is missing/blocked)
    if let Ok(po) = ping_res {
        let ps = String::from_utf8_lossy(&po.stdout);
        if let Some(idx) = ps.find("time=") {
            if let Some(end) = ps[idx..].find(" ms") {
                stats["internet_ping"] =
                    serde_json::Value::String(format!("{}ms", &ps[idx + 5..idx + end]));
            }
        }
    }
    if stats["internet_ping"].as_str() == Some("--") {
        if let Some(tcp_ms) = probe_tcp_ping_ms("1.1.1.1:443").await {
            stats["internet_ping"] = serde_json::Value::String(tcp_ms);
        }
    }

    // 5. System Disk IO directly from /proc/diskstats
    if let Ok(diskstats) = std::fs::read_to_string("/proc/diskstats") {
        let mut s_r = 0u64;
        let mut s_w = 0u64;
        for line in diskstats.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 14 {
                let name = parts[2];
                // Match whole block devices (SATA/USB `sd*`, VM `vd*`, NVMe `nvme*n*` without `p*`,
                // and Steam Deck / handheld `mmcblk*` without `p*`) so we don't double-count partitions.
                let is_whole_sd =
                    name.starts_with("sd") && name.len() >= 3 && name[2..].bytes().all(|b| b.is_ascii_alphabetic());
                let is_whole_vd =
                    name.starts_with("vd") && name.len() >= 3 && name[2..].bytes().all(|b| b.is_ascii_alphabetic());
                let is_whole_nvme =
                    name.starts_with("nvme") && name.contains('n') && !name.contains('p');
                let is_whole_mmc = name.starts_with("mmcblk") && !name.contains('p');
                if is_whole_sd || is_whole_vd || is_whole_nvme || is_whole_mmc {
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

    // 6. Global CPU Load directly from /proc/stat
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

    // 6b. Live Network Throughput directly from /proc/net/dev (always updates, even outside SC!)
    // Skips loopback & container/bridge virtual interfaces so speeds reflect real NIC traffic.
    if let Ok(net_txt) = std::fs::read_to_string("/proc/net/dev") {
        let mut total_rx = 0u64;
        let mut total_tx = 0u64;
        for line in net_txt.lines().skip(2) {
            let Some((iface_raw, rest)) = line.split_once(':') else {
                continue;
            };
            let iface = iface_raw.trim();
            if iface == "lo"
                || iface.starts_with("docker")
                || iface.starts_with("veth")
                || iface.starts_with("br-")
                || iface.starts_with("virbr")
                || iface.starts_with("podman")
            {
                continue;
            }
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() > 8 {
                total_rx += parts[0].parse::<u64>().unwrap_or(0);
                total_tx += parts[8].parse::<u64>().unwrap_or(0);
            }
        }
        let now = SystemTime::now();
        if let Some(mut last) = engine.last_net_bytes.get_mut("sys") {
            let (l_rx, l_tx, l_time) = *last;
            let dur = now.duration_since(l_time).unwrap_or(Duration::from_secs(1)).as_secs_f64();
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

    // 7. Star Citizen process-specific metrics (prefer zombie/wrapper-filtered /proc scan on native Linux,
    // falling back to host `pgrep` ONLY inside Flatpak sandboxes where `/proc` is isolated).
    let resolved_pid = find_sc_pid_from_proc().or_else(|| {
        pid_res.and_then(|res| res.ok()).and_then(|o| {
            let pid_str = String::from_utf8_lossy(&o.stdout).trim().to_string();
            pid_str
                .lines()
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
    });

    if let Some(first_pid_owned) = resolved_pid {
        let first_pid = first_pid_owned.as_str();
        if !first_pid.is_empty() {
                stats["game_running"] = serde_json::json!(true);

                // Run `ps` and `ss` in parallel (Flatpak-safe + `LC_ALL=C` locale-safe)
                let (ps_res, ss_res) = tokio::join!(
                    async_host_command_c("ps")
                        .arg("-p")
                        .arg(first_pid)
                        .arg("-o")
                        .arg("rss,etime,%cpu")
                        .arg("--no-headers")
                        .output(),
                    async_host_command_c("ss").arg("-tunp").output(),
                );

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

                if let Ok(po) = ps_res {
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
                        let threads_f = threads.max(1) as f64;
                        stats["cpu"] = serde_json::Value::String(format!(
                            "{:.0}%",
                            (cpu_raw / threads_f).min(100.0)
                        ));
                    }
                }

                // Active Star Citizen game server ping via established socket inspection (deduped & capped to 3 probes!)
                if let Ok(o) = ss_res {
                    let s = String::from_utf8_lossy(&o.stdout);
                    let pid_needle = format!("pid={},", first_pid);
                    let mut probed_ips: HashSet<String> = HashSet::new();
                    for line in s.lines() {
                        if probed_ips.len() >= 3 {
                            break;
                        }
                        if line.contains(&pid_needle) && line.contains("ESTAB") {
                            let parts: Vec<&str> = line.split_whitespace().collect();
                            if parts.len() > 5 {
                                // Strip the trailing `:port` via `rsplit_once(':')` so IPv4-mapped
                                // `[::ffff:1.2.3.4]:64090` and IPv6 `[2001:...]:443` parse cleanly!
                                let mut remote_ip = parts[5]
                                    .rsplit_once(':')
                                    .map(|(host, _)| host)
                                    .unwrap_or(parts[5]);
                                if remote_ip.starts_with("[::ffff:") {
                                    remote_ip =
                                        remote_ip.trim_start_matches("[::ffff:").trim_end_matches(']');
                                } else if remote_ip.starts_with('[') {
                                    remote_ip =
                                        remote_ip.trim_start_matches('[').trim_end_matches(']');
                                }
                                if is_public_server_ip(remote_ip) && probed_ips.insert(remote_ip.to_string()) {
                                    if let Ok(po) = async_host_command_c("ping")
                                        .arg("-c")
                                        .arg("1")
                                        .arg("-W")
                                        .arg("1")
                                        .arg(remote_ip)
                                        .output()
                                        .await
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

    // 8. Citizen nickname scraped once from the tail of Game.log (skipped once cached in RAM!)
    if let Some(n) = engine.cached_nickname.get("name") {
        stats["nickname"] = serde_json::Value::String(n.value().clone());
    } else if let Some(p) = engine.actionmaps_path.get("path") {
        let mut log_path = std::path::PathBuf::from(p.value());
        if log_path.is_file() {
            for _ in 0..6 {
                log_path.pop();
            }
        }
        log_path.push("Game.log");
        if log_path.exists() {
            if let Ok(mut file) = std::fs::File::open(&log_path) {
                let len = file.metadata().map(|m| m.len()).unwrap_or(0);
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
    // 9. Compute shared thermal, load, RAM/VRAM, and ping alert levels ("normal" | "warn" | "crit")
    // Single source of truth for both physical Stream Deck SVGs and Statistics.html HUD cards.
    let ram_pct = if total_ram_gb > 0.0 {
        Some((sys_ram_gb / total_ram_gb) * 100.0)
    } else {
        None
    };
    let cpu_pct = stats["cpu_sys_pct"].as_u64().map(|v| v as f64);
    let gpu_load_pct = if stats["gpu_load"].as_str() != Some("--") {
        stats["gpu_load_pct"].as_u64().map(|v| v as f64)
    } else {
        None
    };
    let gpu_vram_pct = if stats["gpu_vram"].as_str() != Some("--") {
        stats["gpu_vram_pct"].as_f64()
    } else {
        None
    };

    stats["alerts"] = serde_json::json!({
        "cpu_temp": classify_level(stats["cpu_temp"].as_str().and_then(parse_leading_f64), 75.0, 88.0),
        "gpu_temp": classify_level(stats["gpu_temp"].as_str().and_then(parse_leading_f64), 75.0, 88.0),
        "sys_temp": classify_level(stats["sys_temp"].as_str().and_then(parse_leading_f64), 65.0, 80.0),
        "cpu": classify_level(cpu_pct, 75.0, 90.0),
        "gpu_load": classify_level(gpu_load_pct, 85.0, 95.0),
        "ram": classify_level(ram_pct, 80.0, 90.0),
        "gpu_vram": classify_level(gpu_vram_pct, 80.0, 90.0),
        "internet_ping": classify_level(stats["internet_ping"].as_str().and_then(parse_leading_f64), 75.0, 120.0),
        "server_ping": classify_level(stats["server_ping"].as_str().and_then(parse_leading_f64), 75.0, 120.0),
    });

    stats
}

/// Estimates a safe bold font size so `text` fills `max_px_width` as BIG as possible
/// without clipping even on minimal Linux distros that lack condensed fonts and fall back to sans-serif.
fn fit_condensed_font(text: &str, max_px_width: f64, min_sz: u32, max_sz: u32) -> u32 {
    let mut units = 0.0f64;
    for ch in text.chars() {
        units += match ch {
            '.' | ':' | '/' | ' ' | 'i' | 'I' | '1' => 0.38,
            '°' | '-' => 0.42,
            '%' | 'M' | 'W' | 'G' => 0.72,
            _ => 0.60,
        };
    }
    if units <= 0.1 {
        return max_sz;
    }
    ((max_px_width / units).floor() as u32).clamp(min_sz, max_sz)
}

/// Escapes XML special characters inside dynamic SVG `<text>` nodes.
fn escape_stat_svg_text(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Formats compact throughput tokens (`"12.4 MB/s"` -> `"12.4M"`, `"840 KB/s"` -> `"840K"`) so
/// Network & Disk I/O render at giant 34–38px text on a 144×144 key!
fn compact_rate_token(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() || t == "--" {
        return "--".to_string();
    }
    let no_sec = t.trim_end_matches("/s").trim();
    if let Some(num_part) = no_sec.strip_suffix("GB").or_else(|| no_sec.strip_suffix("G")) {
        return format!("{}G", num_part.trim());
    }
    if let Some(num_part) = no_sec.strip_suffix("MB").or_else(|| no_sec.strip_suffix("M")) {
        return format!("{}M", num_part.trim());
    }
    if let Some(num_part) = no_sec.strip_suffix("KB").or_else(|| no_sec.strip_suffix("K")) {
        if let Ok(v) = num_part.trim().parse::<f64>() {
            return format!("{:.0}K", v);
        }
        return format!("{}K", num_part.trim());
    }
    if let Some(num_part) = no_sec.strip_suffix('B') {
        if let Ok(v) = num_part.trim().parse::<f64>() {
            return format!("{:.0}B", v);
        }
    }
    no_sec.to_string()
}

/// Formats temperatures cleanly with a crisp degree sign (`"54C"` / `"54.2°C"` -> `"54°C"`).
fn compact_temp_token(raw: &str) -> String {
    let t = raw.trim();
    if let Some(v) = parse_leading_f64(t) {
        format!("{:.0}°C", v)
    } else if t.is_empty() {
        "--".to_string()
    } else {
        t.to_string()
    }
}

/// Formats ping latencies cleanly as rounded whole milliseconds (`"14.3ms"` -> `"14ms"`).
fn compact_ping_token(raw: &str) -> String {
    let t = raw.trim();
    if let Some(v) = parse_leading_f64(t) {
        format!("{:.0}ms", v)
    } else if t.is_empty() {
        "--".to_string()
    } else {
        t.to_string()
    }
}

/// Paints the user's chosen metric onto a high-contrast 144×144px Style 5 OLED SVG image and sends
/// it straight to the Stream Deck key — using giant single-line numbers (`54–66px`) or stacked
/// 2-line layouts (`34–48px`) so every stat is effortlessly readable at a glance without clipping!
pub async fn update_stat_button_ui(
    engine: &PluginEngine,
    i: &Instance,
    s: &StatisticsSettings,
    stats: &serde_json::Value,
) -> OpenActionResult<()> {
    if s.display_stat == "None" || s.display_stat.is_empty() {
        let render_key = format!("NONE|{}", s.img_default.len());
        if engine
            .last_stat_renders
            .get(&i.instance_id)
            .map(|r| r.value() == &render_key)
            .unwrap_or(false)
        {
            return Ok(());
        }
        engine.last_stat_renders.insert(i.instance_id.clone(), render_key);
        crate::engine::apply_action_icon(
            i,
            "com.linuxcitizen.starcitizen.Statistics",
            &s.img_default,
        )
        .await;
        return Ok(());
    }

    // Build crisp 1-line hero OR 2-line stacked display values (`line1`, optional `line2`, `line2_is_sub`)
    let (line1, line2, line2_is_sub): (String, Option<String>, bool) = match s.display_stat.as_str() {
        "CPUTemp" | "CPU Temp" => (
            compact_temp_token(stats["cpu_temp"].as_str().unwrap_or("--")),
            None,
            false,
        ),
        "GPUTemp" => (
            compact_temp_token(stats["gpu_temp"].as_str().unwrap_or("--")),
            None,
            false,
        ),
        "SysTemp" => (
            compact_temp_token(stats["sys_temp"].as_str().unwrap_or("--")),
            None,
            false,
        ),
        "GPULoad" => (
            stats["gpu_load"].as_str().unwrap_or("--").to_string(),
            None,
            false,
        ),
        "InternetPing" => (
            compact_ping_token(stats["internet_ping"].as_str().unwrap_or("--")),
            None,
            false,
        ),
        "ServerPing" => (
            compact_ping_token(stats["server_ping"].as_str().unwrap_or("--")),
            None,
            false,
        ),
        "Uptime" => (
            stats["uptime"].as_str().unwrap_or("--").to_string(),
            None,
            false,
        ),
        "CPU" => {
            let sc_cpu = stats["cpu"].as_str().unwrap_or("--");
            let sys_pct = stats["cpu_sys_pct"].as_u64().unwrap_or(0);
            if sc_cpu != "--" && !sc_cpu.is_empty() {
                (format!("SC {}", sc_cpu), Some(format!("SYS {}%", sys_pct)), false)
            } else {
                (format!("{}%", sys_pct), None, false)
            }
        }
        "AllRAM" => {
            let sc_mem = stats["memory"].as_str().unwrap_or("--");
            let sys_gb = stats["sys_ram_gb"].as_str().unwrap_or("--");
            let tot_gb = stats["total_ram_gb"].as_f64().unwrap_or(32.0);
            if sc_mem != "--" && !sc_mem.is_empty() {
                (
                    format!("SC {}G", sc_mem),
                    Some(format!("{}/{:.0}G", sys_gb, tot_gb)),
                    false,
                )
            } else if sys_gb != "--" {
                (
                    format!("{}G", sys_gb),
                    Some(format!("OF {:.0} GB", tot_gb)),
                    true,
                )
            } else {
                ("--".to_string(), None, false)
            }
        }
        "GPUVRAM" => {
            let raw = stats["gpu_vram"].as_str().unwrap_or("--");
            if let Some((used_s, rest_s)) = raw.split_once('/') {
                let u = used_s.trim();
                let t_num = parse_leading_f64(rest_s.trim())
                    .map(|v| format!("{:.0}", v))
                    .unwrap_or_else(|| rest_s.trim().trim_end_matches("GB").trim().to_string());
                (format!("{}G", u), Some(format!("OF {} GB", t_num)), true)
            } else {
                (raw.to_string(), None, false)
            }
        }
        "Network" => {
            let dn = compact_rate_token(stats["net_down"].as_str().unwrap_or("--"));
            let up = compact_rate_token(stats["net_up"].as_str().unwrap_or("--"));
            (format!("DN {}", dn), Some(format!("UP {}", up)), false)
        }
        "GameIO" => {
            let raw = stats["game_io"].as_str().unwrap_or("--");
            if let Some((r, w)) = raw.split_once('/') {
                (
                    format!("R {}", compact_rate_token(r)),
                    Some(format!("W {}", compact_rate_token(w))),
                    false,
                )
            } else {
                (raw.to_string(), None, false)
            }
        }
        "SysIO" => {
            let raw = stats["sys_io"].as_str().unwrap_or("--");
            if let Some((r, w)) = raw.split_once('/') {
                (
                    format!("R {}", compact_rate_token(r)),
                    Some(format!("W {}", compact_rate_token(w))),
                    false,
                )
            } else {
                (raw.to_string(), None, false)
            }
        }
        _ => ("--".to_string(), None, false),
    };

    let alert_key = match s.display_stat.as_str() {
        "AllRAM" => "ram",
        "CPUTemp" | "CPU Temp" => "cpu_temp",
        "GPUTemp" => "gpu_temp",
        "GPULoad" => "gpu_load",
        "SysTemp" => "sys_temp",
        "CPU" => "cpu",
        "InternetPing" => "internet_ping",
        "ServerPing" => "server_ping",
        "GPUVRAM" => "gpu_vram",
        _ => "",
    };
    let alert_level = if alert_key.is_empty() {
        "normal"
    } else {
        stats["alerts"][alert_key].as_str().unwrap_or("normal")
    };
    let val_color = level_to_hex(alert_level);

    // Skip identical SVG re-renders to save CPU & WebSocket bandwidth (color included in key!)
    let render_key = format!(
        "{}|{}|{:?}|{}|{}",
        s.display_stat,
        line1,
        line2,
        val_color,
        s.img_default.len()
    );
    if engine
        .last_stat_renders
        .get(&i.instance_id)
        .map(|r| r.value() == &render_key)
        .unwrap_or(false)
    {
        return Ok(());
    }
    engine.last_stat_renders.insert(i.instance_id.clone(), render_key);

    let display_title = match s.display_stat.as_str() {
        "AllRAM" => "RAM",
        "CPUTemp" | "CPU Temp" => "CPU TEMP",
        "GPUTemp" => "GPU TEMP",
        "GPULoad" => "GPU LOAD",
        "SysTemp" => "SYS TEMP",
        "CPU" => "CPU",
        "Network" => "NETWORK",
        "InternetPing" => "NET PING",
        "ServerPing" => "SC PING",
        "GPUVRAM" => "VRAM",
        "GameIO" => "SC DISK",
        "SysIO" => "SYS DISK",
        "Uptime" => "UPTIME",
        _ => s.display_stat.as_str(),
    };

    let title_upper = display_title.to_uppercase();
    let title_font_size = fit_condensed_font(&title_upper, 130.0, 18, 28);
    let font_fam = "Open Sans Condensed, DejaVu Sans Condensed, Liberation Sans Narrow, Arial Narrow, sans-serif";

    let bg_svg = if !s.img_default.is_empty() {
        format!(
            "<image x='0' y='0' width='144' height='144' href='{}' preserveAspectRatio='xMidYMid slice' />\
             <rect width='144' height='144' fill='rgba(0,0,0,0.52)' />",
            s.img_default
        )
    } else {
        "<rect width='144' height='144' fill='#000000' />\
         <rect x='3' y='3' width='138' height='138' rx='16' fill='none' stroke='rgba(255,255,255,0.10)' stroke-width='1.5' />"
            .to_string()
    };

    let alert_frame = if alert_level != "normal" {
        format!(
            "<rect x='3' y='3' width='138' height='138' rx='16' fill='none' stroke='{}' stroke-width='5' opacity='0.95' />",
            val_color
        )
    } else {
        String::new()
    };

    let body_svg = if let Some(ref l2) = line2 {
        if line2_is_sub {
            // Giant primary value (`48px` max) + crisp subtitle (`26px` max) — e.g. `11.4G` / `OF 32 GB`
            let f1 = fit_condensed_font(&line1, 134.0, 28, 52);
            let f2 = fit_condensed_font(l2, 130.0, 18, 26);
            format!(
                "<text x='72' y='88' font-size='{}' fill='{}' text-anchor='middle' font-weight='900' font-family='{}'>{}</text>\
                 <text x='72' y='121' font-size='{}' fill='#a9d8f5' text-anchor='middle' font-weight='800' font-family='{}'>{}</text>",
                f1,
                val_color,
                font_fam,
                escape_stat_svg_text(&line1),
                f2,
                font_fam,
                escape_stat_svg_text(l2),
            )
        } else {
            // Balanced dual big-value stack (`38px` max each) — e.g. `DN 12.4M` / `UP 1.2M` or `SC 34%` / `SYS 52%`
            let f1 = fit_condensed_font(&line1, 134.0, 22, 38);
            let f2 = fit_condensed_font(l2, 134.0, 22, 38);
            format!(
                "<text x='72' y='81' font-size='{}' fill='{}' text-anchor='middle' font-weight='900' font-family='{}'>{}</text>\
                 <text x='72' y='121' font-size='{}' fill='#eaf6ff' text-anchor='middle' font-weight='900' font-family='{}'>{}</text>",
                f1,
                val_color,
                font_fam,
                escape_stat_svg_text(&line1),
                f2,
                font_fam,
                escape_stat_svg_text(l2),
            )
        }
    } else {
        // Giant single-line hero readout (`64px` max!) — e.g. `54°C`, `42%`, `14ms`
        let f1 = fit_condensed_font(&line1, 134.0, 24, 64);
        let y1 = if f1 >= 56 { 109 } else if f1 >= 44 { 104 } else { 99 };
        format!(
            "<text x='72' y='{}' font-size='{}' fill='{}' text-anchor='middle' font-weight='900' font-family='{}'>{}</text>",
            y1,
            f1,
            val_color,
            font_fam,
            escape_stat_svg_text(&line1),
        )
    };

    let svg = format!(
        "<svg width='144' height='144' xmlns='http://www.w3.org/2000/svg'>\
         {}{}\
         <text x='72' y='32' font-size='{}' fill='#d6f2ff' text-anchor='middle' font-weight='900' font-family='{}'>{}</text>\
         <line x1='20' y1='41' x2='124' y2='41' stroke='rgba(0,240,255,0.25)' stroke-width='1.5'/>\
         {}\
         <rect x='26' y='132' width='92' height='5' rx='2.5' fill='{}'/>\
         </svg>",
        bg_svg,
        alert_frame,
        title_font_size,
        font_fam,
        escape_stat_svg_text(&title_upper),
        body_svg,
        val_color
    );
    let b64 = general_purpose::STANDARD.encode(svg);
    let _ = i.set_image(Some(format!("data:image/svg+xml;base64,{}", b64)), None).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_sensors_temp_c_utf8_and_c_locale() {
        assert_eq!(extract_sensors_temp_c("Tctl:         +54.2°C"), Some("54.2C".to_string()));
        assert_eq!(
            extract_sensors_temp_c("Package id 0:  +61.6 C  (high = +80.0 C, crit = +100.0 C)"),
            Some("61.6C".to_string())
        );
        assert_eq!(extract_sensors_temp_c("edge:         +48.0 C  (crit = +100.0 C)"), Some("48.0C".to_string()));
        assert_eq!(extract_sensors_temp_c("fan1:        1200 RPM"), None);
        assert_eq!(compact_temp_token("54.2C"), "54°C");
        assert_eq!(compact_temp_token("61.6C"), "62°C");
    }

    #[test]
    fn test_format_bytes_scales_up_to_gb() {
        assert_eq!(format_bytes(500.0), "500 B/s");
        assert_eq!(format_bytes(2048.0), "2.0 KB/s");
        assert_eq!(format_bytes(5.5 * 1024.0 * 1024.0), "5.5 MB/s");
        assert_eq!(format_bytes(2.25 * 1024.0 * 1024.0 * 1024.0), "2.2 GB/s");
    }
}
