use serde::Serialize;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub port: u16,
    pub data_dir: PathBuf,
    pub mihomo_config_path: PathBuf,
    pub clients_rules_path: PathBuf,
    pub clients_db_path: PathBuf,
    pub traffic_db_path: PathBuf,
    pub dpi_settings_path: PathBuf,
    pub app_mode_path: PathBuf,
    pub log_ru_path: PathBuf,
    pub tor_bridges_path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticCheck {
    pub id: String,
    pub title: String,
    pub status: String, // "ok" | "warn" | "error"
    pub detail: String,
}

impl AppConfig {
    pub fn load() -> Self {
        let port = env::var("PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(4000);

        let data_dir = resolve_data_dir();
        let mihomo_config_path = resolve_mihomo_config_path(&data_dir);
        let clients_rules_path = mihomo_config_path
            .parent()
            .map(|p| p.join("clients_rules.yaml"))
            .unwrap_or_else(|| data_dir.join("clients_rules.yaml"));

        Self {
            port,
            clients_db_path: data_dir.join("clients_db.json"),
            traffic_db_path: data_dir.join("traffic_db.json"),
            dpi_settings_path: data_dir.join("dpi_settings.json"),
            app_mode_path: data_dir.join("app_mode.json"),
            log_ru_path: data_dir.join("log_ru.txt"),
            tor_bridges_path: data_dir.join("tor_bridges.json"),
            data_dir,
            mihomo_config_path,
            clients_rules_path,
        }
    }

    pub fn active_config_path(&self) -> PathBuf {
        if let Ok(p) = env::var("MIHOMO_CONFIG_PATH") {
            let pb = PathBuf::from(p);
            if pb.exists() {
                return pb;
            }
        }
        let opt = PathBuf::from("/opt/etc/mihomo/config.yaml");
        if opt.exists() {
            return opt;
        }
        if self.mihomo_config_path.exists() {
            return self.mihomo_config_path.clone();
        }
        self.data_dir.join("config.yaml")
    }

    #[allow(dead_code)]
    pub fn local_config_path(&self) -> PathBuf {
        self.data_dir.join("config.yaml")
    }

    pub fn rules_dir(&self) -> PathBuf {
        self.active_config_path()
            .parent()
            .map(|p| p.join("rules"))
            .unwrap_or_else(|| self.data_dir.join("rules"))
    }

    pub fn proxy_providers_dir(&self) -> PathBuf {
        self.active_config_path()
            .parent()
            .map(|p| p.join("proxy_providers"))
            .unwrap_or_else(|| self.data_dir.join("proxy_providers"))
    }
}

fn resolve_data_dir() -> PathBuf {
    if let Ok(d) = env::var("DATA_DIR") {
        let pb = PathBuf::from(d);
        if pb.exists() {
            return pb;
        }
    }
    if let Ok(cwd) = env::current_dir() {
        if cwd.join("config.yaml").exists() || cwd.join("clients_rules.yaml").exists() {
            return cwd;
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            if parent.join("config.yaml").exists()
                || parent.join("clients_db.json").exists()
                || parent.starts_with("/opt")
            {
                return parent.to_path_buf();
            }
        }
    }
    let opt_dir = PathBuf::from("/opt/root/mihomo-controller");
    if opt_dir.exists() {
        return opt_dir;
    }
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn resolve_mihomo_config_path(data_dir: &Path) -> PathBuf {
    if let Ok(p) = env::var("MIHOMO_CONFIG_PATH") {
        return PathBuf::from(p);
    }
    let opt = PathBuf::from("/opt/etc/mihomo/config.yaml");
    if opt.exists() {
        return opt;
    }
    data_dir.join("config.yaml")
}

/// Parses `external-controller` and `secret` from Mihomo config.yaml,
/// respecting `MIHOMO_API_HOST`, `MIHOMO_API_PORT`, and `MIHOMO_SECRET` env overrides.
pub fn extract_mihomo_controller_settings(yaml_text: &str) -> (String, u16, Option<String>) {
    let mut host = "127.0.0.1".to_string();
    let mut port: u16 = 9090;
    let mut secret: Option<String> = None;

    for raw_line in yaml_text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !raw_line.starts_with(' ') && !raw_line.starts_with('\t') {
            if let Some(rest) = trimmed.strip_prefix("external-controller:") {
                let val = strip_yaml_scalar(rest);
                if let Some((h, p)) = val.rsplit_once(':') {
                    if let Ok(parsed_port) = p.parse::<u16>() {
                        port = parsed_port;
                    }
                    let clean_h = h.trim_matches(|c| c == '[' || c == ']');
                    if !clean_h.is_empty() && clean_h != "0.0.0.0" && clean_h != "::" {
                        host = clean_h.to_string();
                    }
                }
            } else if let Some(rest) = trimmed.strip_prefix("secret:") {
                let val = strip_yaml_scalar(rest);
                if !val.is_empty() {
                    secret = Some(val);
                }
            }
        }
    }

    if let Ok(h) = env::var("MIHOMO_API_HOST") {
        if !h.trim().is_empty() {
            host = h.trim().to_string();
        }
    }
    if let Ok(p) = env::var("MIHOMO_API_PORT") {
        if let Ok(parsed) = p.parse::<u16>() {
            port = parsed;
        }
    }
    if let Ok(s) = env::var("MIHOMO_SECRET") {
        let t = s.trim();
        if !t.is_empty() {
            secret = Some(t.to_string());
        }
    }

    (host, port, secret)
}

fn strip_yaml_scalar(raw: &str) -> String {
    let mut val = raw.trim();
    // Strip inline comment only when unquoted
    if !(val.starts_with('"') || val.starts_with('\'')) {
        if let Some(idx) = val.find(" #") {
            val = val[..idx].trim();
        }
    }
    val.trim_matches(|c| c == '"' || c == '\'').trim().to_string()
}

/// Auto-detects the XKeen / Mihomo init script path (handles S05xkeen on XKeen 2.x, S99xkeen, S99mihomo, S99clash).
pub fn find_xkeen_init_script() -> Option<PathBuf> {
    if let Ok(custom) = env::var("XKEEN_INIT") {
        let pb = PathBuf::from(custom);
        if pb.exists() {
            return Some(pb);
        }
    }
    let candidates = [
        "/opt/etc/init.d/S05xkeen",
        "/opt/etc/init.d/S99xkeen",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    if let Ok(entries) = fs::read_dir("/opt/etc/init.d") {
        let mut matches: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with('S') && n.to_lowercase().contains("xkeen"))
                    .unwrap_or(false)
            })
            .collect();
        matches.sort();
        if let Some(first) = matches.into_iter().next() {
            return Some(first);
        }
    }
    for fallback in ["/opt/etc/init.d/S99mihomo", "/opt/etc/init.d/S99clash"] {
        let p = PathBuf::from(fallback);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn find_mihomo_binary() -> Option<PathBuf> {
    for candidate in ["/opt/sbin/mihomo", "/opt/bin/mihomo", "/usr/bin/mihomo"] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

pub fn find_controller_init_script() -> Option<PathBuf> {
    for candidate in [
        "/opt/etc/init.d/S99mihomo-controller",
        "/opt/etc/init.d/S99vpn-updater-web",
    ] {
        let p = PathBuf::from(candidate);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

/// Validates config.yaml against all Wi-Fi connectivity pitfalls on Keenetic + XKeen + Mihomo.
pub fn check_config_wifi_health(yaml_text: &str) -> Vec<DiagnosticCheck> {
    let mut checks = Vec::new();
    let lines: Vec<&str> = yaml_text.lines().collect();

    let mut in_rules = false;
    let mut first_reject_idx: Option<usize> = None;
    let mut first_vpn_rule_idx: Option<usize> = None;
    let mut lan_192_idx: Option<usize> = None;
    let mut dhcp_idx: Option<usize> = None;
    let mut captive_apple_idx: Option<usize> = None;
    let mut captive_android_idx: Option<usize> = None;
    let mut captive_msft_idx: Option<usize> = None;
    let mut legacy_geoip_no_flag = false;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed == "rules:" {
            in_rules = true;
            continue;
        }
        if in_rules {
            if !line.is_empty()
                && !line.starts_with(' ')
                && !line.starts_with('\t')
                && !trimmed.starts_with('#')
            {
                break;
            }
            if !trimmed.starts_with('-') {
                continue;
            }
            let lower = trimmed.to_lowercase();
            if lower.contains("192.168.0.0/16") && lower.contains("direct") && lan_192_idx.is_none() {
                lan_192_idx = Some(idx);
            }
            if (lower.contains("dst-port,67") || lower.contains("dst-port,68")) && lower.contains("direct") && dhcp_idx.is_none() {
                dhcp_idx = Some(idx);
            }
            if lower.contains("captive.apple.com") && lower.contains("direct") && captive_apple_idx.is_none() {
                captive_apple_idx = Some(idx);
            }
            if lower.contains("connectivitycheck.gstatic.com") && lower.contains("direct") && captive_android_idx.is_none() {
                captive_android_idx = Some(idx);
            }
            if lower.contains("msftconnecttest.com") && lower.contains("direct") && captive_msft_idx.is_none() {
                captive_msft_idx = Some(idx);
            }
            if (lower.ends_with(",reject") || lower.contains(",reject #")) && first_reject_idx.is_none() {
                first_reject_idx = Some(idx);
            }
            if (lower.contains("rule-set,") || lower.contains("geosite,"))
                && !lower.contains(",direct")
                && !lower.contains(",reject")
                && first_vpn_rule_idx.is_none()
            {
                first_vpn_rule_idx = Some(idx);
            }
            if (lower.starts_with("- geoip,") || lower.starts_with("-geoip,")) && !lower.contains("no-resolve") {
                legacy_geoip_no_flag = true;
            }
        }
    }

    let first_blocker = match (first_reject_idx, first_vpn_rule_idx) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    let lan_ok = match (lan_192_idx, first_blocker) {
        (Some(l), Some(b)) => l < b,
        (Some(_), None) => true,
        (None, _) => false,
    };
    let dhcp_ok = match (dhcp_idx, first_blocker) {
        (Some(d), Some(b)) => d < b,
        (Some(_), None) => true,
        (None, _) => false,
    };

    checks.push(DiagnosticCheck {
        id: "wifi_lan_dhcp_priority".to_string(),
        title: "Приоритет LAN / DHCP / Broadcast правил".to_string(),
        status: if lan_ok && dhcp_ok { "ok" } else { "error" }.to_string(),
        detail: if lan_ok && dhcp_ok {
            "Локальные подсети и DHCP/mDNS/NTP идут напрямую (DIRECT) до любых блокировок и VPN".to_string()
        } else {
            "LAN (192.168.0.0/16) или DHCP (UDP 67/68) отсутствуют либо стоят после REJECT/VPN правил — это блокирует подключение Wi-Fi устройств!".to_string()
        },
    });

    let captive_ok = [captive_apple_idx, captive_android_idx, captive_msft_idx]
        .into_iter()
        .all(|opt| match (opt, first_blocker) {
            (Some(c), Some(b)) => c < b,
            (Some(_), None) => true,
            (None, _) => false,
        });
    checks.push(DiagnosticCheck {
        id: "wifi_captive_portal".to_string(),
        title: "Обход Captive Portal (Android / iOS / Windows)".to_string(),
        status: if captive_ok { "ok" } else { "warn" }.to_string(),
        detail: if captive_ok {
            "Проверки подключения ОС (gstatic, apple, msftconnecttest) направлены в DIRECT".to_string()
        } else {
            "Домены проверки интернета (captive.apple.com / connectivitycheck.gstatic.com / msftconnecttest.com) не защищены DIRECT до VPN-правил — телефоны могут писать «Без доступа к интернету»".to_string()
        },
    });

    let has_doh = yaml_text.contains("https://") || yaml_text.contains("tls://");
    let has_default_ns = yaml_text.contains("default-nameserver:");
    let has_fake_ip = yaml_text.contains("enhanced-mode: fake-ip");
    let has_fake_ip_filter = yaml_text.contains("fake-ip-filter:");

    checks.push(DiagnosticCheck {
        id: "dns_bootstrap".to_string(),
        title: "DNS Bootstrap (default-nameserver) и fake-ip-filter".to_string(),
        status: if (!has_doh || has_default_ns) && (!has_fake_ip || has_fake_ip_filter) {
            "ok"
        } else {
            "error"
        }
        .to_string(),
        detail: if has_doh && !has_default_ns {
            "Используется DoH/DoT без default-nameserver — при старте роутера DNS-резолвер не сможет поднять DoH!".to_string()
        } else if has_fake_ip && !has_fake_ip_filter {
            "Включен fake-ip без fake-ip-filter — локальные и Wi-Fi check домены получат фейковые IP".to_string()
        } else {
            "Bootstrap DNS и фильтры настроены корректно".to_string()
        },
    });

    checks.push(DiagnosticCheck {
        id: "geo_rules".to_string(),
        title: "Безопасность GeoIP/GeoSite правил (без лишней нагрузки ОЗУ)".to_string(),
        status: if legacy_geoip_no_flag { "warn" } else { "ok" }.to_string(),
        detail: if legacy_geoip_no_flag {
            "Обнаружено правило GEOIP без no-resolve — возможны задержки DNS при отсутствии GeoIP.dat".to_string()
        } else {
            "Используются лёгкие RULE-SET .mrs правила без блокирующего GeoIP-резолва".to_string()
        },
    });

    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_secret_and_controller() {
        let yaml = r#"
port: 7890
external-controller: 0.0.0.0:9095
secret: "my-secret-key"
"#;
        let (h, p, s) = extract_mihomo_controller_settings(yaml);
        assert_eq!(h, "127.0.0.1");
        assert_eq!(p, 9095);
        assert_eq!(s.as_deref(), Some("my-secret-key"));
    }

    #[test]
    fn wifi_health_detects_missing_rules() {
        let bad = "dns:\n  nameserver:\n    - https://dns.adguard-dns.com/dns-query\nrules:\n  - RULE-SET,adlist@domain,REJECT\n  - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve\n";
        let res = check_config_wifi_health(bad);
        assert_eq!(res.iter().find(|c| c.id == "wifi_lan_dhcp_priority").unwrap().status, "error");
        assert_eq!(res.iter().find(|c| c.id == "dns_bootstrap").unwrap().status, "error");
    }

    #[test]
    fn shipped_config_yaml_passes_all_wifi_health_checks() {
        let yaml = include_str!("../config.yaml");
        let checks = check_config_wifi_health(yaml);
        for c in &checks {
            assert_eq!(c.status, "ok", "Check {} failed: {}", c.id, c.detail);
        }
    }
}
