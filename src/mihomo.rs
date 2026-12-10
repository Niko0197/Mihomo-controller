use crate::config::{extract_mihomo_controller_settings, AppConfig};
use reqwest::{Client, Method, Response};
use serde_json::Value;
use std::fs;
use std::time::Duration;

#[derive(Clone)]
pub struct MihomoClient {
    http: Client,
    stream_http: Client,
    cfg: AppConfig,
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
            .pool_max_idle_per_host(4)
            .build()
            .unwrap_or_else(|_| Client::new());

        let stream_http = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            stream_http,
            cfg,
        }
    }

    pub fn shared_http(&self) -> &Client {
        &self.http
    }

    pub fn controller_endpoint(&self) -> (String, u16, Option<String>) {
        let active = self.cfg.active_config_path();
        if let Ok(yaml) = fs::read_to_string(active) {
            extract_mihomo_controller_settings(&yaml)
        } else {
            extract_mihomo_controller_settings("")
        }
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

        let mut req = self.stream_http.get(&url);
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
