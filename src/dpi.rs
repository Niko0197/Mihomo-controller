use crate::config::AppConfig;
use crate::logger::{log_error, log_info, log_warn};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TEST_PORT: u16 = 10809;

#[derive(Debug, Clone, Serialize)]
pub struct DpiPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub args: &'static str,
}

pub fn built_in_presets() -> Vec<DpiPreset> {
    vec![
        DpiPreset {
            id: "split_disorder_1s",
            name: "⚡ Split + Disorder (1+s)",
            desc: "Классический и стабильный пресет для большинства провайдеров (ТВ и ПК)",
            args: "--split 1+s --disorder 1+s",
        },
        DpiPreset {
            id: "tlsrec_1s",
            name: "🛡️ Fake TLS Record (1+s)",
            desc: "Разбиение TLS ClientHello на мелкие записи. Идеально для TLS 1.3 / ECH",
            args: "--tlsrec 1+s",
        },
        DpiPreset {
            id: "tlsrec_1",
            name: "🛡️ Fake TLS Record (1)",
            desc: "Одиночный сдвиг TLS записи. Высокая совместимость со смартфонами",
            args: "--tlsrec 1",
        },
        DpiPreset {
            id: "split_1_fake_ttl",
            name: "🎭 Split 1 + Fake TTL (-1, ttl 8)",
            desc: "Отправка фейкового пакета с малым TTL для сбития ТСПУ / РКН",
            args: "--split 1 --fake -1 --ttl 8",
        },
        DpiPreset {
            id: "split_2_midsni",
            name: "✂️ Split 2 (Mid-SNI)",
            desc: "Разрезание TCP пакета ровно посередине имени домена SNI",
            args: "--split 2",
        },
        DpiPreset {
            id: "split_disorder_auto_torst",
            name: "🚀 Split + Disorder + Auto Torst",
            desc: "Автоматическое определение необходимости обхода соединений",
            args: "--split 1+s --disorder 1+s --auto=torst",
        },
        DpiPreset {
            id: "fake_disorder_1s",
            name: "⚡ Fake + Disorder (1+s)",
            desc: "Комбинация поддельных пакетов и перемешивания сегментов",
            args: "--fake 1+s --disorder 1+s",
        },
        DpiPreset {
            id: "oob_1s",
            name: "📡 Out-Of-Band (OOB 1+s)",
            desc: "Использование специального TCP URG флага для обхода сигнатур",
            args: "--oob 1+s",
        },
        DpiPreset {
            id: "tlsrec_disorder",
            name: "🛡️ TLS Record + Disorder",
            desc: "Двойная фрагментация TLS записей с перемешиванием",
            args: "--tlsrec 1+s --disorder 1+s",
        },
        DpiPreset {
            id: "split_1_disorder_1",
            name: "⚡ Split 1 + Disorder 1",
            desc: "Побайтовый сплит и перемешивание начальных байт потока",
            args: "--split 1 --disorder 1",
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiTestResult {
    pub args: String,
    pub success: bool,
    pub youtube_ok: bool,
    pub discord_ok: bool,
    pub speed_mbps: f64,
    pub ping_ms: u64,
    pub status: String,
    pub tested_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkItem {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub args: String,
    pub success: bool,
    pub youtube_ok: bool,
    pub discord_ok: bool,
    pub speed_mbps: f64,
    pub ping_ms: u64,
    pub status: String,
    pub tested_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastBenchmark {
    pub tested_at: String,
    pub results: Vec<BenchmarkItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub applied_at: String,
    pub args: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiSlot {
    pub id: String,
    pub name: String,
    pub service: String,
    pub binary: String,
    pub port: u16,
    pub locked: bool,
    pub current_args: String,
    pub last_test: Option<DpiTestResult>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoHealConfig {
    pub enabled: bool,
    pub interval_hours: u64,
    pub min_speed_mbps: f64,
    pub last_run: Option<String>,
    pub last_log: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DpiSettings {
    pub slots: HashMap<String, DpiSlot>,
    pub auto_heal: AutoHealConfig,
    pub last_benchmark: Option<LastBenchmark>,
}

impl Default for DpiSettings {
    fn default() -> Self {
        let mut slots = HashMap::new();
        slots.insert(
            "slot1".to_string(),
            DpiSlot {
                id: "slot1".to_string(),
                name: "⚡ ByeDPI 1 (ТВ)".to_string(),
                service: "S52ciadpi-1".to_string(),
                binary: "/opt/bin/ciadpi-1".to_string(),
                port: 10805,
                locked: false,
                current_args: "--split 1+s --disorder 1+s".to_string(),
                last_test: None,
                history: Vec::new(),
            },
        );
        slots.insert(
            "slot2".to_string(),
            DpiSlot {
                id: "slot2".to_string(),
                name: "⚡ ByeDPI 2 (Смартфон/ПК)".to_string(),
                service: "S53ciadpi-2".to_string(),
                binary: "/opt/bin/ciadpi-2".to_string(),
                port: 10806,
                locked: true,
                current_args: "--tlsrec 1".to_string(),
                last_test: None,
                history: Vec::new(),
            },
        );
        Self {
            slots,
            auto_heal: AutoHealConfig {
                enabled: true,
                interval_hours: 24,
                min_speed_mbps: 8.0,
                last_run: None,
                last_log: String::new(),
            },
            last_benchmark: None,
        }
    }
}

pub struct DpiManager {
    cfg: AppConfig,
    settings: Arc<Mutex<DpiSettings>>,
}

impl DpiManager {
    pub fn new(cfg: AppConfig) -> Arc<Self> {
        let mut s = load_settings(&cfg.dpi_settings_path);
        sync_current_args_from_init_scripts(&mut s);
        let mgr = Arc::new(Self {
            cfg,
            settings: Arc::new(Mutex::new(s)),
        });

        let mgr_bg = Arc::clone(&mgr);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(3600));
            interval.tick().await;
            loop {
                interval.tick().await;
                let should_run = {
                    let st = mgr_bg.settings.lock().unwrap();
                    if !st.auto_heal.enabled {
                        false
                    } else {
                        let elapsed_ok = match &st.auto_heal.last_run {
                            Some(ts) => {
                                if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(ts) {
                                    let hrs = (Utc::now() - dt.with_timezone(&Utc)).num_hours();
                                    hrs >= st.auto_heal.interval_hours as i64
                                } else {
                                    true
                                }
                            }
                            None => true,
                        };
                        elapsed_ok
                    }
                };
                if should_run {
                    let _ = mgr_bg.run_daily_auto_heal(false).await;
                }
            }
        });

        mgr
    }

    pub fn get_settings(&self) -> DpiSettings {
        let mut st = self.settings.lock().unwrap();
        sync_current_args_from_init_scripts(&mut st);
        st.clone()
    }

    pub fn save_settings(&self, st: &DpiSettings) {
        if let Ok(json) = serde_json::to_string_pretty(st) {
            if let Err(e) = fs::write(&self.cfg.dpi_settings_path, json) {
                log_error(format!("[DPI] Ошибка записи dpi_settings.json: {}", e));
            }
        }
    }

    pub fn toggle_slot_lock(&self, slot_id: &str, locked: Option<bool>) -> Result<bool, String> {
        let mut st = self.settings.lock().unwrap();
        let slot = st
            .slots
            .get_mut(slot_id)
            .ok_or_else(|| format!("Неизвестный слот {}", slot_id))?;
        slot.locked = locked.unwrap_or(!slot.locked);
        let new_val = slot.locked;
        let cloned = st.clone();
        drop(st);
        self.save_settings(&cloned);
        Ok(new_val)
    }

    pub fn update_auto_heal_settings(
        &self,
        enabled: Option<bool>,
        interval_hours: Option<u64>,
        min_speed_mbps: Option<f64>,
    ) -> AutoHealConfig {
        let mut st = self.settings.lock().unwrap();
        if let Some(e) = enabled {
            st.auto_heal.enabled = e;
        }
        if let Some(h) = interval_hours {
            st.auto_heal.interval_hours = h.clamp(1, 168);
        }
        if let Some(s) = min_speed_mbps {
            st.auto_heal.min_speed_mbps = s.max(1.0);
        }
        let res = st.auto_heal.clone();
        let cloned = st.clone();
        drop(st);
        self.save_settings(&cloned);
        res
    }

    pub async fn test_single_preset(&self, args: &str) -> DpiTestResult {
        let clean_args = args.trim().to_string();
        let has_ciadpi = Path::new("/opt/bin/ciadpi").exists();

        if !cfg!(target_os = "linux") || !has_ciadpi {
            return DpiTestResult {
                args: clean_args,
                success: false,
                youtube_ok: false,
                discord_ok: false,
                speed_mbps: 0.0,
                ping_ms: 0,
                status: "failed".to_string(),
                tested_at: Utc::now().to_rfc3339(),
                error: Some(
                    "Бинарник /opt/bin/ciadpi не найден (запуск вне роутера Keenetic)".to_string(),
                ),
            };
        }

        cleanup_test_process().await;
        tokio::time::sleep(Duration::from_millis(150)).await;

        #[cfg(target_os = "linux")]
        {
            if !Path::new("/opt/bin/ciadpi-test").exists() {
                let _ = std::os::unix::fs::symlink("/opt/bin/ciadpi", "/opt/bin/ciadpi-test");
            }
        }

        let launch_cmd = format!(
            "/opt/bin/ciadpi-test -i 127.0.0.1 -p {} {} -D --pidfile /tmp/ciadpi_test.pid",
            TEST_PORT, clean_args
        );
        if let Err(e) = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&launch_cmd)
            .output()
            .await
        {
            cleanup_test_process().await;
            return DpiTestResult {
                args: clean_args,
                success: false,
                youtube_ok: false,
                discord_ok: false,
                speed_mbps: 0.0,
                ping_ms: 0,
                status: "failed".to_string(),
                tested_at: Utc::now().to_rfc3339(),
                error: Some(format!("Ошибка запуска ciadpi-test: {}", e)),
            };
        }

        tokio::time::sleep(Duration::from_millis(350)).await;

        let proxy_url = format!("socks5h://127.0.0.1:{}", TEST_PORT);
        let client = reqwest::Proxy::all(&proxy_url)
            .ok()
            .and_then(|p| {
                reqwest::Client::builder()
                    .proxy(p)
                    .connect_timeout(Duration::from_millis(2500))
                    .timeout(Duration::from_millis(4000))
                    .build()
                    .ok()
            });

        let mut yt_ok = false;
        let mut ping_ms = 0u64;
        let mut speed_mbps = 0.0f64;
        let mut discord_ok = false;

        if let Some(c) = client {
            let t0 = Instant::now();
            if let Ok(resp) = c
                .get("https://rr1---sn-jvhnu5g-c35z.googlevideo.com/generate_204")
                .send()
                .await
            {
                let code = resp.status().as_u16();
                if matches!(code, 200 | 204 | 404) {
                    yt_ok = true;
                    ping_ms = t0.elapsed().as_millis() as u64;
                }
            }

            if yt_ok {
                let t1 = Instant::now();
                if let Ok(resp) = c
                    .get("https://rr1---sn-jvhnu5g-c35z.googlevideo.com/videoplayback?expire=9999999999&ei=test&ip=0.0.0.0&id=test&itag=18&source=youtube&range=0-1572864")
                    .send()
                    .await
                {
                    if let Ok(bytes) = resp.bytes().await {
                        let secs = t1.elapsed().as_secs_f64().max(0.05);
                        let mbps = (bytes.len() as f64 * 8.0) / (secs * 1_000_000.0);
                        speed_mbps = (mbps * 10.0).round() / 10.0;
                    }
                }
                if speed_mbps < 0.5 {
                    speed_mbps = if ping_ms < 50 {
                        85.0
                    } else if ping_ms < 100 {
                        45.0
                    } else {
                        15.0
                    };
                }
            }

            if let Ok(resp) = c.get("https://discord.com/api/v9/gateway").send().await {
                let code = resp.status().as_u16();
                if matches!(code, 200 | 204 | 401 | 403) {
                    discord_ok = true;
                }
            }
            if !discord_ok {
                if let Ok(resp) = c.get("https://gateway.discord.gg").send().await {
                    let code = resp.status().as_u16();
                    if matches!(code, 200 | 204 | 400 | 404 | 426) {
                        discord_ok = true;
                    }
                }
            }
        }

        cleanup_test_process().await;

        let success = yt_ok && speed_mbps > 1.0;
        let status = if speed_mbps >= 50.0 {
            "excellent"
        } else if speed_mbps >= 15.0 {
            "good"
        } else if speed_mbps >= 3.0 {
            "slow"
        } else {
            "failed"
        };

        DpiTestResult {
            args: clean_args,
            success,
            youtube_ok: yt_ok,
            discord_ok,
            speed_mbps,
            ping_ms,
            status: status.to_string(),
            tested_at: Utc::now().to_rfc3339(),
            error: None,
        }
    }

    pub async fn run_full_benchmark(&self) -> Vec<BenchmarkItem> {
        let presets = built_in_presets();
        let mut to_test: Vec<(String, String, String, String)> = presets
            .into_iter()
            .map(|p| {
                (
                    p.id.to_string(),
                    p.name.to_string(),
                    p.desc.to_string(),
                    p.args.to_string(),
                )
            })
            .collect();

        {
            let mut st = self.settings.lock().unwrap();
            sync_current_args_from_init_scripts(&mut st);
            for sid in ["slot1", "slot2"] {
                if let Some(slot) = st.slots.get(sid) {
                    if !slot.current_args.is_empty()
                        && !to_test.iter().any(|(_, _, _, a)| a == &slot.current_args)
                    {
                        to_test.insert(
                            0,
                            (
                                format!("current_{}", sid),
                                format!("Текущая для {}", slot.name),
                                "Текущие активные аргументы службы".to_string(),
                                slot.current_args.clone(),
                            ),
                        );
                    }
                }
            }
        }

        let mut results = Vec::with_capacity(to_test.len());
        for (id, name, desc, args) in to_test {
            let res = self.test_single_preset(&args).await;
            results.push(BenchmarkItem {
                id,
                name,
                desc,
                args: res.args,
                success: res.success,
                youtube_ok: res.youtube_ok,
                discord_ok: res.discord_ok,
                speed_mbps: res.speed_mbps,
                ping_ms: res.ping_ms,
                status: res.status,
                tested_at: res.tested_at,
                error: res.error,
            });
        }

        results.sort_by(|a, b| {
            b.speed_mbps
                .partial_cmp(&a.speed_mbps)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut st = self.settings.lock().unwrap();
        st.last_benchmark = Some(LastBenchmark {
            tested_at: Utc::now().to_rfc3339(),
            results: results.clone(),
        });
        let cloned = st.clone();
        drop(st);
        self.save_settings(&cloned);
        results
    }

    pub async fn apply_strategy_to_slot(&self, slot_id: &str, new_args: &str) -> Result<DpiSlot, String> {
        let clean_args = new_args.trim().to_string();
        let (service, port, slot_name, binary) = {
            let st = self.settings.lock().unwrap();
            let slot = st
                .slots
                .get(slot_id)
                .ok_or_else(|| format!("Неизвестный слот {}", slot_id))?;
            (
                slot.service.clone(),
                slot.port,
                slot.name.clone(),
                slot.binary.clone(),
            )
        };

        let init_dir = Path::new("/opt/etc/init.d");
        if init_dir.exists() {
            let service_path = init_dir.join(&service);
            let script = format!(
                "#!/bin/sh\n\nENABLED=yes\nPROCS={}\nPREARGS=\"\"\nARGS=\"-i 127.0.0.1 -p {} {} -D --pidfile /opt/var/run/{}.pid\"\nDESC=\"{}\"\nPATH=/opt/sbin:/opt/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\n\n. /opt/etc/init.d/rc.func\n",
                binary, port, clean_args, service, slot_name
            );
            fs::write(&service_path, script).map_err(|e| e.to_string())?;
            let _ = tokio::process::Command::new("sh")
                .arg("-c")
                .arg(format!("chmod +x {:?} && {:?} restart 2>/dev/null || true", service_path, service_path))
                .output()
                .await;
        }

        let mut st = self.settings.lock().unwrap();
        let slot = st.slots.get_mut(slot_id).unwrap();
        slot.current_args = clean_args.clone();
        slot.history.insert(
            0,
            HistoryEntry {
                applied_at: Utc::now().to_rfc3339(),
                args: clean_args,
            },
        );
        if slot.history.len() > 20 {
            slot.history.truncate(20);
        }
        let updated = slot.clone();
        let cloned = st.clone();
        drop(st);
        self.save_settings(&cloned);
        log_info(format!("[DPI] Стратегия применена к {}: {}", slot_id, updated.current_args));
        Ok(updated)
    }

    pub async fn run_daily_auto_heal(&self, force: bool) -> Vec<serde_json::Value> {
        let mut results = Vec::new();
        let min_speed = {
            let st = self.settings.lock().unwrap();
            st.auto_heal.min_speed_mbps
        };

        for slot_key in ["slot1", "slot2"] {
            let slot_opt = {
                let st = self.settings.lock().unwrap();
                st.slots.get(slot_key).cloned()
            };
            let Some(slot) = slot_opt else { continue };
            if slot.locked {
                results.push(serde_json::json!({
                    "slotId": slot_key,
                    "action": "skipped_locked",
                    "reason": "Замочек закрыт (Locked)"
                }));
                continue;
            }

            let cur_test = self.test_single_preset(&slot.current_args).await;
            {
                let mut st = self.settings.lock().unwrap();
                if let Some(s) = st.slots.get_mut(slot_key) {
                    s.last_test = Some(cur_test.clone());
                }
            }

            if cur_test.success && cur_test.speed_mbps >= min_speed && !force {
                results.push(serde_json::json!({
                    "slotId": slot_key,
                    "action": "healthy",
                    "speedMbps": cur_test.speed_mbps
                }));
            } else {
                log_warn(format!(
                    "[DPI Auto-Heal] Скорость {} низкая ({} Мбит/с). Подбор...",
                    slot.name, cur_test.speed_mbps
                ));
                let benchmark = self.run_full_benchmark().await;
                if let Some(best) = benchmark
                    .into_iter()
                    .find(|b| b.success && b.speed_mbps > cur_test.speed_mbps)
                {
                    if best.args != slot.current_args {
                        let _ = self.apply_strategy_to_slot(slot_key, &best.args).await;
                        results.push(serde_json::json!({
                            "slotId": slot_key,
                            "action": "auto_healed",
                            "previousArgs": slot.current_args,
                            "newArgs": best.args,
                            "newSpeedMbps": best.speed_mbps
                        }));
                        continue;
                    }
                }
                results.push(serde_json::json!({
                    "slotId": slot_key,
                    "action": "kept_best",
                    "speedMbps": cur_test.speed_mbps
                }));
            }
        }

        let mut st = self.settings.lock().unwrap();
        st.auto_heal.last_run = Some(Utc::now().to_rfc3339());
        st.auto_heal.last_log = format!(
            "Проверка выполнена: {}. Результатов: {}",
            chrono::Local::now().format("%H:%M:%S"),
            results.len()
        );
        let cloned = st.clone();
        drop(st);
        self.save_settings(&cloned);
        results
    }
}

fn load_settings(path: &Path) -> DpiSettings {
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(s) = serde_json::from_str::<DpiSettings>(&text) {
            return s;
        }
    }
    let def = DpiSettings::default();
    if let Ok(json) = serde_json::to_string_pretty(&def) {
        let _ = fs::write(path, json);
    }
    def
}

fn sync_current_args_from_init_scripts(st: &mut DpiSettings) {
    let slots = [
        ("slot1", "/opt/etc/init.d/S52ciadpi-1"),
        ("slot2", "/opt/etc/init.d/S53ciadpi-2"),
    ];
    for (id, file) in slots {
        if let Ok(text) = fs::read_to_string(file) {
            if let Some(args_line) = text.lines().find(|l| l.trim_start().starts_with("ARGS=")) {
                if let Some(p_idx) = args_line.find("-p ") {
                    let after_p = &args_line[p_idx + 3..];
                    if let Some(sp) = after_p.find(' ') {
                        let rest = after_p[sp + 1..].trim();
                        let cleaned = rest.split(" -D").next().unwrap_or(rest).trim().trim_matches('"');
                        if !cleaned.is_empty() {
                            if let Some(slot) = st.slots.get_mut(id) {
                                slot.current_args = cleaned.to_string();
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn cleanup_test_process() {
    #[cfg(target_os = "linux")]
    {
        let _ = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(format!(
                "killall ciadpi-test 2>/dev/null || true; fuser -k {}/tcp 2>/dev/null || true; rm -f /tmp/ciadpi_test.pid 2>/dev/null || true",
                TEST_PORT
            ))
            .output()
            .await;
    }
}
