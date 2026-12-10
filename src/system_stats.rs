use crate::logger::hostname_str;
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStats {
    pub cpu: u8,
    pub ram_used_percent: u8,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub temp: f64,
    pub uptime_sec: u64,
    pub controller_ram_mb: f64,
    pub controller_heap_used_mb: f64,
    pub mihomo_ram_mb: f64,
    pub mihomo_ram_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiInfo {
    pub success: bool,
    pub ssid: String,
    pub key: String,
    pub encryption: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct HwidInfo {
    pub success: bool,
    pub hwid: String,
    pub mac: String,
    pub model: String,
    pub os: String,
    #[serde(rename = "verOs")]
    pub ver_os: String,
}

pub struct SystemMonitor {
    cpu_load: Arc<AtomicU8>,
    http: Client,
}

impl SystemMonitor {
    pub fn new(http: Client) -> Self {
        let cpu_load = Arc::new(AtomicU8::new(0));
        let cpu_clone = Arc::clone(&cpu_load);

        tokio::spawn(async move {
            let mut prev: Option<(u64, u64)> = None;
            let mut interval = tokio::time::interval(Duration::from_secs(2));
            loop {
                interval.tick().await;
                if let Some((idle, total)) = read_proc_stat_totals() {
                    if let Some((prev_idle, prev_total)) = prev {
                        let d_idle = idle.saturating_sub(prev_idle);
                        let d_total = total.saturating_sub(prev_total);
                        if d_total > 0 {
                            let pct = ((1.0 - (d_idle as f64 / d_total as f64)) * 100.0)
                                .round()
                                .clamp(0.0, 100.0) as u8;
                            cpu_clone.store(pct, Ordering::Relaxed);
                        }
                    }
                    prev = Some((idle, total));
                }
            }
        });

        Self { cpu_load, http }
    }

    pub fn stats(&self) -> SystemStats {
        let (ram_used_percent, ram_used_mb, ram_total_mb) = read_meminfo();
        let temp = read_cpu_temp();
        let uptime_sec = read_uptime_sec();
        let rss_mb = read_self_rss_mb();
        let mihomo_ram_bytes = read_process_rss_bytes("mihomo");
        let mihomo_ram_mb = ((mihomo_ram_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0;

        SystemStats {
            cpu: self.cpu_load.load(Ordering::Relaxed),
            ram_used_percent,
            ram_used_mb,
            ram_total_mb,
            temp,
            uptime_sec,
            controller_ram_mb: rss_mb,
            controller_heap_used_mb: rss_mb,
            mihomo_ram_mb,
            mihomo_ram_bytes,
        }
    }

    pub async fn get_wifi_info(&self) -> WifiInfo {
        // 1. OpenWrt /etc/config/wireless if present
        if let Ok(content) = fs::read_to_string("/etc/config/wireless") {
            let mut ssid = String::new();
            let mut key = String::new();
            let mut encryption = "WPA".to_string();
            for raw in content.lines() {
                let line = raw.trim();
                if line.starts_with("option ssid") {
                    ssid = extract_uci_option(line);
                } else if line.starts_with("option key") {
                    key = extract_uci_option(line);
                } else if line.starts_with("option encryption") {
                    let enc = extract_uci_option(line).to_lowercase();
                    if enc.contains("wep") {
                        encryption = "WEP".to_string();
                    } else if enc == "none" {
                        encryption = "nopass".to_string();
                    }
                }
            }
            if !ssid.is_empty() {
                return WifiInfo {
                    success: true,
                    ssid,
                    key,
                    encryption,
                };
            }
        }

        // 2. Keenetic RCI API (works natively on aarch64 KN-1812 without ndmq!)
        for ap in [
            "http://127.0.0.1:79/rci/show/interface/WifiMaster0/AccessPoint0",
            "http://127.0.0.1:79/rci/show/interface/WifiMaster1/AccessPoint0",
        ] {
            if let Ok(resp) = self.http.get(ap).timeout(Duration::from_secs(2)).send().await {
                if resp.status().is_success() {
                    if let Ok(val) = resp.json::<Value>().await {
                        let ssid = val
                            .get("ssid")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if !ssid.is_empty() {
                            let key = val
                                .get("wpa-psk")
                                .or_else(|| val.get("key"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            let encryption = if key.is_empty() { "nopass" } else { "WPA" }.to_string();
                            return WifiInfo {
                                success: true,
                                ssid,
                                key,
                                encryption,
                            };
                        }
                    }
                }
            }
        }

        // 3. Fallback to ndmq if present
        #[cfg(target_os = "linux")]
        {
            if let Ok(out) = std::process::Command::new("sh")
                .arg("-c")
                .arg(r#"/opt/bin/ndmq -x -p "show interface WifiMaster0/AccessPoint0" 2>/dev/null || /bin/ndmq -x -p "show interface WifiMaster0/AccessPoint0" 2>/dev/null"#)
                .output()
            {
                let xml = String::from_utf8_lossy(&out.stdout);
                if let Some(ssid) = extract_xml_tag(&xml, "ssid") {
                    let key = extract_xml_tag(&xml, "wpa-psk")
                        .or_else(|| extract_xml_tag(&xml, "key"))
                        .unwrap_or_default();
                    return WifiInfo {
                        success: true,
                        ssid,
                        key,
                        encryption: "WPA".to_string(),
                    };
                }
            }
        }

        WifiInfo {
            success: true,
            ssid: format!("{}-WiFi", hostname_str()),
            key: String::new(),
            encryption: "WPA".to_string(),
        }
    }

    pub async fn get_hardware_info(&self) -> HwidInfo {
        let mut mac = String::new();
        for iface in ["br0", "eth0", "eth2", "eth3", "ra0", "wlan0"] {
            if let Ok(raw) = fs::read_to_string(format!("/sys/class/net/{}/address", iface)) {
                let m = raw.trim().to_uppercase();
                if m.len() >= 17 && m != "00:00:00:00:00:00" {
                    mac = m;
                    break;
                }
            }
        }
        if mac.is_empty() {
            mac = "00:11:22:33:44:55".to_string();
        }

        let mut model = "Keenetic Ultra KN-1812".to_string();
        let mut ver_os = "KeeneticOS 4.x".to_string();

        // Try RCI /rci/show/version first (native on Keenetic aarch64)
        if let Ok(resp) = self
            .http
            .get("http://127.0.0.1:79/rci/show/version")
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(v) = resp.json::<Value>().await {
                    if let Some(m) = v.get("model").and_then(|x| x.as_str()) {
                        if !m.trim().is_empty() {
                            model = format!("Keenetic {}", m.trim());
                        }
                    }
                    if let Some(rel) = v.get("release").and_then(|x| x.as_str()) {
                        if !rel.trim().is_empty() {
                            ver_os = format!("KeeneticOS {}", rel.trim());
                        }
                    }
                }
            }
        }

        let mut hasher = DefaultHasher::new();
        mac.hash(&mut hasher);
        model.hash(&mut hasher);
        let hwid = format!("{:016x}", hasher.finish());

        HwidInfo {
            success: true,
            hwid,
            mac,
            model,
            os: "Linux".to_string(),
            ver_os,
        }
    }
}

fn read_proc_stat_totals() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/stat").ok()?;
    let first = text.lines().next()?;
    if !first.starts_with("cpu ") {
        return None;
    }
    let nums: Vec<u64> = first
        .split_whitespace()
        .skip(1)
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    if nums.len() < 4 {
        return None;
    }
    let user = nums.first().copied().unwrap_or(0);
    let nice = nums.get(1).copied().unwrap_or(0);
    let system = nums.get(2).copied().unwrap_or(0);
    let idle = nums.get(3).copied().unwrap_or(0);
    let iowait = nums.get(4).copied().unwrap_or(0);
    let irq = nums.get(5).copied().unwrap_or(0);
    let softirq = nums.get(6).copied().unwrap_or(0);
    let steal = nums.get(7).copied().unwrap_or(0);

    let total_idle = idle + iowait;
    let total_active = user + nice + system + irq + softirq + steal;
    Some((total_idle, total_idle + total_active))
}

fn read_meminfo() -> (u8, u64, u64) {
    let Ok(text) = fs::read_to_string("/proc/meminfo") else {
        return (0, 0, 0);
    };
    let mut mem_total_kb: u64 = 0;
    let mut mem_avail_kb: u64 = 0;
    let mut mem_free_kb: u64 = 0;
    let mut buffers_kb: u64 = 0;
    let mut cached_kb: u64 = 0;

    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(key) = parts.next() else { continue };
        let Some(val) = parts.next().and_then(|v| v.parse::<u64>().ok()) else {
            continue;
        };
        match key {
            "MemTotal:" => mem_total_kb = val,
            "MemAvailable:" => mem_avail_kb = val,
            "MemFree:" => mem_free_kb = val,
            "Buffers:" => buffers_kb = val,
            "Cached:" => cached_kb = val,
            _ => {}
        }
    }
    if mem_total_kb == 0 {
        return (0, 0, 0);
    }
    let avail = if mem_avail_kb > 0 {
        mem_avail_kb
    } else {
        mem_free_kb + buffers_kb + cached_kb
    };
    let used = mem_total_kb.saturating_sub(avail);
    let pct = ((used as f64 / mem_total_kb as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    (pct, used / 1024, mem_total_kb / 1024)
}

fn read_cpu_temp() -> f64 {
    for path in [
        "/sys/class/thermal/thermal_zone0/temp",
        "/sys/class/thermal/thermal_zone1/temp",
    ] {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(num) = raw.trim().parse::<f64>() {
                let c = if num > 1000.0 { num / 1000.0 } else { num };
                return (c * 10.0).round() / 10.0;
            }
        }
    }
    0.0
}

fn read_uptime_sec() -> u64 {
    if let Ok(raw) = fs::read_to_string("/proc/uptime") {
        if let Some(first) = raw.split_whitespace().next() {
            if let Ok(v) = first.parse::<f64>() {
                return v as u64;
            }
        }
    }
    0
}

fn read_self_rss_mb() -> f64 {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(kb_str) = rest.split_whitespace().next() {
                    if let Ok(kb) = kb_str.parse::<f64>() {
                        return ((kb / 1024.0) * 10.0).round() / 10.0;
                    }
                }
            }
        }
    }
    0.0
}

pub fn read_process_rss_bytes(proc_name: &str) -> u64 {
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = fs::read_dir("/proc") else {
            return 0;
        };
        let mut total_bytes: u64 = 0;
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let s = fname.to_string_lossy();
            if !s.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let Ok(status) = fs::read_to_string(entry.path().join("status")) else {
                continue;
            };
            let mut matched = false;
            let mut rss_kb: u64 = 0;
            for line in status.lines() {
                if let Some(rest) = line.strip_prefix("Name:") {
                    if rest.trim() == proc_name {
                        matched = true;
                    } else {
                        break;
                    }
                } else if let Some(rest) = line.strip_prefix("VmRSS:") {
                    if let Some(kb_str) = rest.split_whitespace().next() {
                        rss_kb = kb_str.parse::<u64>().unwrap_or(0);
                    }
                }
            }
            if matched && rss_kb > 0 {
                total_bytes = total_bytes.saturating_add(rss_kb * 1024);
            }
        }
        return total_bytes;
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = proc_name;
        0
    }
}

fn extract_uci_option(line: &str) -> String {
    if let Some(i) = line.find('\'') {
        if let Some(j) = line[i + 1..].find('\'') {
            return line[i + 1..i + 1 + j].to_string();
        }
    }
    if let Some(i) = line.find('"') {
        if let Some(j) = line[i + 1..].find('"') {
            return line[i + 1..i + 1 + j].to_string();
        }
    }
    line.split_whitespace().nth(2).unwrap_or("").to_string()
}

#[allow(dead_code)]
fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    let val = xml[start..end].trim();
    if val.is_empty() {
        None
    } else {
        Some(val.to_string())
    }
}
