use chrono::Local;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

const MAX_FILE_SIZE: u64 = 2 * 1024 * 1024; // 2 MB
const MAX_MEMORY_LINES: usize = 1000;

#[derive(Debug, Clone, Serialize)]
pub struct LogEntry {
    pub time: String,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogStats {
    pub file_path: String,
    pub linux_path: String,
    pub smb_path: String,
    pub size_bytes: u64,
    pub size_formatted: String,
    pub total_buffered_lines: usize,
}

pub struct PanelLogger {
    log_dir: PathBuf,
    log_file: PathBuf,
    old_log_file: PathBuf,
    buffer: Mutex<VecDeque<LogEntry>>,
}

static GLOBAL_LOGGER: OnceLock<PanelLogger> = OnceLock::new();

pub fn init_global_logger(data_dir: &PathBuf) {
    let logger = PanelLogger::new(data_dir);
    logger.load_existing();
    let _ = GLOBAL_LOGGER.set(logger);
    log_info("Подсистема логирования Rust-панели инициализирована");
}

pub fn logger() -> Option<&'static PanelLogger> {
    GLOBAL_LOGGER.get()
}

pub fn log_info(msg: impl AsRef<str>) {
    if let Some(l) = GLOBAL_LOGGER.get() {
        l.log("info", msg.as_ref());
    }
}

pub fn log_warn(msg: impl AsRef<str>) {
    if let Some(l) = GLOBAL_LOGGER.get() {
        l.log("warn", msg.as_ref());
    }
}

pub fn log_error(msg: impl AsRef<str>) {
    if let Some(l) = GLOBAL_LOGGER.get() {
        l.log("error", msg.as_ref());
    }
}

impl PanelLogger {
    pub fn new(data_dir: &PathBuf) -> Self {
        let log_dir = data_dir.join("logs");
        let _ = fs::create_dir_all(&log_dir);
        let log_file = log_dir.join("panel.log");
        let old_log_file = log_dir.join("panel.log.old");
        #[cfg(target_os = "linux")]
        {
            let symlink_path = PathBuf::from("/opt/var/log/mihomo-controller.log");
            if PathBuf::from("/opt/var/log").exists() && !symlink_path.exists() {
                let _ = std::os::unix::fs::symlink(&log_file, &symlink_path);
            }
        }
        Self {
            log_dir,
            log_file,
            old_log_file,
            buffer: Mutex::new(VecDeque::with_capacity(MAX_MEMORY_LINES)),
        }
    }

    pub fn with_capacity(data_dir: &PathBuf, _cap: usize) -> Self {
        Self::new(data_dir)
    }

    pub fn load_existing(&self) {
        let Ok(content) = fs::read_to_string(&self.log_file) else {
            return;
        };
        let lines: Vec<&str> = content.lines().filter(|l| !l.trim().is_empty()).collect();
        let start = lines.len().saturating_sub(MAX_MEMORY_LINES);
        let mut buf = self.buffer.lock().unwrap();
        for line in &lines[start..] {
            if let Some(entry) = parse_log_line(line) {
                if buf.len() >= MAX_MEMORY_LINES {
                    buf.pop_front();
                }
                buf.push_back(entry);
            }
        }
    }

    pub fn log(&self, level: &str, message: &str) {
        let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let clean = strip_ansi(message);
        let lvl_lower = level.to_lowercase();
        let formatted = format!("[{}] [{}] {}", now, level.to_uppercase(), clean);

        {
            let mut buf = self.buffer.lock().unwrap();
            if buf.len() >= MAX_MEMORY_LINES {
                buf.pop_front();
            }
            buf.push_back(LogEntry {
                time: now,
                level: lvl_lower,
                message: clean,
            });
        }

        self.append_line(&formatted);
    }

    fn append_line(&self, line: &str) {
        let _ = fs::create_dir_all(&self.log_dir);
        if let Ok(meta) = fs::metadata(&self.log_file) {
            if meta.len() >= MAX_FILE_SIZE {
                let _ = fs::remove_file(&self.old_log_file);
                let _ = fs::rename(&self.log_file, &self.old_log_file);
                let notice = format!(
                    "[{}] [INFO] [LogRotation] Лог превысил 2 МБ, сохранён в panel.log.old\n",
                    Local::now().format("%Y-%m-%d %H:%M:%S")
                );
                let _ = fs::write(&self.log_file, notice);
            }
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.log_file) {
            let _ = writeln!(file, "{}", line);
        }
    }

    pub fn recent(&self, tail: usize, level: &str, search: &str) -> Vec<LogEntry> {
        let tail = tail.clamp(1, MAX_MEMORY_LINES);
        let level_l = level.to_lowercase();
        let search_l = search.trim().to_lowercase();

        let buf = self.buffer.lock().unwrap();
        let mut filtered: Vec<LogEntry> = buf
            .iter()
            .filter(|item| {
                if level_l != "all" && item.level != level_l {
                    return false;
                }
                if !search_l.is_empty()
                    && !item.message.to_lowercase().contains(&search_l)
                    && !item.time.to_lowercase().contains(&search_l)
                {
                    return false;
                }
                true
            })
            .cloned()
            .collect();

        if filtered.len() > tail {
            filtered.drain(0..filtered.len() - tail);
        }
        filtered
    }

    pub fn clear(&self) -> Result<(), String> {
        {
            let mut buf = self.buffer.lock().unwrap();
            buf.clear();
            let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
            buf.push_back(LogEntry {
                time: now.clone(),
                level: "info".to_string(),
                message: "Журнал веб-панели очищен пользователем через интерфейс.".to_string(),
            });
        }
        let notice = format!(
            "[{}] [INFO] Журнал веб-панели очищен пользователем через интерфейс.\n",
            Local::now().format("%Y-%m-%d %H:%M:%S")
        );
        fs::write(&self.log_file, notice).map_err(|e| e.to_string())
    }

    pub fn stats(&self) -> LogStats {
        let size = fs::metadata(&self.log_file).map(|m| m.len()).unwrap_or(0);
        let buf_len = self.buffer.lock().unwrap().len();
        let file_str = self.log_file.to_string_lossy().to_string();
        let host = hostname_str();
        LogStats {
            file_path: file_str.clone(),
            linux_path: file_str,
            smb_path: format!(r"\\{}\opkg\root\mihomo-controller\logs\panel.log", host),
            size_bytes: size,
            size_formatted: format!("{:.1} KB", size as f64 / 1024.0),
            total_buffered_lines: buf_len,
        }
    }

    pub fn file_path(&self) -> &PathBuf {
        &self.log_file
    }

    pub fn len(&self) -> usize {
        self.buffer.lock().unwrap().len()
    }
}

fn parse_log_line(line: &str) -> Option<LogEntry> {
    if line.starts_with('[') {
        if let Some(end_time) = line.find("] [") {
            let time = &line[1..end_time];
            let rest = &line[end_time + 3..];
            if let Some(end_lvl) = rest.find("] ") {
                let level = rest[..end_lvl].to_lowercase();
                let message = rest[end_lvl + 2..].to_string();
                return Some(LogEntry {
                    time: time.to_string(),
                    level,
                    message,
                });
            }
        }
    }
    Some(LogEntry {
        time: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        level: "info".to_string(),
        message: line.to_string(),
    })
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            while let Some(&nc) = chars.peek() {
                chars.next();
                if nc.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn hostname_str() -> String {
    if let Ok(h) = fs::read_to_string("/proc/sys/kernel/hostname") {
        let t = h.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Keenetic".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_respects_max_capacity() {
        let tmp = std::env::temp_dir().join(format!("mc_logger_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let logger = PanelLogger::with_capacity(&tmp, MAX_MEMORY_LINES);
        for i in 0..(MAX_MEMORY_LINES + 150) {
            logger.log("info", &format!("msg {}", i));
        }
        assert_eq!(logger.len(), MAX_MEMORY_LINES);
        let recent = logger.recent(5, "all", "");
        assert_eq!(recent.len(), 5);
        assert_eq!(recent[4].message, format!("msg {}", MAX_MEMORY_LINES + 149));
        let _ = fs::remove_dir_all(&tmp);
    }
}
