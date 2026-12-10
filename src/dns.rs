use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsConfig {
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default)]
    pub ipv6: bool,
    #[serde(default = "default_enhanced_mode")]
    pub enhanced_mode: String,
    #[serde(default = "default_listen")]
    pub listen: String,
    #[serde(default = "default_bootstrap_dns")]
    pub default_nameserver: Vec<String>,
    #[serde(default = "default_nameservers")]
    pub nameserver: Vec<String>,
    #[serde(default)]
    pub fallback_enabled: bool,
    #[serde(default)]
    pub fallback: Vec<String>,
    #[serde(default = "default_true")]
    pub fallback_filter_geoip: bool,
    #[serde(default = "default_geoip_code")]
    pub fallback_filter_geoip_code: String,
    #[serde(default = "default_ipcidr")]
    pub fallback_filter_ipcidr: Vec<String>,
    #[serde(default = "default_fake_ip_range")]
    pub fake_ip_range: String,
    #[serde(default = "default_wifi_safe_fake_ip_filter")]
    pub fake_ip_filter: Vec<String>,
    #[serde(default = "default_true")]
    pub use_hosts: bool,
}

fn default_true() -> bool {
    true
}
fn default_enhanced_mode() -> String {
    "redir-host".to_string()
}
fn default_listen() -> String {
    "127.0.0.1:1053".to_string()
}
fn default_geoip_code() -> String {
    "RU".to_string()
}
fn default_fake_ip_range() -> String {
    "198.18.0.1/16".to_string()
}

pub fn default_bootstrap_dns() -> Vec<String> {
    vec![
        "94.140.14.14".to_string(),
        "77.88.8.8".to_string(),
        "1.1.1.1".to_string(),
    ]
}

pub fn default_nameservers() -> Vec<String> {
    vec![
        "https://dns.adguard-dns.com/dns-query".to_string(),
        "94.140.14.14".to_string(),
        "1.1.1.1".to_string(),
    ]
}

fn default_ipcidr() -> Vec<String> {
    vec!["240.0.0.0/4".to_string()]
}

pub fn default_wifi_safe_fake_ip_filter() -> Vec<String> {
    vec![
        "*.lan".to_string(),
        "*.local".to_string(),
        "*.arpa".to_string(),
        "*.keenetic.io".to_string(),
        "*.keenetic.net".to_string(),
        "my.keenetic.net".to_string(),
        "+.msftconnecttest.com".to_string(),
        "+.msftncsi.com".to_string(),
        "captive.apple.com".to_string(),
        "connectivitycheck.gstatic.com".to_string(),
        "connectivitycheck.android.com".to_string(),
        "clients3.google.com".to_string(),
        "clients4.google.com".to_string(),
        "detectportal.firefox.com".to_string(),
        "time.*.com".to_string(),
        "ntp.*.com".to_string(),
        "+.pool.ntp.org".to_string(),
    ]
}

impl Default for DnsConfig {
    fn default() -> Self {
        Self {
            enable: true,
            ipv6: false,
            enhanced_mode: default_enhanced_mode(),
            listen: default_listen(),
            default_nameserver: default_bootstrap_dns(),
            nameserver: default_nameservers(),
            fallback_enabled: false,
            fallback: Vec::new(),
            fallback_filter_geoip: true,
            fallback_filter_geoip_code: default_geoip_code(),
            fallback_filter_ipcidr: default_ipcidr(),
            fake_ip_range: default_fake_ip_range(),
            fake_ip_filter: default_wifi_safe_fake_ip_filter(),
            use_hosts: true,
        }
    }
}

#[derive(PartialEq)]
enum DnsSubSection {
    None,
    DefaultNameserver,
    Nameserver,
    Fallback,
    FallbackFilter,
    FallbackFilterIpcidr,
    FakeIpFilter,
}

pub fn parse_dns_config(yaml_content: &str) -> DnsConfig {
    let mut cfg = DnsConfig {
        default_nameserver: Vec::new(),
        nameserver: Vec::new(),
        fallback_filter_ipcidr: Vec::new(),
        fake_ip_filter: Vec::new(),
        ..Default::default()
    };

    let mut in_dns = false;
    let mut sub = DnsSubSection::None;

    for raw_line in yaml_content.lines() {
        let trimmed = raw_line.trim();
        if trimmed == "dns:" {
            in_dns = true;
            continue;
        }
        if !in_dns {
            continue;
        }
        if !raw_line.is_empty()
            && !raw_line.starts_with(' ')
            && !raw_line.starts_with('\t')
            && !trimmed.starts_with('#')
        {
            break;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        // Top-level dns key (indent 2) vs nested list/key
        let indent = raw_line.chars().take_while(|c| *c == ' ').count();
        if indent <= 2 && trimmed.contains(':') && !trimmed.starts_with('-') {
            sub = DnsSubSection::None;
            if let Some(v) = trimmed.strip_prefix("enable:") {
                cfg.enable = strip_scalar(v) == "true";
            } else if let Some(v) = trimmed.strip_prefix("ipv6:") {
                cfg.ipv6 = strip_scalar(v) == "true";
            } else if let Some(v) = trimmed.strip_prefix("use-hosts:") {
                cfg.use_hosts = strip_scalar(v) == "true";
            } else if let Some(v) = trimmed.strip_prefix("enhanced-mode:") {
                cfg.enhanced_mode = strip_scalar(v);
            } else if let Some(v) = trimmed.strip_prefix("fake-ip-range:") {
                cfg.fake_ip_range = strip_scalar(v);
            } else if let Some(v) = trimmed.strip_prefix("listen:") {
                cfg.listen = strip_scalar(v);
            } else if trimmed.starts_with("default-nameserver:") {
                sub = DnsSubSection::DefaultNameserver;
            } else if trimmed.starts_with("nameserver:") {
                sub = DnsSubSection::Nameserver;
            } else if trimmed.starts_with("fallback:") {
                sub = DnsSubSection::Fallback;
                cfg.fallback_enabled = true;
            } else if trimmed.starts_with("fallback-filter:") {
                sub = DnsSubSection::FallbackFilter;
            } else if trimmed.starts_with("fake-ip-filter:") {
                sub = DnsSubSection::FakeIpFilter;
            }
            continue;
        }

        match sub {
            DnsSubSection::DefaultNameserver => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let val = strip_scalar(item);
                    if !val.is_empty() {
                        cfg.default_nameserver.push(val);
                    }
                }
            }
            DnsSubSection::Nameserver => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let val = strip_scalar(item);
                    if !val.is_empty() {
                        cfg.nameserver.push(val);
                    }
                }
            }
            DnsSubSection::Fallback => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let val = strip_scalar(item);
                    if !val.is_empty() {
                        cfg.fallback.push(val);
                    }
                }
            }
            DnsSubSection::FakeIpFilter => {
                if let Some(item) = trimmed.strip_prefix('-') {
                    let val = strip_scalar(item);
                    if !val.is_empty() {
                        cfg.fake_ip_filter.push(val);
                    }
                }
            }
            DnsSubSection::FallbackFilter | DnsSubSection::FallbackFilterIpcidr => {
                if let Some(v) = trimmed.strip_prefix("geoip:") {
                    cfg.fallback_filter_geoip = strip_scalar(v) == "true";
                } else if let Some(v) = trimmed.strip_prefix("geoip-code:") {
                    cfg.fallback_filter_geoip_code = strip_scalar(v);
                } else if trimmed.starts_with("ipcidr:") {
                    sub = DnsSubSection::FallbackFilterIpcidr;
                } else if sub == DnsSubSection::FallbackFilterIpcidr {
                    if let Some(item) = trimmed.strip_prefix('-') {
                        let val = strip_scalar(item);
                        if !val.is_empty() && !cfg.fallback_filter_ipcidr.contains(&val) {
                            cfg.fallback_filter_ipcidr.push(val);
                        }
                    }
                }
            }
            DnsSubSection::None => {}
        }
    }

    cfg.fallback_enabled = !cfg.fallback.is_empty();
    if cfg.nameserver.is_empty() {
        cfg.nameserver = default_nameservers();
    }
    if cfg.default_nameserver.is_empty() {
        cfg.default_nameserver = default_bootstrap_dns();
    }
    if cfg.fallback_filter_ipcidr.is_empty() {
        cfg.fallback_filter_ipcidr = default_ipcidr();
    }
    if cfg.fake_ip_filter.is_empty() {
        cfg.fake_ip_filter = default_wifi_safe_fake_ip_filter();
    }
    cfg
}

pub fn replace_dns_section_in_yaml(yaml_content: &str, incoming: &DnsConfig) -> String {
    let existing = parse_dns_config(yaml_content);

    let default_ns = if incoming.default_nameserver.is_empty() {
        existing.default_nameserver
    } else {
        incoming.default_nameserver.clone()
    };
    let nameservers = if incoming.nameserver.is_empty() {
        default_nameservers()
    } else {
        incoming.nameserver.clone()
    };

    // Always ensure Wi-Fi-safe fake-ip-filter entries are preserved/present
    let mut fake_filter = if incoming.fake_ip_filter.is_empty() {
        existing.fake_ip_filter
    } else {
        incoming.fake_ip_filter.clone()
    };
    for required in [
        "*.lan",
        "*.local",
        "*.keenetic.io",
        "*.keenetic.net",
        "my.keenetic.net",
        "+.msftconnecttest.com",
        "+.msftncsi.com",
        "captive.apple.com",
        "connectivitycheck.gstatic.com",
        "connectivitycheck.android.com",
    ] {
        if !fake_filter.iter().any(|x| x == required) {
            fake_filter.push(required.to_string());
        }
    }

    let mut new_dns = vec![
        "dns:".to_string(),
        format!("  enable: {}", incoming.enable),
        format!("  ipv6: {}", incoming.ipv6),
        format!("  use-hosts: {}", incoming.use_hosts),
        format!(
            "  enhanced-mode: {}",
            if incoming.enhanced_mode.trim().is_empty() {
                "redir-host"
            } else {
                incoming.enhanced_mode.trim()
            }
        ),
        format!(
            "  listen: {}",
            if incoming.listen.trim().is_empty() {
                "127.0.0.1:1053"
            } else {
                incoming.listen.trim()
            }
        ),
        "  default-nameserver:".to_string(),
    ];
    for ns in &default_ns {
        let c = ns.trim();
        if !c.is_empty() {
            new_dns.push(format!("    - {}", c));
        }
    }

    new_dns.push("  nameserver:".to_string());
    for ns in &nameservers {
        let c = ns.trim();
        if !c.is_empty() {
            new_dns.push(format!("    - {}", c));
        }
    }

    if incoming.enhanced_mode.trim() == "fake-ip" {
        let range = if incoming.fake_ip_range.trim().is_empty() {
            "198.18.0.1/16"
        } else {
            incoming.fake_ip_range.trim()
        };
        new_dns.push(format!("  fake-ip-range: {}", range));
    }

    new_dns.push("  fake-ip-filter:".to_string());
    for f in &fake_filter {
        let c = f.trim();
        if !c.is_empty() {
            new_dns.push(format!("    - '{}'", c));
        }
    }

    if incoming.fallback_enabled && !incoming.fallback.is_empty() {
        new_dns.push("  fallback:".to_string());
        for fb in &incoming.fallback {
            let c = fb.trim();
            if !c.is_empty() {
                new_dns.push(format!("    - {}", c));
            }
        }
        new_dns.push("  fallback-filter:".to_string());
        new_dns.push(format!("    geoip: {}", incoming.fallback_filter_geoip));
        new_dns.push(format!(
            "    geoip-code: {}",
            if incoming.fallback_filter_geoip_code.trim().is_empty() {
                "RU"
            } else {
                incoming.fallback_filter_geoip_code.trim()
            }
        ));
        new_dns.push("    ipcidr:".to_string());
        let cidrs = if incoming.fallback_filter_ipcidr.is_empty() {
            default_ipcidr()
        } else {
            incoming.fallback_filter_ipcidr.clone()
        };
        for cidr in &cidrs {
            let c = cidr.trim();
            if !c.is_empty() {
                new_dns.push(format!("      - {}", c));
            }
        }
    }

    let mut lines: Vec<String> = yaml_content.lines().map(|l| l.to_string()).collect();
    let mut start_idx = None;
    let mut end_idx = lines.len();

    for (i, line) in lines.iter().enumerate() {
        if line.trim() == "dns:" {
            start_idx = Some(i);
            let mut j = i + 1;
            while j < lines.len() {
                let nl = &lines[j];
                let nt = nl.trim();
                if !nl.is_empty() && !nl.starts_with(' ') && !nl.starts_with('\t') && !nt.starts_with('#') {
                    break;
                }
                j += 1;
            }
            end_idx = j;
            break;
        }
    }

    if let Some(s) = start_idx {
        lines.splice(s..end_idx, new_dns);
    } else {
        let insert_idx = lines
            .iter()
            .position(|l| l.starts_with("anchors:") || l.starts_with("proxy-providers:") || l.starts_with("proxies:"))
            .unwrap_or(lines.len());
        new_dns.push(String::new());
        lines.splice(insert_idx..insert_idx, new_dns);
    }

    lines.join("\n")
}

fn strip_scalar(raw: &str) -> String {
    raw.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_default_nameserver_and_injects_wifi_fake_ip_filter() {
        let yaml = r#"
port: 7890
dns:
  enable: true
  ipv6: false
  enhanced-mode: redir-host
  listen: 127.0.0.1:1053
  default-nameserver:
    - 94.140.14.14
  nameserver:
    - https://dns.adguard-dns.com/dns-query
proxies: []
"#;
        let updated = DnsConfig {
            enhanced_mode: "fake-ip".to_string(),
            default_nameserver: vec![],
            fake_ip_filter: vec![],
            ..Default::default()
        };
        let result = replace_dns_section_in_yaml(yaml, &updated);
        assert!(result.contains("default-nameserver:\n    - 94.140.14.14"));
        assert!(result.contains("fake-ip-range: 198.18.0.1/16"));
        assert!(result.contains("captive.apple.com"));
        assert!(result.contains("connectivitycheck.gstatic.com"));
        assert!(result.contains("+.msftconnecttest.com"));
    }
}
