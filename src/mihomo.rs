use crate::config::{extract_mihomo_controller_settings, AppConfig};
use reqwest::{Client, Method, Response};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

struct CachedEndpoint {
    path: PathBuf,
    mtime: Option<SystemTime>,
    len: u64,
    endpoint: (String, u16, Option<String>),
}

#[derive(Clone)]
pub struct MihomoClient {
    http: Client,
    cfg: AppConfig,
    endpoint_cache: Arc<Mutex<Option<CachedEndpoint>>>,
}

#[derive(Debug, Clone)]
pub struct MihomoResponse {
    pub status: u16,
    pub body: String,
}

impl MihomoClient {
    pub fn new(cfg: AppConfig) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .pool_max_idle_per_host(2)
            .pool_idle_timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            cfg,
            endpoint_cache: Arc::new(Mutex::new(None)),
        }
    }

    pub fn shared_http(&self) -> &Client {
        &self.http
    }

    pub fn controller_endpoint(&self) -> (String, u16, Option<String>) {
        let active = self.cfg.active_config_path();
        let meta = fs::metadata(&active).ok();
        let mtime = meta.as_ref().and_then(|m| m.modified().ok());
        let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);

        {
            let guard = self.endpoint_cache.lock().unwrap();
            if let Some(ref cached) = *guard {
                if cached.path == active && cached.mtime == mtime && cached.len == len {
                    return cached.endpoint.clone();
                }
            }
        }

        let endpoint = if let Ok(yaml) = fs::read_to_string(&active) {
            extract_mihomo_controller_settings(&yaml)
        } else {
            extract_mihomo_controller_settings("")
        };

        {
            let mut guard = self.endpoint_cache.lock().unwrap();
            *guard = Some(CachedEndpoint {
                path: active,
                mtime,
                len,
                endpoint: endpoint.clone(),
            });
        }

        endpoint
    }

    pub async fn request(
        &self,
        method: Method,
        endpoint: &str,
        body: Option<Value>,
        timeout_ms: u64,
    ) -> Result<MihomoResponse, String> {
        let (host, port, secret) = self.controller_endpoint();
        let url = format!("http://{}:{}{}", host, port, endpoint);

        let mut req = self
            .http
            .request(method, &url)
            .timeout(Duration::from_millis(timeout_ms))
            .header("Content-Type", "application/json");

        if let Some(sec) = secret {
            if !sec.is_empty() {
                req = req.header("Authorization", format!("Bearer {}", sec));
            }
        }
        if let Some(b) = body {
            req = req.json(&b);
        }

        let resp = req.send().await.map_err(|e| format!("Mihomo API error: {}", e))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| format!("Mihomo response read error: {}", e))?;

        Ok(MihomoResponse { status, body: text })
    }

    pub async fn stream_get(&self, endpoint: &str) -> Result<Response, String> {
        let (host, port, secret) = self.controller_endpoint();
        let url = format!("http://{}:{}{}", host, port, endpoint);

        let mut req = self.http.get(&url);
        if let Some(sec) = secret {
            if !sec.is_empty() {
                req = req.header("Authorization", format!("Bearer {}", sec));
            }
        }
        req.send().await.map_err(|e| format!("Mihomo stream error: {}", e))
    }

    pub async fn reload_config(&self) -> Result<MihomoResponse, String> {
        let path_str = self.cfg.active_config_path().to_string_lossy().to_string();
        self.request(
            Method::PUT,
            "/configs",
            Some(serde_json::json!({ "path": path_str })),
            15000,
        )
        .await
    }

    pub async fn get_proxies(&self) -> Result<MihomoResponse, String> {
        self.request(Method::GET, "/proxies", None, 5000).await
    }

    pub async fn get_providers(&self) -> Result<MihomoResponse, String> {
        self.request(Method::GET, "/providers/proxies", None, 5000).await
    }

    pub async fn get_connections(&self) -> Result<MihomoResponse, String> {
        self.request(Method::GET, "/connections", None, 5000).await
    }
}
