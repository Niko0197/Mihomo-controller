use crate::config::{find_mihomo_binary, find_xkeen_init_script, AppConfig};
use crate::logger::{log_error, log_info};
use crate::mihomo::MihomoClient;
use chrono::{Local, Utc};
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MihomoReleaseInfo {
    pub tag_name: String,
    pub name: String,
    pub prerelease: bool,
    pub published_at: String,
    pub body: String,
    pub changes: Vec<String>,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
}

#[derive(Deserialize)]
struct LeakConnSnapshot<'a> {
    #[serde(borrow, default)]
    connections: Vec<LeakConnLite<'a>>,
}

#[derive(Deserialize)]
struct LeakConnLite<'a> {
    #[serde(borrow, default)]
    chains: Vec<Cow<'a, str>>,
    #[serde(borrow, default)]
    rule: Cow<'a, str>,
    #[serde(borrow, default)]
    metadata: LeakMetaLite<'a>,
}

#[derive(Deserialize, Default)]
struct LeakMetaLite<'a> {
    #[serde(borrow, default)]
    host: Cow<'a, str>,
}

pub struct BackgroundUpdater {
    cfg: AppConfig,
    mihomo: MihomoClient,
    releases_cache: Arc<Mutex<Option<(Instant, Vec<MihomoReleaseInfo>)>>>,
}

impl BackgroundUpdater {
    pub fn new(cfg: AppConfig, mihomo: MihomoClient) -> Arc<Self> {
        let up = Arc::new(Self {
            cfg,
            mihomo,
            releases_cache: Arc::new(Mutex::new(None)),
        });

        let up_leak = Arc::clone(&up);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(180));
            interval.tick().await;
            loop {
                interval.tick().await;
                up_leak.scan_ru_leaks().await;
            }
        });

        up
    }

    async fn scan_ru_leaks(&self) {
        let Ok(resp) = self.mihomo.get_connections().await else {
            return;
        };
        if resp.status != 200 {
            return;
        }
        let candidates: Vec<(String, String, String)> = {
            let Ok(snapshot) = serde_json::from_str::<LeakConnSnapshot>(&resp.body) else {
                return;
            };
            let mut out = Vec::new();
            for conn in &snapshot.connections {
                let host = conn.metadata.host.as_ref();
                if host.is_empty() || conn.chains.is_empty() {
                    continue;
                }
                let main_chain = conn.chains[0].as_ref();
                let is_vpn = main_chain != "DIRECT"
                    && main_chain != "REJECT"
                    && !main_chain.starts_with("⚡ ByeDPI")
                    && !main_chain.starts_with("⚡ NFQWS");
                if is_vpn && is_russian_domain(host) {
                    let chain_joined = conn
                        .chains
                        .iter()
                        .map(|s| s.as_ref())
                        .collect::<Vec<&str>>()
                        .join(" -> ");
                    out.push((
                        host.to_string(),
                        chain_joined,
                        conn.rule.as_ref().to_string(),
                    ));
                }
            }
            out
        };
        drop(resp);

        if candidates.is_empty() {
            return;
        }

        let mut existing = fs::read_to_string(&self.cfg.log_ru_path).unwrap_or_default();
        if existing.len() > 500 * 1024 {
            let tail: String = existing
                .lines()
                .rev()
                .take(200)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            let _ = fs::write(&self.cfg.log_ru_path, format!("{}\n", tail));
            existing = tail;
        }

        let mut new_lines = String::new();
        for (host, chain_str, rule) in candidates {
            if !existing.contains(&host) {
                let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
                let line = format!(
                    "[{}] ВНИМАНИЕ: Домен {} пошел через VPN! Цепочка: {} | Правило: {}\n",
                    ts, host, chain_str, rule
                );
                new_lines.push_str(&line);
                existing.push_str(&host);
                existing.push('\n');
            }
        }

        if !new_lines.is_empty() {
            if let Ok(mut f) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.cfg.log_ru_path)
            {
                let _ = f.write_all(new_lines.as_bytes());
            }
        }
    }

    pub async fn update_tor_bridges(&self) -> Result<Value, String> {
        let sources = [
            ("obfs4", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/obfs4.txt"),
            ("obfs4_tested", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/obfs4_tested.txt"),
            ("webtunnel", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/webtunnel.txt"),
            ("webtunnel_tested", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/webtunnel_tested.txt"),
            ("vanilla", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/vanilla.txt"),
            ("vanilla_tested", "https://raw.githubusercontent.com/Delta-Kronecker/Tor-Bridges-Collector/main/bridge/vanilla_tested.txt"),
        ];

        let mut bridges: HashMap<String, String> = HashMap::new();
        for (key, url) in sources {
            let txt = self
                .mihomo
                .shared_http()
                .get(url)
                .timeout(Duration::from_secs(6))
                .send()
                .await
                .map_err(|e| e.to_string())?
                .text()
                .await
                .unwrap_or_default();
            bridges.insert(key.to_string(), txt);
        }

        let payload = serde_json::json!({
            "lastUpdated": Utc::now().to_rfc3339(),
            "bridges": bridges
        });
        let _ = fs::write(
            &self.cfg.tor_bridges_path,
            serde_json::to_string_pretty(&payload).unwrap_or_default(),
        );
        Ok(payload)
    }

    pub fn get_cpu_architecture(&self) -> String {
        #[cfg(target_arch = "aarch64")]
        let compiled_arch = "arm64";
        #[cfg(target_arch = "arm")]
        let compiled_arch = "arm32v7";
        #[cfg(target_arch = "x86_64")]
        let compiled_arch = "amd64";
        #[cfg(not(any(target_arch = "aarch64", target_arch = "arm", target_arch = "x86_64")))]
        let compiled_arch = "arm64";

        #[cfg(target_os = "linux")]
        {
            if let Ok(out) = std::process::Command::new("uname").arg("-m").output() {
                let u = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
                if u.contains("aarch64") || u.contains("arm64") {
                    return "arm64".to_string();
                }
                if u.contains("armv7") || u.contains("arm") {
                    return "arm32v7".to_string();
                }
                if u.contains("mipsel") || u.contains("mipsle") {
                    return "mipsle".to_string();
                }
                if u.contains("mips") {
                    return "mips".to_string();
                }
                if u.contains("x86_64") || u.contains("amd64") {
                    return "amd64".to_string();
                }
            }
        }
        compiled_arch.to_string()
    }

    pub async fn get_mihomo_version(&self) -> String {
        if let Some(bin) = find_mihomo_binary() {
            if let Ok(out) = tokio::process::Command::new(&bin).arg("-v").output().await {
                let text = format!(
                    "{} {}",
                    String::from_utf8_lossy(&out.stdout),
                    String::from_utf8_lossy(&out.stderr)
                );
                for tok in text.split_whitespace() {
                    if tok.starts_with('v') && tok.contains('.') {
                        return tok.to_string();
                    }
                }
                if !text.trim().is_empty() {
                    return text.trim().to_string();
                }
            }
        }
        if let Ok(resp) = self
            .mihomo
            .request(reqwest::Method::GET, "/version", None, 2000)
            .await
        {
            if resp.status == 200 {
                if let Ok(v) = serde_json::from_str::<Value>(&resp.body) {
                    if let Some(ver) = v.get("version").and_then(|x| x.as_str()) {
                        return ver.to_string();
                    }
                }
            }
        }
        "Не установлено".to_string()
    }

    pub async fn get_mihomo_releases(&self) -> Result<Vec<MihomoReleaseInfo>, String> {
        {
            let cache = self.releases_cache.lock().unwrap();
            if let Some((ts, ref list)) = *cache {
                if ts.elapsed() < Duration::from_secs(900) {
                    return Ok(list.clone());
                }
            }
        }

        let resp = self
            .mihomo
            .shared_http()
            .get("https://api.github.com/repos/MetaCubeX/mihomo/releases?per_page=30")
            .header("User-Agent", "Mihomo-Controller-Rust/2.0")
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| format!("GitHub API error: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("GitHub API status {}", resp.status()));
        }

        let raw_list: Vec<Value> = resp.json().await.map_err(|e| e.to_string())?;
        let arch = self.get_cpu_architecture();
        let mut parsed = Vec::with_capacity(raw_list.len());

        for rel in raw_list {
            let tag = rel
                .get("tag_name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let name = rel
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&tag)
                .to_string();
            let prerelease = rel
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || tag.to_lowercase().contains("alpha")
                || tag.to_lowercase().contains("beta")
                || tag.to_lowercase().contains("rc");
            let published_at = rel
                .get("published_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let body = rel
                .get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();

            let (download_url, asset_name) = find_best_asset(&rel, &arch);
            let changes = parse_release_body(&body);
            parsed.push(MihomoReleaseInfo {
                tag_name: tag,
                name,
                prerelease,
                published_at,
                body,
                changes,
                download_url,
                asset_name,
            });
        }

        let mut cache = self.releases_cache.lock().unwrap();
        *cache = Some((Instant::now(), parsed.clone()));
        Ok(parsed)
    }

    pub async fn update_mihomo_core(&self, tag: &str, download_url: &str) -> Result<String, String> {
        log_info(format!("[Mihomo Updater] Загрузка {} из {}", tag, download_url));
        let resp = self
            .mihomo
            .shared_http()
            .get(download_url)
            .header("User-Agent", "Mihomo-Controller-Rust/2.0")
            .timeout(Duration::from_secs(120))
            .send()
            .await
            .map_err(|e| format!("Ошибка загрузки релиза: {}", e))?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {} при скачивании Mihomo", resp.status()));
        }

        let gz_bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        let mut decoder = GzDecoder::new(gz_bytes.as_ref());
        let mut decompressed = Vec::new();
        decoder
            .read_to_end(&mut decompressed)
            .map_err(|e| format!("Ошибка распаковки gzip: {}", e))?;

        if decompressed.len() < 1_000_000 {
            return Err("Скачанный бинарник Mihomo подозрительно мал".to_string());
        }

        let target_bin = find_mihomo_binary().unwrap_or_else(|| PathBuf::from("/opt/sbin/mihomo"));
        let temp_bin = PathBuf::from("/tmp/mihomo_new");
        let backup_bin = target_bin.with_extension("bak");

        fs::write(&temp_bin, &decompressed).map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&temp_bin, fs::Permissions::from_mode(0o755));
        }

        let mut backup_created = false;
        if target_bin.exists() {
            let _ = fs::remove_file(&backup_bin);
            fs::rename(&target_bin, &backup_bin).map_err(|e| e.to_string())?;
            backup_created = true;
        }

        if let Err(e) = fs::copy(&temp_bin, &target_bin) {
            if backup_created {
                let _ = fs::rename(&backup_bin, &target_bin);
            }
            return Err(format!("Ошибка замены бинарника: {}", e));
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&target_bin, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_file(&temp_bin);

        let init_script = find_xkeen_init_script()
            .unwrap_or_else(|| PathBuf::from("/opt/etc/init.d/S05xkeen"));
        let _ = tokio::process::Command::new(&init_script)
            .arg("restart")
            .output()
            .await;

        tokio::time::sleep(Duration::from_secs(3)).await;

        let alive = tokio::process::Command::new("pidof")
            .arg("mihomo")
            .output()
            .await
            .map(|o| o.status.success())
            .unwrap_or(false);

        if !alive {
            log_error("[Mihomo Updater] Новое ядро не запустилось, выполняем откат!");
            if backup_created {
                let _ = fs::remove_file(&target_bin);
                let _ = fs::rename(&backup_bin, &target_bin);
                let _ = tokio::process::Command::new(&init_script)
                    .arg("restart")
                    .output()
                    .await;
            }
            return Err("Ядро не запустилось после обновления. Выполнен откат.".to_string());
        }

        Ok(format!("Ядро Mihomo успешно обновлено до {}", tag))
    }
}

fn find_best_asset(rel: &Value, sys_arch: &str) -> (Option<String>, Option<String>) {
    let Some(assets) = rel.get("assets").and_then(|a| a.as_array()) else {
        return (None, None);
    };
    let linux_gz: Vec<&Value> = assets
        .iter()
        .filter(|a| {
            let n = a
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_lowercase();
            n.contains("linux") && n.ends_with(".gz")
        })
        .collect();

    let pick = |needle: &str| -> Option<&Value> {
        linux_gz.iter().copied().find(|a| {
            a.get("name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_lowercase()
                .contains(needle)
        })
    };

    let chosen = match sys_arch {
        "arm64" => pick("arm64-compatible")
            .or_else(|| pick("linux-arm64"))
            .or_else(|| pick("arm64")),
        "mipsle" => pick("mipsle-softfloat").or_else(|| pick("mipsle")),
        "mips" => pick("mips-softfloat").or_else(|| pick("mips")),
        "arm32v7" => pick("arm32v7").or_else(|| pick("armv7")),
        "amd64" => pick("amd64").or_else(|| pick("x86_64")),
        other => pick(other),
    };

    if let Some(a) = chosen {
        let url = a
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let name = a
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        return (url, name);
    }
    (None, None)
}

fn parse_release_body(body: &str) -> Vec<String> {
    body.lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with('*') || l.starts_with('-'))
        .map(|l| l.trim_start_matches(['*', '-', ' ']).trim().to_string())
        .filter(|l| !l.is_empty())
        .take(15)
        .collect()
}

pub fn is_russian_domain(host: &str) -> bool {
    let h = host.to_lowercase();
    if h.ends_with(".ru")
        || h.contains(".ru.")
        || h.ends_with(".su")
        || h.ends_with(".xn--p1ai")
        || h.ends_with(".xn--p1acf")
        || h.ends_with(".xn--80asehdb")
        || h.ends_with(".xn--c1avg")
        || h.ends_with(".xn--80aswg")
        || h.ends_with(".xn--80adxhks")
        || h.ends_with(".moscow")
    {
        return true;
    }

    let keywords = [
        "vk.com",
        "vk.me",
        "vk-portal",
        "vkuserlogic",
        "vk-cdn",
        "vkontakte",
        "yandex",
        "yadns",
        "yastatic",
        "yamoney",
        "kinopoisk",
        "mail.ru",
        "rambler",
        "gosuslugi",
        "sberbank",
        "sber",
        "tinkoff",
        "tbank",
        "avito",
        "wildberries",
        "ozon",
        "dzen",
        "rutube",
        "odnoklassniki",
        "ok.ru",
        "nalog",
        "ya.ru",
        "yadi.sk",
        "alfabank",
        "vtb",
        "gazprombank",
        "rostelecom",
        "rt.ru",
        "habr",
        "smotrim",
        "kinopoisk",
        "nspk",
        "mirpay",
    ];
    keywords.iter().any(|k| h.contains(k))
}

pub fn compare_semver(a: &str, b: &str) -> i32 {
    let parse = |s: &str| -> (u32, u32, u32) {
        let clean = s.trim_start_matches('v').split('-').next().unwrap_or("");
        let mut parts = clean.split('.').filter_map(|p| p.parse::<u32>().ok());
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    let pa = parse(a);
    let pb = parse(b);
    if pa > pb {
        1
    } else if pa < pb {
        -1
    } else {
        0
    }
}
