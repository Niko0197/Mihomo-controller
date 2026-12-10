use crate::mihomo::MihomoClient;
use chrono::{Local, Utc};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

const LOG_RETENTION: Duration = Duration::from_secs(180);
const LOG_MAX_ENTRIES: usize = 600;
const LOG_PAYLOAD_MAX_BYTES: usize = 512;
const TRAFFIC_MAX_POINTS: usize = 180;

#[derive(Debug, Clone)]
struct CoreLogEntry {
    ts_instant: Instant,
    time: String,
    level: String,
    payload: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CoreLogWire {
    pub time: String,
    #[serde(rename = "type")]
    pub log_type: String,
    pub payload: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TrafficPoint {
    pub ts: i64,
    pub down: u64,
    pub up: u64,
}

#[derive(Deserialize)]
struct RawCoreLog<'a> {
    #[serde(borrow, rename = "type", default)]
    log_type: Cow<'a, str>,
    #[serde(borrow, default)]
    payload: Cow<'a, str>,
}

#[derive(Deserialize)]
struct RawTrafficTick {
    #[serde(default)]
    up: u64,
    #[serde(default)]
    down: u64,
}

pub struct TelemetryHub {
    logs: Arc<Mutex<VecDeque<CoreLogEntry>>>,
    log_tx: broadcast::Sender<CoreLogWire>,
    traffic: Arc<Mutex<VecDeque<TrafficPoint>>>,
    traffic_tx: broadcast::Sender<TrafficPoint>,
}

pub fn level_rank(level: &str) -> u8 {
    let l = level.trim().to_ascii_lowercase();
    if l == "debug" {
        0
    } else if l == "warn" || l == "warning" {
        2
    } else if l == "err" || l == "error" {
        3
    } else {
        1
    }
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + 3);
    out.push_str(&s[..end]);
    out.push_str("...");
    out
}

impl TelemetryHub {
    pub fn new(mihomo: MihomoClient) -> Arc<Self> {
        let (log_tx, _) = broadcast::channel(64);
        let (traffic_tx, _) = broadcast::channel(32);

        let hub = Arc::new(Self {
            logs: Arc::new(Mutex::new(VecDeque::with_capacity(128))),
            log_tx,
            traffic: Arc::new(Mutex::new(VecDeque::with_capacity(TRAFFIC_MAX_POINTS))),
            traffic_tx,
        });

        let log_hub = Arc::clone(&hub);
        let log_client = mihomo.clone();
        tokio::spawn(async move {
            log_hub.run_log_collector(log_client).await;
        });

        let traffic_hub = Arc::clone(&hub);
        tokio::spawn(async move {
            traffic_hub.run_traffic_collector(mihomo).await;
        });

        hub
    }

    pub fn push_log_entry(&self, level: &str, payload: &str, now_instant: Instant, time_str: String) {
        let lvl = if level.trim().is_empty() {
            "info".to_string()
        } else {
            level.trim().to_ascii_lowercase()
        };
        let clean_payload = truncate_utf8(payload.trim(), LOG_PAYLOAD_MAX_BYTES);
        if clean_payload.is_empty() {
            return;
        }

        let wire = CoreLogWire {
            time: time_str.clone(),
            log_type: lvl.clone(),
            payload: clean_payload.clone(),
        };

        {
            let mut logs = self.logs.lock().unwrap();
            Self::evict_expired(&mut logs, now_instant);
            while logs.len() >= LOG_MAX_ENTRIES {
                logs.pop_front();
            }
            logs.push_back(CoreLogEntry {
                ts_instant: now_instant,
                time: time_str,
                level: lvl,
                payload: clean_payload,
            });
        }

        let _ = self.log_tx.send(wire);
    }

    fn evict_expired(logs: &mut VecDeque<CoreLogEntry>, now: Instant) {
        while let Some(front) = logs.front() {
            if now.saturating_duration_since(front.ts_instant) > LOG_RETENTION {
                logs.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn push_traffic_point(&self, pt: TrafficPoint) {
        {
            let mut tr = self.traffic.lock().unwrap();
            while tr.len() >= TRAFFIC_MAX_POINTS {
                tr.pop_front();
            }
            tr.push_back(pt);
        }
        let _ = self.traffic_tx.send(pt);
    }

    pub fn logs_history(&self, min_level: &str) -> Vec<CoreLogWire> {
        let min_r = level_rank(min_level);
        let now = Instant::now();
        let mut logs = self.logs.lock().unwrap();
        Self::evict_expired(&mut logs, now);
        logs.iter()
            .filter(|e| level_rank(&e.level) >= min_r)
            .map(|e| CoreLogWire {
                time: e.time.clone(),
                log_type: e.level.clone(),
                payload: e.payload.clone(),
            })
            .collect()
    }

    pub fn logs_download_text(&self, min_level: &str) -> String {
        let items = self.logs_history(min_level);
        let mut out = String::with_capacity(items.len() * 80);
        for item in items {
            out.push('[');
            out.push_str(&item.time);
            out.push_str("] [");
            out.push_str(&item.log_type.to_ascii_uppercase());
            out.push_str("] ");
            out.push_str(&item.payload);
            out.push('\n');
        }
        out
    }

    pub fn clear_logs(&self) {
        let mut logs = self.logs.lock().unwrap();
        logs.clear();
    }

    pub fn subscribe_logs(&self) -> broadcast::Receiver<CoreLogWire> {
        self.log_tx.subscribe()
    }

    pub fn traffic_history(&self) -> Vec<TrafficPoint> {
        let tr = self.traffic.lock().unwrap();
        tr.iter().copied().collect()
    }

    pub fn subscribe_traffic(&self) -> broadcast::Receiver<TrafficPoint> {
        self.traffic_tx.subscribe()
    }

    async fn run_log_collector(&self, mihomo: MihomoClient) {
        let mut buf: Vec<u8> = Vec::with_capacity(2048);
        loop {
            buf.clear();
            match mihomo.stream_get("/logs?level=info").await {
                Ok(resp) if resp.status().is_success() => {
                    let mut stream = resp.bytes_stream();
                    while let Some(chunk_res) = stream.next().await {
                        let Ok(chunk) = chunk_res else { break };
                        buf.extend_from_slice(&chunk);
                        while let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                            if let Ok(line) = std::str::from_utf8(&buf[..nl]) {
                                let trimmed = line.trim();
                                if !trimmed.is_empty() {
                                    if let Ok(parsed) = serde_json::from_str::<RawCoreLog>(trimmed) {
                                        let now_str = Local::now().format("%H:%M:%S").to_string();
                                        self.push_log_entry(
                                            parsed.log_type.as_ref(),
                                            parsed.payload.as_ref(),
                                            Instant::now(),
                                            now_str,
                                        );
                                    }
                                }
                            }
                            buf.drain(..=nl);
                        }
                        if buf.len() > 8192 {
                            buf.clear();
                        }
                    }
                }
                _ => {}
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }

    async fn run_traffic_collector(&self, mihomo: MihomoClient) {
        let mut buf: Vec<u8> = Vec::with_capacity(512);
        loop {
            buf.clear();
            match mihomo.stream_get("/traffic").await {
                Ok(resp) if resp.status().is_success() => {
                    let mut stream = resp.bytes_stream();
                    while let Some(chunk_res) = stream.next().await {
                        let Ok(chunk) = chunk_res else { break };
                        buf.extend_from_slice(&chunk);
                        while let Some(nl) = buf.iter().position(|&b| b == b'\n') {
                            if let Ok(line) = std::str::from_utf8(&buf[..nl]) {
                                let trimmed = line.trim();
                                if !trimmed.is_empty() {
                                    if let Ok(tick) = serde_json::from_str::<RawTrafficTick>(trimmed) {
                                        self.push_traffic_point(TrafficPoint {
                                            ts: Utc::now().timestamp(),
                                            down: tick.down,
                                            up: tick.up,
                                        });
                                    }
                                }
                            }
                            buf.drain(..=nl);
                        }
                        if buf.len() > 4096 {
                            buf.clear();
                        }
                    }
                }
                _ => {}
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_hub() -> TelemetryHub {
        let (log_tx, _) = broadcast::channel(16);
        let (traffic_tx, _) = broadcast::channel(16);
        TelemetryHub {
            logs: Arc::new(Mutex::new(VecDeque::new())),
            log_tx,
            traffic: Arc::new(Mutex::new(VecDeque::new())),
            traffic_tx,
        }
    }

    #[test]
    fn evicts_logs_older_than_180_seconds_and_caps_at_600() {
        let hub = test_hub();
        let now = Instant::now();
        let old = now - Duration::from_secs(200);

        {
            let mut logs = hub.logs.lock().unwrap();
            logs.push_back(CoreLogEntry {
                ts_instant: old,
                time: "10:00:00".to_string(),
                level: "info".to_string(),
                payload: "expired-entry".to_string(),
            });
        }

        for i in 0..650 {
            hub.push_log_entry("info", &format!("msg-{}", i), now, "10:03:00".to_string());
        }

        let hist = hub.logs_history("info");
        assert_eq!(hist.len(), LOG_MAX_ENTRIES);
        assert_eq!(hist[0].payload, "msg-50");
        assert!(!hist.iter().any(|x| x.payload == "expired-entry"));
    }

    #[test]
    fn filters_by_level_and_formats_download_text() {
        let hub = test_hub();
        let now = Instant::now();
        hub.push_log_entry("info", "tcp connect a.com", now, "12:00:01".to_string());
        hub.push_log_entry("warning", "dns slow", now, "12:00:02".to_string());
        hub.push_log_entry("error", "tls handshake failed", now, "12:00:03".to_string());

        assert_eq!(hub.logs_history("info").len(), 3);
        assert_eq!(hub.logs_history("warning").len(), 2);
        assert_eq!(hub.logs_history("error").len(), 1);

        let dl = hub.logs_download_text("warning");
        assert_eq!(
            dl,
            "[12:00:02] [WARNING] dns slow\n[12:00:03] [ERROR] tls handshake failed\n"
        );
    }

    #[test]
    fn caps_traffic_history_at_180_points() {
        let hub = test_hub();
        for i in 0..220 {
            hub.push_traffic_point(TrafficPoint {
                ts: 1700000000 + i,
                down: i as u64 * 100,
                up: i as u64 * 20,
            });
        }
        let hist = hub.traffic_history();
        assert_eq!(hist.len(), TRAFFIC_MAX_POINTS);
        assert_eq!(hist[0].ts, 1700000040);
    }
}
