use crate::clients::ClientsManager;
use crate::config::{
    check_config_wifi_health, extract_mihomo_controller_settings, find_controller_init_script,
    find_xkeen_init_script, AppConfig,
};
use crate::dns::{parse_dns_config, replace_dns_section_in_yaml, DnsConfig};
use crate::dpi::{action_stub, status_stub};
use crate::logger::{log_error, log_info, logger};
use crate::mihomo::MihomoClient;
use crate::system_stats::{read_process_rss_bytes, SystemMonitor};
use crate::telemetry_hub::{level_rank, TelemetryHub};
use crate::updater_bg::{compare_semver, BackgroundUpdater};
use crate::yaml_utils::{
    add_provider_to_config, add_use_to_group_in_lines, decrypt_incy_link,
    ensure_custom_rule_providers_in_config, extract_outbound_rules, extract_proxies_from_yaml,
    get_all_groups_from_config, get_global_groups_from_config, get_group_name_key,
    get_match_target, get_proxy_providers_from_config, inject_proxy_into_config,
    inject_proxy_into_group, modify_rule_line, normalize_subscription_url, parse_all_rules,
    parse_domain_or_ip, parse_dynamic_rules, parse_proxy_uri, parse_v2ray_or_singbox_json,
    purge_provider_from_config, reorder_providers_in_config, sanitize_slug,
    serialize_proxy_to_uri, serialize_proxy_to_yaml, set_match_target, strip_local_rules,
    strip_routing_rules, update_dynamic_rules_in_yaml, update_provider_in_config, DynamicRule,
    ProviderOptions,
};
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use futures_util::TryStreamExt;
use reqwest::Method;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(RustEmbed)]
#[folder = "frontend/dist"]
struct FrontendAssets;

#[derive(Clone)]
pub struct AppState {
    pub cfg: AppConfig,
    pub mihomo: MihomoClient,
    pub sys: Arc<SystemMonitor>,
    pub clients: Arc<ClientsManager>,
    pub updater: Arc<BackgroundUpdater>,
    pub telemetry: Arc<TelemetryHub>,
    pub ping_cache: Arc<std::sync::Mutex<HashMap<String, (u64, std::time::Instant)>>>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        // System & Diagnostics
        .route("/api/system/stats", get(handle_system_stats))
        .route("/api/system/hwid", get(handle_system_hwid))
        .route("/api/system/versions", get(handle_system_versions))
        .route("/api/system/check-updates", get(handle_check_updates))
        .route("/api/system/update", post(handle_system_update))
        .route("/api/system/panel-logs", get(handle_get_panel_logs))
        .route("/api/system/panel-logs/download", get(handle_download_panel_logs))
        .route("/api/system/panel-logs/clear", post(handle_clear_panel_logs))
        .route("/api/system/diagnostics", get(handle_system_diagnostics))
        .route("/api/server/restart", post(handle_server_restart))
        .route("/api/wifi/info", get(handle_wifi_info))
        // Mihomo & XKeen control
        .route("/api/mihomo/mode", get(handle_get_mode).post(handle_set_mode))
        .route("/api/mihomo/version", get(handle_mihomo_version))
        .route("/api/mihomo/releases", get(handle_mihomo_releases))
        .route("/api/mihomo/update", post(handle_mihomo_update))
        .route("/api/xkeen/status", get(handle_xkeen_status))
        .route("/api/xkeen/toggle", post(handle_xkeen_toggle))
        .route("/api/xkeen/restart", post(handle_xkeen_restart))
        .route("/api/xkeen/traffic", get(handle_xkeen_traffic))
        .route("/api/xkeen/traffic/history", get(handle_xkeen_traffic_history))
        .route("/api/xkeen/logs", get(handle_xkeen_logs))
        .route("/api/xkeen/logs/history", get(handle_xkeen_logs_history))
        .route("/api/xkeen/logs/download", get(handle_xkeen_logs_download))
        .route("/api/xkeen/logs/clear", post(handle_xkeen_logs_clear))
        .route(
            "/api/xkeen/connections",
            get(handle_xkeen_connections).delete(handle_close_all_connections),
        )
        .route("/api/xkeen/connections/:id", delete(handle_close_connection))
        .route("/api/xkeen/trace", get(handle_xkeen_trace))
        .route("/api/xkeen/proxies", get(handle_get_xkeen_proxies))
        .route("/api/xkeen/proxies/:name", put(handle_put_xkeen_proxy))
        .route("/api/xkeen/providers", get(handle_get_xkeen_providers))
        .route(
            "/api/xkeen/providers/:name/healthcheck",
            get(handle_xkeen_provider_healthcheck),
        )
        // Leaks & Tor
        .route("/api/data", get(handle_get_data))
        .route("/api/apply", post(handle_apply))
        .route("/api/tor-bridges", get(handle_get_tor_bridges))
        .route("/api/tor-bridges/update", post(handle_update_tor_bridges))
        // Proxies / Providers / Subs
        .route("/api/import-proxies", post(handle_import_proxies))
        .route("/api/decode-happ", post(handle_decode_happ))
        .route("/api/decode-crypto-link", post(handle_decode_happ))
        .route("/api/providers", get(handle_get_providers))
        .route("/api/providers/add", post(handle_add_provider))
        .route("/api/providers/edit", post(handle_edit_provider))
        .route("/api/providers/delete", post(handle_delete_provider))
        .route("/api/providers/reorder", post(handle_reorder_providers))
        .route("/api/providers/probe", post(handle_probe_provider))
        .route("/api/providers/update", post(handle_update_provider))
        .route("/api/proxies", get(handle_get_proxies))
        .route("/api/proxies/ping", post(handle_ping_proxy))
        .route("/api/sub_cleaner", get(handle_sub_cleaner))
        .route("/sub/:name", get(handle_export_sub_path))
        .route("/api/sub/export", get(handle_export_sub_query))
        .route("/api/sub", get(handle_export_sub_query))
        // Clients
        .route("/api/clients", get(handle_get_clients))
        .route("/api/clients/toggle", post(handle_toggle_client))
        .route("/api/clients/rename", post(handle_rename_client))
        .route("/api/clients/group", post(handle_set_client_group))
        .route("/api/clients/zapret", post(handle_set_client_zapret))
        // DNS & Config & Rules
        .route("/api/dns", get(handle_get_dns).post(handle_save_dns))
        .route("/api/config/files", get(handle_config_files))
        .route("/api/config", get(handle_get_config).post(handle_save_config))
        .route("/api/config/mihomo_full.yaml", get(handle_config_full))
        .route("/api/config/mihomo_lite.yaml", get(handle_config_lite))
        .route("/api/config/rules.yaml", get(handle_export_rules_yaml))
        .route("/api/export/rules.yaml", get(handle_export_rules_yaml))
        .route("/rules.yaml", get(handle_export_rules_yaml))
        .route("/outbound_rules.yaml", get(handle_export_rules_yaml))
        .route("/api/config/routing-groups", get(handle_routing_groups))
        .route(
            "/api/config/dynamic-rules",
            get(handle_get_dynamic_rules)
                .post(handle_add_dynamic_rule)
                .put(handle_update_dynamic_rule_target)
                .delete(handle_delete_dynamic_rule),
        )
        .route(
            "/api/config/dynamic-rules/reorder",
            post(handle_reorder_rules).put(handle_reorder_rules),
        )
        .route(
            "/api/config/rules/reorder",
            post(handle_reorder_rules).put(handle_reorder_rules),
        )
        .route(
            "/api/config/match-target",
            get(handle_get_match_target).post(handle_set_match_target),
        )
        // DPI Tuner
        .route("/api/dpi/status", get(handle_dpi_status))
        .route("/api/dpi/lock", post(handle_dpi_lock))
        .route("/api/dpi/benchmark", post(handle_dpi_benchmark))
        .route("/api/dpi/test-custom", post(handle_dpi_test_custom))
        .route("/api/dpi/apply", post(handle_dpi_apply))
        .route("/api/dpi/auto-heal/run", post(handle_dpi_auto_heal_run))
        .route("/api/dpi/auto-heal/settings", post(handle_dpi_auto_heal_settings))
        .route("/version.json", get(handle_version_json))
        // Static assets + SPA fallback
        .fallback(handle_static)
        .with_state(state)
}

fn json_err(status: StatusCode, msg: impl Into<String>) -> Response {
    let m = msg.into();
    (status, Json(json!({ "success": false, "message": m, "error": m }))).into_response()
}

fn read_active_yaml(cfg: &AppConfig) -> Result<String, String> {
    let path = cfg.active_config_path();
    fs::read_to_string(&path).map_err(|e| format!("Не удалось прочитать {:?}: {}", path, e))
}

fn save_with_backup_and_reload<'a>(
    cfg: &'a AppConfig,
    new_yaml: &'a str,
    mihomo: &'a MihomoClient,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send + 'a>> {
    Box::pin(async move {
        let active = cfg.active_config_path();
        let tmp_bak = active.with_extension("yaml.tmp_bak");
        let bak = active.with_extension("yaml.bak");
        let mut had_bak = false;
        if active.exists() {
            fs::copy(&active, &tmp_bak).map_err(|e| e.to_string())?;
            had_bak = true;
        }
        fs::write(&active, new_yaml).map_err(|e| e.to_string())?;
        let reload = mihomo.reload_config().await;
        match reload {
            Ok(r) if r.status == 200 || r.status == 204 => {
                if had_bak {
                    let _ = fs::copy(&tmp_bak, &bak);
                    let _ = fs::remove_file(&tmp_bak);
                }
                Ok(())
            }
            Ok(r) => {
                if had_bak && tmp_bak.exists() {
                    let _ = fs::copy(&tmp_bak, &active);
                    let _ = fs::remove_file(&tmp_bak);
                }
                let msg = serde_json::from_str::<Value>(&r.body)
                    .ok()
                    .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(|s| s.to_string()))
                    .unwrap_or_else(|| format!("Mihomo API вернул код {}", r.status));
                Err(msg)
            }
            Err(e) => {
                // If Mihomo isn't running yet, keep saved config if requested, else warn
                if had_bak {
                    let _ = fs::copy(&tmp_bak, &bak);
                    let _ = fs::remove_file(&tmp_bak);
                }
                log_error(format!("Mihomo reload warning: {}", e));
                Ok(())
            }
        }
    })
}

// === Static / Embedded Frontend ===

async fn handle_version_json() -> Response {
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "branch": "main",
        "runtime": "rust"
    }))
    .into_response()
}

async fn handle_static(uri: Uri) -> Response {
    let raw_path = uri.path().trim_start_matches('/');
    let path = if raw_path.is_empty() { "index.html" } else { raw_path };

    if let Some(asset) = FrontendAssets::get(path) {
        return serve_embedded_asset(path, asset.data.into_owned());
    }
    if let Some(index) = FrontendAssets::get("index.html") {
        return serve_embedded_asset("index.html", index.data.into_owned());
    }
    (StatusCode::NOT_FOUND, "404 Not Found").into_response()
}

fn serve_embedded_asset(path: &str, bytes: Vec<u8>) -> Response {
    let mime = mime_guess::from_path(path).first_or_octet_stream();
    let mut headers = HeaderMap::new();
    if let Ok(val) = HeaderValue::from_str(mime.as_ref()) {
        headers.insert(header::CONTENT_TYPE, val);
    }
    if path.starts_with("assets/") {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        );
    } else {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    }
    (StatusCode::OK, headers, bytes).into_response()
}

// === System & Diagnostics ===

async fn handle_system_stats(State(st): State<AppState>) -> Response {
    Json(st.sys.stats()).into_response()
}

async fn handle_system_hwid(State(st): State<AppState>) -> Response {
    Json(st.sys.get_hardware_info().await).into_response()
}

async fn handle_wifi_info(State(st): State<AppState>) -> Response {
    Json(st.sys.get_wifi_info().await).into_response()
}

async fn handle_system_diagnostics(State(st): State<AppState>) -> Response {
    let active_cfg = st.cfg.active_config_path();
    let yaml_text = fs::read_to_string(&active_cfg).unwrap_or_default();
    let wifi_checks = check_config_wifi_health(&yaml_text);
    let (ctrl_host, ctrl_port, secret) = extract_mihomo_controller_settings(&yaml_text);

    let xkeen_init = find_xkeen_init_script().map(|p| p.to_string_lossy().to_string());
    let mihomo_reach = st
        .mihomo
        .request(Method::GET, "/version", None, 2000)
        .await;
    let rci_ok = st
        .mihomo
        .shared_http()
        .get("http://127.0.0.1:79/rci/show/version")
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);

    Json(json!({
        "success": true,
        "arch": st.updater.get_cpu_architecture(),
        "activeConfigPath": active_cfg.to_string_lossy(),
        "xkeenInitScript": xkeen_init,
        "mihomoController": format!("{}:{}", ctrl_host, ctrl_port),
        "mihomoSecretConfigured": secret.is_some(),
        "mihomoApiStatus": mihomo_reach.as_ref().map(|r| r.status as i32).unwrap_or(-1),
        "rciAvailable": rci_ok,
        "byedpiStub": true,
        "checks": wifi_checks,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct ModeQuery {
    mode: Option<String>,
}

async fn handle_system_versions(
    State(_st): State<AppState>,
    Query(q): Query<ModeQuery>,
) -> Response {
    let mode = q.mode.unwrap_or_else(|| "main".to_string());
    let cur_ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    Json(json!({
        "success": true,
        "currentBranch": "main",
        "currentVersion": cur_ver,
        "currentSha": "rust-release",
        "targetBranch": if mode == "all" { "Dev" } else { "main" },
        "mode": mode,
        "commits": [{
            "sha": "rust-2.0",
            "shortSha": "v2.0.0",
            "date": "2026-12-10",
            "author": "Mihomo Controller Rust",
            "message": "Rust + React rewrite for Keenetic aarch64 (minimal RAM + Wi-Fi bugfixes)",
            "tags": [cur_ver],
            "isCurrent": true
        }]
    }))
    .into_response()
}

async fn handle_check_updates(
    State(st): State<AppState>,
    Query(q): Query<ModeQuery>,
) -> Response {
    let mode = q.mode.unwrap_or_else(|| "main".to_string());
    let cur_panel = format!("v{}", env!("CARGO_PKG_VERSION"));
    let cur_core = st.updater.get_mihomo_version().await;
    let mut core_update = false;
    let mut latest_core = cur_core.clone();
    let mut core_dl: Option<String> = None;
    let mut core_pre = false;

    if let Ok(releases) = st.updater.get_mihomo_releases().await {
        let target = if mode == "main" {
            releases.iter().find(|r| !r.prerelease)
        } else {
            releases.first()
        };
        if let Some(rel) = target {
            latest_core = rel.tag_name.clone();
            core_dl = rel.download_url.clone();
            core_pre = rel.prerelease;
            if cur_core != "Не установлено" && compare_semver(&latest_core, &cur_core) > 0 {
                core_update = true;
            }
        }
    }

    Json(json!({
        "success": true,
        "mode": mode,
        "panel": {
            "updateAvailable": false,
            "currentVersion": cur_panel,
            "latestVersion": cur_panel,
            "latestSha": "rust-2.0",
            "channel": if mode == "main" { "main" } else { "dev" },
            "releaseNotes": []
        },
        "core": {
            "updateAvailable": core_update,
            "currentVersion": cur_core,
            "latestVersion": latest_core,
            "tag": latest_core,
            "isPrerelease": core_pre,
            "downloadUrl": core_dl
        }
    }))
    .into_response()
}

async fn handle_system_update() -> Response {
    Json(json!({
        "success": false,
        "message": "Панель скомпилирована в единый нативный бинарник Rust. Для обновления замените бинарник mihomo-controller."
    }))
    .into_response()
}

#[derive(Deserialize)]
struct PanelLogsQuery {
    tail: Option<usize>,
    level: Option<String>,
    search: Option<String>,
}

async fn handle_get_panel_logs(Query(q): Query<PanelLogsQuery>) -> Response {
    let Some(l) = logger() else {
        return Json(json!({ "success": true, "lines": [], "stats": {} })).into_response();
    };
    let tail = q.tail.unwrap_or(500);
    let level = q.level.unwrap_or_else(|| "all".to_string());
    let search = q.search.unwrap_or_default();
    Json(json!({
        "success": true,
        "stats": l.stats(),
        "lines": l.recent(tail, &level, &search),
    }))
    .into_response()
}

async fn handle_download_panel_logs() -> Response {
    let Some(l) = logger() else {
        return (StatusCode::NOT_FOUND, "Логи недоступны").into_response();
    };
    match fs::read(l.file_path()) {
        Ok(bytes) => {
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
            headers.insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"mihomo-controller-panel.log\""),
            );
            (StatusCode::OK, headers, bytes).into_response()
        }
        Err(_) => (StatusCode::NOT_FOUND, "Файл логов панели пока не создан.").into_response(),
    }
}

async fn handle_clear_panel_logs() -> Response {
    let Some(l) = logger() else {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, "Logger not initialized");
    };
    match l.clear() {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_server_restart(State(st): State<AppState>) -> Response {
    st.clients.save_traffic_db_sync();
    let init_path = find_controller_init_script()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "/opt/etc/init.d/S99mihomo-controller".to_string());

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let _ = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(format!("sleep 1 && ({} restart || true)", init_path))
            .spawn();
        std::process::exit(0);
    });

    Json(json!({ "success": true, "message": "Веб-контроллер перезапускается..." })).into_response()
}

// === Mihomo & XKeen ===

async fn handle_get_mode(State(st): State<AppState>) -> Response {
    let mode = fs::read_to_string(&st.cfg.app_mode_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("mode").and_then(|m| m.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "rule".to_string());
    Json(json!({ "success": true, "mode": mode })).into_response()
}

#[derive(Deserialize)]
struct SetModePayload {
    mode: String,
}

async fn handle_set_mode(
    State(st): State<AppState>,
    Json(payload): Json<SetModePayload>,
) -> Response {
    let mode = payload.mode.trim().to_string();
    if !["rule", "zapret", "direct"].contains(&mode.as_str()) {
        return json_err(StatusCode::BAD_REQUEST, "Некорректный режим");
    }
    let _ = fs::write(
        &st.cfg.app_mode_path,
        json!({ "mode": mode, "updatedAt": chrono::Utc::now().to_rfc3339() }).to_string(),
    );

    if let Ok(yaml_text) = read_active_yaml(&st.cfg) {
        let target_core_mode = if mode == "direct" { "direct" } else { "rule" };
        let mut updated = Vec::new();
        let mut replaced = false;
        for line in yaml_text.lines() {
            if !replaced && line.starts_with("mode:") {
                updated.push(format!("mode: {}", target_core_mode));
                replaced = true;
            } else {
                updated.push(line.to_string());
            }
        }
        let _ = fs::write(st.cfg.active_config_path(), updated.join("\n"));
        let _ = st
            .mihomo
            .request(
                Method::PATCH,
                "/configs",
                Some(json!({ "mode": target_core_mode })),
                5000,
            )
            .await;
    }

    Json(json!({ "success": true, "mode": mode })).into_response()
}

async fn handle_mihomo_version(State(st): State<AppState>) -> Response {
    let version = st.updater.get_mihomo_version().await;
    let arch = st.updater.get_cpu_architecture();
    Json(json!({ "success": true, "version": version, "arch": arch })).into_response()
}

async fn handle_mihomo_releases(State(st): State<AppState>) -> Response {
    match st.updater.get_mihomo_releases().await {
        Ok(releases) => Json(json!({ "success": true, "releases": releases })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct MihomoUpdatePayload {
    tag: String,
    download_url: String,
}

async fn handle_mihomo_update(
    State(st): State<AppState>,
    Json(payload): Json<MihomoUpdatePayload>,
) -> Response {
    match st
        .updater
        .update_mihomo_core(&payload.tag, &payload.download_url)
        .await
    {
        Ok(msg) => Json(json!({ "success": true, "message": msg })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn check_mihomo_running(st: &AppState) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = tokio::process::Command::new("pidof").arg("mihomo").output().await {
            if out.status.success() && !out.stdout.is_empty() {
                return true;
            }
        }
    }
    st.mihomo
        .request(Method::GET, "/version", None, 1500)
        .await
        .map(|r| r.status == 200)
        .unwrap_or(false)
}

async fn handle_xkeen_status(State(st): State<AppState>) -> Response {
    let running = check_mihomo_running(&st).await;
    Json(json!({ "success": true, "running": running })).into_response()
}

async fn handle_xkeen_toggle(State(st): State<AppState>) -> Response {
    let running = check_mihomo_running(&st).await;
    let action = if running { "stop" } else { "start" };
    let Some(init_script) = find_xkeen_init_script() else {
        return json_err(
            StatusCode::NOT_FOUND,
            "Скрипт запуска XKeen/Mihomo (S05xkeen / S99xkeen / S99mihomo) не найден в /opt/etc/init.d",
        );
    };

    log_info(format!("[XKeen] Выполняем {:?} {}", init_script, action));
    let _ = tokio::process::Command::new(&init_script)
        .arg(action)
        .output()
        .await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let now_running = check_mihomo_running(&st).await;
    Json(json!({ "success": true, "running": now_running })).into_response()
}

async fn handle_xkeen_restart(State(_st): State<AppState>) -> Response {
    let Some(init_script) = find_xkeen_init_script() else {
        return json_err(
            StatusCode::NOT_FOUND,
            "Скрипт запуска XKeen/Mihomo не найден в /opt/etc/init.d",
        );
    };
    let script_clone = init_script.clone();
    tokio::spawn(async move {
        let _ = tokio::process::Command::new(&script_clone)
            .arg("restart")
            .output()
            .await;
    });
    Json(json!({ "success": true, "message": format!("Служба {:?} перезапускается...", init_script) }))
        .into_response()
}

async fn handle_xkeen_traffic_history(State(st): State<AppState>) -> Response {
    let points = st.telemetry.traffic_history();
    let mihomo_ram_bytes = read_process_rss_bytes("mihomo");
    Json(json!({
        "success": true,
        "retentionSec": 180,
        "mihomoRamBytes": mihomo_ram_bytes,
        "points": points
    }))
    .into_response()
}

async fn handle_xkeen_traffic(State(st): State<AppState>) -> Response {
    let rx = st.telemetry.subscribe_traffic();
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(pt) => {
                    if let Ok(mut line) = serde_json::to_string(&pt) {
                        line.push('\n');
                        return Some((Ok::<Bytes, std::io::Error>(Bytes::from(line)), rx));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[derive(Deserialize)]
struct LogsLevelQuery {
    level: Option<String>,
}

async fn handle_xkeen_logs_history(
    State(st): State<AppState>,
    Query(q): Query<LogsLevelQuery>,
) -> Response {
    let lvl = q.level.unwrap_or_else(|| "info".to_string());
    let lines = st.telemetry.logs_history(&lvl);
    Json(json!({
        "success": true,
        "retentionSec": 180,
        "count": lines.len(),
        "lines": lines
    }))
    .into_response()
}

async fn handle_xkeen_logs_download(
    State(st): State<AppState>,
    Query(q): Query<LogsLevelQuery>,
) -> Response {
    let lvl = q.level.unwrap_or_else(|| "info".to_string());
    let body = st.telemetry.logs_download_text(&lvl);
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8"),
            (header::CONTENT_DISPOSITION, "attachment; filename=\"mihomo-core-logs.txt\""),
        ],
        body,
    )
        .into_response()
}

async fn handle_xkeen_logs_clear(State(st): State<AppState>) -> Response {
    st.telemetry.clear_logs();
    Json(json!({ "success": true })).into_response()
}

async fn handle_xkeen_logs(
    State(st): State<AppState>,
    Query(q): Query<LogsLevelQuery>,
) -> Response {
    let lvl = q.level.unwrap_or_else(|| "info".to_string());
    if lvl.eq_ignore_ascii_case("debug") {
        return match st.mihomo.stream_get("/logs?level=debug").await {
            Ok(resp) => {
                let stream = resp
                    .bytes_stream()
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::CACHE_CONTROL, "no-cache")
                    .body(Body::from_stream(stream))
                    .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
            }
            Err(e) => (StatusCode::BAD_GATEWAY, e).into_response(),
        };
    }

    let min_r = level_rank(&lvl);
    let rx = st.telemetry.subscribe_logs();
    let stream = futures_util::stream::unfold((rx, min_r), |(mut rx, min_r)| async move {
        loop {
            match rx.recv().await {
                Ok(entry) => {
                    if level_rank(&entry.log_type) < min_r {
                        continue;
                    }
                    if let Ok(mut line) = serde_json::to_string(&entry) {
                        line.push('\n');
                        return Some((Ok::<Bytes, std::io::Error>(Bytes::from(line)), (rx, min_r)));
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    });
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn handle_xkeen_connections(State(st): State<AppState>) -> Response {
    match st.mihomo.get_connections().await {
        Ok(r) => (
            StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            r.body,
        )
            .into_response(),
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

async fn handle_close_all_connections(State(st): State<AppState>) -> Response {
    match st.mihomo.request(Method::DELETE, "/connections", None, 5000).await {
        Ok(r) => (
            StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            if r.body.is_empty() {
                r#"{"success":true}"#.to_string()
            } else {
                r.body
            },
        )
            .into_response(),
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

async fn handle_close_connection(
    State(st): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    let ep = format!("/connections/{}", urlencoding::encode(&id));
    match st.mihomo.request(Method::DELETE, &ep, None, 5000).await {
        Ok(r) => (
            StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            if r.body.is_empty() {
                r#"{"success":true}"#.to_string()
            } else {
                r.body
            },
        )
            .into_response(),
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
struct TraceQuery {
    domain: Option<String>,
}

async fn handle_xkeen_trace(
    State(st): State<AppState>,
    Query(q): Query<TraceQuery>,
) -> Response {
    let Some(raw_domain) = q.domain else {
        return json_err(StatusCode::BAD_REQUEST, "Параметр domain обязателен");
    };
    let clean = raw_domain
        .trim()
        .to_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_string();

    let mut ips = Vec::new();
    if let Ok(addrs) = tokio::net::lookup_host(format!("{}:80", clean)).await {
        for addr in addrs {
            let ip_s = addr.ip().to_string();
            if !ips.contains(&ip_s) {
                ips.push(ip_s);
            }
        }
    }
    let ipv4 = ips.iter().find(|ip| !ip.contains(':')).cloned();

    let yaml_text = read_active_yaml(&st.cfg).unwrap_or_default();
    let all_rules = parse_all_rules(&yaml_text);

    let mut steps = Vec::new();
    let mut matched_rule: Option<String> = None;
    let mut matched_policy: Option<String> = None;

    for r in all_rules {
        let val_l = r.value.to_lowercase();
        let matched = match r.rule_type.as_str() {
            "DOMAIN" => clean == val_l,
            "DOMAIN-SUFFIX" => clean == val_l || clean.ends_with(&format!(".{}", val_l)),
            "DOMAIN-KEYWORD" => clean.contains(&val_l),
            "RULE-SET" => {
                let p = val_l.split('@').next().unwrap_or(&val_l);
                clean.contains(p)
            }
            "IP-CIDR" => ipv4
                .as_deref()
                .map(|ip| ip_matches_cidr(ip, &r.value))
                .unwrap_or(false),
            "MATCH" => true,
            _ => false,
        };
        let rule_str = if r.value.is_empty() {
            format!("{},{}", r.rule_type, r.target)
        } else {
            format!("{},{},{}", r.rule_type, r.value, r.target)
        };
        steps.push(json!({
            "rule": rule_str,
            "matched": matched,
            "reason": if matched { "Совпадение правила" } else { "Не совпало" }
        }));
        if matched {
            matched_rule = Some(rule_str);
            matched_policy = Some(r.target);
            break;
        }
    }

    let policy = matched_policy.clone().unwrap_or_else(|| "DIRECT".to_string());
    let mut chain = vec![policy.clone()];
    let mut final_proxy = policy.clone();
    let mut final_type = String::new();
    let mut final_delay: Option<u64> = None;

    if policy != "DIRECT" && policy != "REJECT" {
        if let Ok(pr) = st.mihomo.get_proxies().await {
            if let Ok(v) = serde_json::from_str::<Value>(&pr.body) {
                if let Some(proxies) = v.get("proxies").and_then(|x| x.as_object()) {
                    let mut cur = policy;
                    let mut visited = HashSet::new();
                    for _ in 0..6 {
                        if !visited.insert(cur.clone()) {
                            break;
                        }
                        let Some(obj) = proxies.get(&cur) else { break };
                        final_type = obj.get("type").and_then(|t| t.as_str()).unwrap_or("").to_string();
                        if let Some(hist) = obj.get("history").and_then(|h| h.as_array()) {
                            if let Some(last) = hist.last() {
                                final_delay = last.get("delay").and_then(|d| d.as_u64());
                            }
                        }
                        if let Some(next) = obj.get("now").and_then(|n| n.as_str()) {
                            chain.push(next.to_string());
                            final_proxy = next.to_string();
                            cur = next.to_string();
                        } else {
                            break;
                        }
                    }
                }
            }
        }
    }

    Json(json!({
        "success": true,
        "domain": clean,
        "ips": ips,
        "country": Value::Null,
        "matchedRule": matched_rule,
        "matchedPolicy": matched_policy,
        "chain": chain,
        "finalProxy": final_proxy,
        "finalProxyType": final_type,
        "finalProxyDelay": final_delay,
        "steps": steps
    }))
    .into_response()
}

fn ip_matches_cidr(ip: &str, cidr: &str) -> bool {
    let Ok(addr) = ip.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let Some((net_s, prefix_s)) = cidr.split_once('/') else {
        return false;
    };
    let Ok(net) = net_s.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let Ok(prefix) = prefix_s.parse::<u32>() else {
        return false;
    };
    if prefix > 32 {
        return false;
    }
    let mask = if prefix == 0 {
        0u32
    } else {
        !0u32 << (32 - prefix)
    };
    (u32::from(addr) & mask) == (u32::from(net) & mask)
}

async fn handle_get_xkeen_proxies(State(st): State<AppState>) -> Response {
    match st.mihomo.get_proxies().await {
        Ok(r) => {
            if let Ok(mut v) = serde_json::from_str::<Value>(&r.body) {
                let cache = st.ping_cache.lock().unwrap();
                if let Some(proxies) = v.get_mut("proxies").and_then(|p| p.as_object_mut()) {
                    for (name, obj) in proxies.iter_mut() {
                        let cached = cache.get(name).and_then(|(d, t)| {
                            if t.elapsed() < Duration::from_secs(900) {
                                Some(*d)
                            } else {
                                None
                            }
                        });
                        if let Some(delay) = cached {
                            if delay > 0 {
                                let arr = obj
                                    .as_object_mut()
                                    .and_then(|m| {
                                        m.entry("history")
                                            .or_insert_with(|| Value::Array(Vec::new()))
                                            .as_array_mut()
                                    });
                                if let Some(h) = arr {
                                    h.push(json!({ "time": chrono::Utc::now().to_rfc3339(), "delay": delay }));
                                }
                            }
                        }
                    }
                }
                return (
                    StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
                    Json(v),
                )
                    .into_response();
            }
            (
                StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
                [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
                r.body,
            )
                .into_response()
        }
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

async fn handle_put_xkeen_proxy(
    State(st): State<AppState>,
    Path(name): Path<String>,
    Json(payload): Json<Value>,
) -> Response {
    let ep = format!("/proxies/{}", urlencoding::encode(&name));
    match st.mihomo.request(Method::PUT, &ep, Some(payload.clone()), 5000).await {
        Ok(r) => {
            // Sync MATCH rule ONLY on explicit GLOBAL change by the user (instead of a 2s polling loop!)
            if name.eq_ignore_ascii_case("GLOBAL") && (r.status == 200 || r.status == 204) {
                if let Some(target) = payload.get("name").and_then(|n| n.as_str()) {
                    if let Ok(yaml_text) = read_active_yaml(&st.cfg) {
                        let new_yaml = set_match_target(&yaml_text, target);
                        let _ = fs::write(st.cfg.active_config_path(), new_yaml);
                    }
                }
            }
            (
                StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
                [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
                if r.body.is_empty() {
                    r#"{"success":true}"#.to_string()
                } else {
                    r.body
                },
            )
                .into_response()
        }
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

async fn handle_get_xkeen_providers(State(st): State<AppState>) -> Response {
    match st.mihomo.get_providers().await {
        Ok(r) => (
            StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            r.body,
        )
            .into_response(),
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

async fn handle_xkeen_provider_healthcheck(
    State(st): State<AppState>,
    Path(name): Path<String>,
) -> Response {
    let ep = format!("/providers/proxies/{}/healthcheck", urlencoding::encode(&name));
    match st.mihomo.request(Method::GET, &ep, None, 25000).await {
        Ok(r) => (
            StatusCode::from_u16(r.status).unwrap_or(StatusCode::OK),
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            if r.body.is_empty() {
                r#"{"success":true}"#.to_string()
            } else {
                r.body
            },
        )
            .into_response(),
        Err(e) => json_err(StatusCode::BAD_GATEWAY, e),
    }
}

// === Leak Domains & Tor ===

async fn handle_get_data(State(st): State<AppState>) -> Response {
    let mut domains = Vec::new();
    if let Ok(text) = fs::read_to_string(&st.cfg.log_ru_path) {
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some(rest) = t.strip_prefix('[') {
                if let Some((ts, after_ts)) = rest.split_once("] ВНИМАНИЕ: Домен ") {
                    if let Some((dom, after_dom)) = after_ts.split_once(" пошел через VPN! Цепочка: ") {
                        if let Some((chain, rule)) = after_dom.split_once(" | Правило: ") {
                            domains.push(json!({
                                "timestamp": ts,
                                "domain": dom,
                                "chain": chain,
                                "rule": rule
                            }));
                        }
                    }
                }
            }
        }
    }

    let yaml_text = read_active_yaml(&st.cfg).unwrap_or_default();
    let mut groups = get_global_groups_from_config(&yaml_text);
    for g in get_all_groups_from_config(&yaml_text) {
        if !groups.contains(&g) {
            groups.push(g);
        }
    }
    if groups.is_empty() {
        groups = vec![
            "🚀Auto-Best".to_string(),
            "⚙️Manual 1".to_string(),
            "⚙️Manual 2".to_string(),
            "⚙️Manual 3".to_string(),
            "DIRECT".to_string(),
            "REJECT".to_string(),
        ];
    }
    Json(json!({ "domains": domains, "groups": groups })).into_response()
}

#[derive(Deserialize)]
struct ApplyItem {
    domain: String,
    group: String,
}

#[derive(Deserialize)]
struct ApplyPayload {
    assignments: Vec<ApplyItem>,
}

async fn handle_apply(
    State(st): State<AppState>,
    Json(payload): Json<ApplyPayload>,
) -> Response {
    if payload.assignments.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Нет выбранных доменов");
    }
    let rules_dir = st.cfg.rules_dir();
    let _ = fs::create_dir_all(&rules_dir);

    let mut applied_domains = HashSet::new();
    let mut keys_groups: Vec<(String, String)> = Vec::new();

    for item in &payload.assignments {
        let dom = item.domain.trim().to_lowercase();
        let grp = item.group.trim().to_string();
        applied_domains.insert(dom.clone());
        let key = get_group_name_key(&grp);
        if !keys_groups.iter().any(|(k, _)| k == &key) {
            keys_groups.push((key.clone(), grp));
        }

        let rule_str = parse_domain_or_ip(&dom);
        if let Ok(entries) = fs::read_dir(&rules_dir) {
            for ent in entries.flatten() {
                let fname = ent.file_name().to_string_lossy().to_string();
                if fname.starts_with("custom_") && fname.ends_with(".yaml") {
                    if let Ok(txt) = fs::read_to_string(ent.path()) {
                        let filtered: Vec<String> = txt
                            .lines()
                            .filter(|l| {
                                let t = l.trim();
                                !t.starts_with('-') || !t.to_lowercase().contains(&dom)
                            })
                            .map(|s| s.to_string())
                            .collect();
                        let _ = fs::write(ent.path(), filtered.join("\n") + "\n");
                    }
                }
            }
        }

        let target_path = rules_dir.join(format!("{}.yaml", key));
        let mut lines: Vec<String> = fs::read_to_string(&target_path)
            .unwrap_or_else(|_| "payload:\n".to_string())
            .lines()
            .map(|s| s.to_string())
            .collect();
        let rule_line = format!("  - {}", rule_str);
        if !lines.iter().any(|l| l.trim() == rule_line.trim()) {
            lines.push(rule_line);
            let _ = fs::write(&target_path, lines.join("\n") + "\n");
        }
    }

    if let Ok(yaml) = read_active_yaml(&st.cfg) {
        let (new_yaml, changed) = ensure_custom_rule_providers_in_config(&yaml, &keys_groups);
        if changed {
            let _ = fs::write(st.cfg.active_config_path(), new_yaml);
        }
    }

    if let Ok(log_txt) = fs::read_to_string(&st.cfg.log_ru_path) {
        let kept: Vec<&str> = log_txt
            .lines()
            .filter(|l| !applied_domains.iter().any(|d| l.to_lowercase().contains(d)))
            .collect();
        let _ = fs::write(&st.cfg.log_ru_path, kept.join("\n") + "\n");
    }

    let _ = st.mihomo.reload_config().await;
    Json(json!({ "success": true, "message": "Правила применены, Mihomo перезагружен!" }))
        .into_response()
}

async fn handle_get_tor_bridges(State(st): State<AppState>) -> Response {
    if let Ok(txt) = fs::read_to_string(&st.cfg.tor_bridges_path) {
        if let Ok(v) = serde_json::from_str::<Value>(&txt) {
            return Json(json!({
                "success": true,
                "lastUpdated": v.get("lastUpdated"),
                "bridges": v.get("bridges")
            }))
            .into_response();
        }
    }
    Json(json!({ "success": false, "error": "Файл мостов ещё не создан" })).into_response()
}

async fn handle_update_tor_bridges(State(st): State<AppState>) -> Response {
    match st.updater.update_tor_bridges().await {
        Ok(v) => Json(json!({
            "success": true,
            "lastUpdated": v.get("lastUpdated"),
            "bridges": v.get("bridges")
        }))
        .into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// === Proxies / Providers / Subs ===

#[derive(Deserialize)]
struct ImportProxiesPayload {
    links: Vec<String>,
    #[serde(default)]
    groups: Vec<String>,
}

async fn handle_import_proxies(
    State(st): State<AppState>,
    Json(payload): Json<ImportProxiesPayload>,
) -> Response {
    if payload.links.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Нет ссылок для импорта");
    }
    let mut nodes = Vec::new();
    for l in &payload.links {
        let t = l.trim();
        if t.starts_with('{') || t.starts_with('[') {
            nodes.extend(parse_v2ray_or_singbox_json(t));
        } else if let Some(n) = parse_proxy_uri(t) {
            nodes.push(n);
        }
    }
    if nodes.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Ни одна ссылка не была распознана");
    }
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let mut lines: Vec<String> = yaml.lines().map(|l| l.to_string()).collect();
    for node in &nodes {
        let p_yaml = serialize_proxy_to_yaml(node);
        inject_proxy_into_config(&mut lines, &p_yaml);
        for grp in &payload.groups {
            inject_proxy_into_group(&mut lines, grp, &node.name);
        }
    }
    let new_yaml = lines.join("\n");
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true, "imported": nodes.len() })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct DecodePayload {
    url: String,
}

async fn handle_decode_happ(
    State(st): State<AppState>,
    Json(payload): Json<DecodePayload>,
) -> Response {
    let clean = payload.url.trim();
    if !clean.starts_with("happ://")
        && !clean.starts_with("v2raytun://")
        && !clean.starts_with("incy://crypt1/")
    {
        return json_err(
            StatusCode::BAD_REQUEST,
            "Укажите ссылку happ://, v2raytun:// или incy://crypt1/",
        );
    }

    if clean.starts_with("incy://crypt1/") {
        let Some(dec) = decrypt_incy_link(clean) else {
            return Json(json!({ "success": false, "message": "Не удалось расшифровать ссылку INCY" }))
                .into_response();
        };
        let target_url = dec.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let prov_name = dec.get("n").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let mut decoded_text = String::new();
        let mut links = Vec::new();
        if !target_url.is_empty() {
            if let Ok(resp) = st
                .mihomo
                .shared_http()
                .get(&target_url)
                .timeout(Duration::from_secs(10))
                .send()
                .await
            {
                if let Ok(txt) = resp.text().await {
                    decoded_text = txt.clone();
                    let raw = if !txt.contains("://") && txt.trim().len() > 20 {
                        crate::yaml_utils::decode_b64_flexible(txt.trim())
                            .and_then(|b| String::from_utf8(b).ok())
                            .unwrap_or(txt)
                    } else {
                        txt
                    };
                    links = raw
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| l.contains("://"))
                        .collect();
                }
            }
        }
        let count = if links.is_empty() { 1 } else { links.len() };
        return Json(json!({
            "success": true,
            "providerName": prov_name,
            "url": target_url,
            "text": if decoded_text.is_empty() { target_url.clone() } else { decoded_text },
            "links": if links.is_empty() { vec![target_url] } else { links },
            "count": count
        }))
        .into_response();
    }

    let target = format!("https://happy-decoder.cc/p/txt/{}", clean);
    match st
        .mihomo
        .shared_http()
        .get(&target)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    {
        Ok(resp) => {
            let text = resp.text().await.unwrap_or_default();
            let links: Vec<String> = text
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| l.contains("://"))
                .collect();
            let count = links.len();
            Json(json!({ "success": true, "text": text, "links": links, "count": count }))
                .into_response()
        }
        Err(e) => Json(json!({ "success": false, "message": format!("Ошибка расшифровки: {}", e) }))
            .into_response(),
    }
}

async fn handle_get_providers(State(st): State<AppState>) -> Response {
    let yaml_text = read_active_yaml(&st.cfg).unwrap_or_default();
    let providers = get_proxy_providers_from_config(&yaml_text);

    let mut mihomo_provs = HashMap::new();
    if let Ok(r) = st.mihomo.get_providers().await {
        if r.status == 200 {
            if let Ok(v) = serde_json::from_str::<Value>(&r.body) {
                if let Some(obj) = v.get("providers").and_then(|p| p.as_object()) {
                    for (k, val) in obj {
                        mihomo_provs.insert(k.clone(), val.clone());
                    }
                }
            }
        }
    }

    let mut list = Vec::with_capacity(providers.len());
    for p in providers {
        let m = mihomo_provs.get(&p.name);
        let updated_at = m
            .and_then(|x| x.get("updatedAt"))
            .and_then(|x| x.as_str())
            .map(|s| s.to_string());
        let count = m
            .and_then(|x| x.get("proxies"))
            .and_then(|x| x.as_array())
            .map(|a| a.len());

        let mut val = serde_json::to_value(&p).unwrap_or_default();
        if let Some(obj) = val.as_object_mut() {
            obj.insert("updatedAt".to_string(), json!(updated_at));
            if let Some(c) = count {
                obj.insert("count".to_string(), json!(c));
            }
        }
        list.push(val);
    }

    let groups = get_global_groups_from_config(&yaml_text);
    Json(json!({ "success": true, "list": list, "groups": groups })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddProviderPayload {
    name: String,
    url: String,
    interval: Option<u32>,
    #[serde(default)]
    groups: Vec<String>,
    #[serde(flatten)]
    opts: ProviderOptions,
}

async fn handle_add_provider(
    State(st): State<AppState>,
    Json(payload): Json<AddProviderPayload>,
) -> Response {
    if payload.name.trim().is_empty() || payload.url.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Укажите название и URL подписки");
    }
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let norm_url = normalize_subscription_url(&payload.url, st.cfg.port);
    let interval = payload.interval.filter(|&i| i > 0).unwrap_or(3600);
    let updated = add_provider_to_config(&yaml, payload.name.trim(), &norm_url, interval, &payload.opts);
    let mut lines: Vec<String> = updated.lines().map(|l| l.to_string()).collect();
    for grp in &payload.groups {
        add_use_to_group_in_lines(&mut lines, grp, payload.name.trim());
    }
    let final_yaml = lines.join("\n");
    match save_with_backup_and_reload(&st.cfg, &final_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditProviderPayload {
    name: String,
    old_name: Option<String>,
    url: String,
    interval: Option<u32>,
    #[serde(flatten)]
    opts: ProviderOptions,
}

async fn handle_edit_provider(
    State(st): State<AppState>,
    Json(payload): Json<EditProviderPayload>,
) -> Response {
    let target = payload
        .old_name
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&payload.name);
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let norm_url = normalize_subscription_url(&payload.url, st.cfg.port);
    let interval = payload.interval.filter(|&i| i > 0).unwrap_or(3600);
    let new_yaml = update_provider_in_config(&yaml, target, &norm_url, interval, &payload.opts);
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct NamePayload {
    name: String,
}

async fn handle_delete_provider(
    State(st): State<AppState>,
    Json(payload): Json<NamePayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let new_yaml = purge_provider_from_config(&yaml, &payload.name);
    let prov_dir = st.cfg.proxy_providers_dir();
    let safe = sanitize_slug(&payload.name);
    if let Ok(entries) = fs::read_dir(&prov_dir) {
        for ent in entries.flatten() {
            let fname = ent.file_name().to_string_lossy().to_lowercase();
            if fname.contains(&safe) || fname.starts_with(&payload.name.to_lowercase()) {
                let _ = fs::remove_file(ent.path());
            }
        }
    }
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct ReorderPayload {
    order: Vec<String>,
}

async fn handle_reorder_providers(
    State(st): State<AppState>,
    Json(payload): Json<ReorderPayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let new_yaml = reorder_providers_in_config(&yaml, &payload.order);
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbePayload {
    url: String,
    hwid: Option<String>,
    user_agent: Option<String>,
    device_os: Option<String>,
    ver_os: Option<String>,
    device_model: Option<String>,
}

async fn handle_probe_provider(
    State(st): State<AppState>,
    Json(payload): Json<ProbePayload>,
) -> Response {
    if payload.url.trim().is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "URL подписки не указан");
    }
    let target_url = if payload.url.starts_with("incy://crypt1/") {
        decrypt_incy_link(&payload.url)
            .and_then(|v| v.get("url").and_then(|u| u.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| payload.url.clone())
    } else if payload.url.starts_with("happ://") || payload.url.starts_with("v2raytun://") {
        format!("https://happy-decoder.cc/p/txt/{}", payload.url.trim())
    } else {
        normalize_subscription_url(&payload.url, st.cfg.port)
    };

    let ua = payload
        .user_agent
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Happ/1.2.0 (Linux; Android 14; SM-S928B)".to_string());
    let model = payload
        .device_model
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Samsung Galaxy S24 Ultra".to_string());

    let mut req = st
        .mihomo
        .shared_http()
        .get(&target_url)
        .timeout(Duration::from_secs(10))
        .header("User-Agent", ua)
        .header("Accept", "*/*")
        .header("x-device-os", payload.device_os.as_deref().unwrap_or("Android"))
        .header("x-ver-os", payload.ver_os.as_deref().unwrap_or("14"))
        .header("x-device-model", &model)
        .header("Device-Name", &model);

    if let Some(hw) = payload.hwid.filter(|s| !s.is_empty()) {
        req = req.header("x-hwid", hw);
    }

    match req.send().await {
        Ok(resp) => {
            let status_code = resp.status().as_u16();
            let final_url = resp.url().to_string();
            let headers = resp.headers().clone();
            let get_hdr = |name: &str| -> String {
                headers
                    .get(name)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string()
            };
            let decode_b64_prefixed = |raw: String| -> String {
                if let Some(b64) = raw.strip_prefix("base64:") {
                    crate::yaml_utils::decode_b64_flexible(b64)
                        .and_then(|b| String::from_utf8(b).ok())
                        .unwrap_or(raw)
                } else {
                    raw
                }
            };
            let profile_title = decode_b64_prefixed(get_hdr("profile-title"));
            let announce = decode_b64_prefixed(get_hdr("announce"));
            let raw_ui = get_hdr("subscription-userinfo");
            let user_info = if raw_ui.is_empty() {
                Value::Null
            } else {
                let mut m = serde_json::Map::new();
                for p in raw_ui.split(';') {
                    if let Some((k, v)) = p.trim().split_once('=') {
                        if let Ok(n) = v.trim().parse::<u64>() {
                            m.insert(k.trim().to_string(), json!(n));
                        } else {
                            m.insert(k.trim().to_string(), json!(v.trim()));
                        }
                    }
                }
                Value::Object(m)
            };

            Json(json!({
                "success": true,
                "statusCode": status_code,
                "profileTitle": profile_title,
                "userInfo": user_info,
                "hwidActive": get_hdr("x-hwid-active") == "true",
                "hwidMaxReached": !get_hdr("x-hwid-max-devices-reached").is_empty(),
                "hwidNotSupported": !get_hdr("x-hwid-not-supported").is_empty(),
                "updateInterval": headers.get("profile-update-interval").and_then(|v| v.to_str().ok()),
                "deviceError": headers.get("x-device-error").or_else(|| headers.get("x-hwid-error")).and_then(|v| v.to_str().ok()),
                "announce": announce,
                "finalUrl": final_url
            }))
            .into_response()
        }
        Err(e) => Json(json!({ "success": false, "message": e.to_string() })).into_response(),
    }
}

async fn handle_update_provider(
    State(st): State<AppState>,
    Json(payload): Json<NamePayload>,
) -> Response {
    let ep = format!("/providers/proxies/{}", urlencoding::encode(&payload.name));
    match st.mihomo.request(Method::PUT, &ep, None, 5000).await {
        Ok(r) if r.status == 200 || r.status == 204 => {
            let hc = format!("/providers/proxies/{}/healthcheck", urlencoding::encode(&payload.name));
            let _ = st.mihomo.request(Method::GET, &hc, None, 15000).await;
            Json(json!({ "success": true })).into_response()
        }
        _ => {
            // Manual download & YAML conversion fallback
            if let Ok(yaml) = read_active_yaml(&st.cfg) {
                let provs = get_proxy_providers_from_config(&yaml);
                if let Some(prov) = provs.into_iter().find(|p| p.name == payload.name) {
                    if let Ok(resp) = st
                        .mihomo
                        .shared_http()
                        .get(&prov.url)
                        .timeout(Duration::from_secs(12))
                        .send()
                        .await
                    {
                        if let Ok(raw) = resp.text().await {
                            let target_path = if prov.path.starts_with('/') {
                                PathBuf::from(&prov.path)
                            } else {
                                st.cfg
                                    .active_config_path()
                                    .parent()
                                    .unwrap_or(&st.cfg.data_dir)
                                    .join(&prov.path)
                            };
                            if let Some(parent) = target_path.parent() {
                                let _ = fs::create_dir_all(parent);
                            }
                            let text_to_parse = if !raw.contains("proxies:") && !raw.contains("://") {
                                crate::yaml_utils::decode_b64_flexible(raw.trim())
                                    .and_then(|b| String::from_utf8(b).ok())
                                    .unwrap_or_else(|| raw.clone())
                            } else {
                                raw.clone()
                            };
                            let json_nodes = parse_v2ray_or_singbox_json(&text_to_parse);
                            if !json_nodes.is_empty() {
                                let mut out = "proxies:\n".to_string();
                                for n in &json_nodes {
                                    out.push_str(&serialize_proxy_to_yaml(n));
                                    out.push('\n');
                                }
                                let _ = fs::write(&target_path, out);
                            } else {
                                let uri_nodes: Vec<_> = text_to_parse
                                    .lines()
                                    .filter_map(parse_proxy_uri)
                                    .collect();
                                if !uri_nodes.is_empty() {
                                    let mut out = "proxies:\n".to_string();
                                    for n in &uri_nodes {
                                        out.push_str(&serialize_proxy_to_yaml(n));
                                        out.push('\n');
                                    }
                                    let _ = fs::write(&target_path, out);
                                } else {
                                    let _ = fs::write(&target_path, raw);
                                }
                            }
                            let _ = st.mihomo.reload_config().await;
                            return Json(json!({ "success": true, "message": format!("Подписка {} обновлена", payload.name) })).into_response();
                        }
                    }
                }
            }
            json_err(StatusCode::INTERNAL_SERVER_ERROR, "Не удалось обновить подписку")
        }
    }
}

async fn handle_get_proxies(State(st): State<AppState>) -> Response {
    let Ok(pr) = st.mihomo.get_proxies().await else {
        return json_err(StatusCode::BAD_GATEWAY, "Mihomo API недоступен");
    };
    let Ok(v) = serde_json::from_str::<Value>(&pr.body) else {
        return json_err(StatusCode::BAD_GATEWAY, "Некорректный ответ Mihomo /proxies");
    };
    let proxies_obj = v.get("proxies").and_then(|p| p.as_object());

    let mut list = Vec::new();
    let mut seen = HashSet::new();

    if let Some(p_map) = proxies_obj {
        let direct_hist = p_map
            .get("DIRECT")
            .and_then(|d| d.get("history"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        list.push(json!({
            "name": "DIRECT",
            "type": "Direct",
            "server": "Провайдер интернета (Direct)",
            "history": direct_hist
        }));
        seen.insert("DIRECT".to_string());

        for s_name in [
            "⚡ ByeDPI 1 (ТВ)",
            "⚡ ByeDPI 2 (Смартфон/ПК)",
            "⚡ NFQWS 1 (ТВ)",
            "⚡ NFQWS 2 (Смартфон/ПК)",
        ] {
            if let Some(obj) = p_map.get(s_name) {
                seen.insert(s_name.to_string());
                list.push(json!({
                    "name": s_name,
                    "type": obj.get("type").and_then(|t| t.as_str()).unwrap_or("Socks5"),
                    "server": "Локальный сервис (ByeDPI)",
                    "history": obj.get("history").cloned().unwrap_or_else(|| json!([]))
                }));
            }
        }
    }

    if let Ok(prov_res) = st.mihomo.get_providers().await {
        if let Ok(pv) = serde_json::from_str::<Value>(&prov_res.body) {
            if let Some(provs) = pv.get("providers").and_then(|p| p.as_object()) {
                for (_, p_obj) in provs {
                    if let Some(arr) = p_obj.get("proxies").and_then(|a| a.as_array()) {
                        for px in arr {
                            let name = px.get("name").and_then(|n| n.as_str()).unwrap_or("");
                            if !name.is_empty() && seen.insert(name.to_string()) {
                                list.push(json!({
                                    "name": name,
                                    "type": px.get("type").and_then(|t| t.as_str()).unwrap_or("Proxy"),
                                    "server": px.get("server").and_then(|s| s.as_str()).unwrap_or("Подписочный узел"),
                                    "history": px.get("history").cloned().unwrap_or_else(|| json!([]))
                                }));
                            }
                        }
                    }
                }
            }
        }
    }

    Json(json!({ "success": true, "list": list })).into_response()
}

async fn handle_ping_proxy(
    State(st): State<AppState>,
    Json(payload): Json<NamePayload>,
) -> Response {
    if payload.name == "REJECT" {
        return Json(json!({ "success": true, "delay": 0 })).into_response();
    }
    let url_q = urlencoding::encode("http://www.gstatic.com/generate_204");
    let ep = format!(
        "/proxies/{}/delay?url={}&timeout=2500",
        urlencoding::encode(&payload.name),
        url_q
    );
    if let Ok(r) = st.mihomo.request(Method::GET, &ep, None, 4000).await {
        if r.status == 200 {
            if let Ok(v) = serde_json::from_str::<Value>(&r.body) {
                let delay = v.get("delay").and_then(|d| d.as_u64()).unwrap_or(0);
                if delay > 0 {
                    st.ping_cache
                        .lock()
                        .unwrap()
                        .insert(payload.name.clone(), (delay, std::time::Instant::now()));
                }
                return Json(json!({ "success": true, "delay": delay })).into_response();
            }
        }
    }
    Json(json!({ "success": true, "delay": 0 })).into_response()
}

#[derive(Deserialize)]
struct SubCleanerQuery {
    url: Option<String>,
}

async fn handle_sub_cleaner(
    State(st): State<AppState>,
    Query(q): Query<SubCleanerQuery>,
) -> Response {
    let Some(target) = q.url else {
        return (StatusCode::BAD_REQUEST, "Missing url parameter").into_response();
    };
    let Ok(resp) = st
        .mihomo
        .shared_http()
        .get(&target)
        .timeout(Duration::from_secs(10))
        .send()
        .await
    else {
        return (StatusCode::BAD_GATEWAY, "Fetch failed").into_response();
    };
    let raw = resp.text().await.unwrap_or_default();
    let decoded = if !raw.contains("://") && raw.trim().len() > 50 {
        crate::yaml_utils::decode_b64_flexible(raw.trim())
            .and_then(|b| String::from_utf8(b).ok())
            .unwrap_or(raw)
    } else {
        raw
    };
    let valid: Vec<String> = decoded
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| {
            (l.starts_with("vless://")
                || l.starts_with("trojan://")
                || l.starts_with("vmess://")
                || l.starts_with("ss://"))
                && !l.contains(".workers.dev")
                && !l.contains(".pages.dev")
        })
        .take(60)
        .collect();
    let b64 = B64.encode(valid.join("\n").as_bytes());
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], b64).into_response()
}

#[derive(Deserialize)]
struct SubExportQuery {
    name: Option<String>,
    format: Option<String>,
}

async fn handle_export_sub_path(
    State(st): State<AppState>,
    Path(filename): Path<String>,
) -> Response {
    let (name, format) = match filename.rsplit_once('.') {
        Some((n, ext)) => (
            n.to_string(),
            if ext == "txt" || ext == "b64" { "b64" } else { "yaml" }.to_string(),
        ),
        None => (filename, "yaml".to_string()),
    };
    export_subscription_response(&st.cfg, &name, &format)
}

async fn handle_export_sub_query(
    State(st): State<AppState>,
    Query(q): Query<SubExportQuery>,
) -> Response {
    export_subscription_response(
        &st.cfg,
        q.name.as_deref().unwrap_or("all"),
        q.format.as_deref().unwrap_or("yaml"),
    )
}

fn export_subscription_response(cfg: &AppConfig, name: &str, format: &str) -> Response {
    let yaml = read_active_yaml(cfg).unwrap_or_default();
    let providers = get_proxy_providers_from_config(&yaml);
    let mut collected = Vec::new();
    let base_dir = cfg
        .active_config_path()
        .parent()
        .unwrap_or(&cfg.data_dir)
        .to_path_buf();

    let targets: Vec<_> = if name == "all" {
        providers
    } else {
        providers
            .into_iter()
            .filter(|p| p.name.eq_ignore_ascii_case(name))
            .collect()
    };

    for p in targets {
        let p_path = if p.path.starts_with('/') {
            PathBuf::from(&p.path)
        } else {
            base_dir.join(&p.path)
        };
        if let Ok(content) = fs::read_to_string(&p_path) {
            collected.extend(extract_proxies_from_yaml(&content));
        }
    }

    collected.retain(|p| {
        p.server != "127.0.0.1"
            && p.server != "localhost"
            && !p.name.contains("ByeDPI")
            && !p.name.contains("NFQWS")
    });

    if format == "b64" || format == "txt" {
        let uris: Vec<String> = collected
            .iter()
            .map(serialize_proxy_to_uri)
            .filter(|u| !u.is_empty())
            .collect();
        let b64 = B64.encode(uris.join("\n").as_bytes());
        return (StatusCode::OK, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], b64)
            .into_response();
    }

    let mut out = "port: 7890\nsocks-port: 7891\nmixed-port: 7890\nmode: rule\nlog-level: info\nipv6: false\n\nproxies:\n".to_string();
    let mut names = Vec::new();
    for p in &collected {
        out.push_str(&serialize_proxy_to_yaml(p));
        out.push('\n');
        names.push(p.name.clone());
    }
    out.push_str("\nproxy-groups:\n  - name: 🚀 Auto-Best\n    type: fallback\n    url: http://www.gstatic.com/generate_204\n    interval: 300\n    proxies:\n");
    for n in &names {
        out.push_str(&format!("      - \"{}\"\n", n));
    }
    out.push_str("  - name: ⚙️ PROXY\n    type: select\n    proxies:\n      - 🚀 Auto-Best\n");
    for n in &names {
        out.push_str(&format!("      - \"{}\"\n", n));
    }
    out.push_str("      - DIRECT\n\nrules:\n  - MATCH,⚙️ PROXY\n");
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/yaml; charset=utf-8")], out).into_response()
}

// === Clients ===

async fn handle_get_clients(State(st): State<AppState>) -> Response {
    let clients = st.clients.get_clients_list().await;
    let yaml = read_active_yaml(&st.cfg).unwrap_or_default();
    let mut groups = get_global_groups_from_config(&yaml);
    if groups.is_empty() {
        groups = vec![
            "🚀Auto-Best".to_string(),
            "⚙️Manual 1".to_string(),
            "⚙️Manual 2".to_string(),
            "⚙️Manual 3".to_string(),
            "DIRECT".to_string(),
        ];
    }
    Json(json!({ "success": true, "clients": clients, "groups": groups })).into_response()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToggleClientPayload {
    ip: String,
    vpn_enabled: bool,
}

async fn handle_toggle_client(
    State(st): State<AppState>,
    Json(p): Json<ToggleClientPayload>,
) -> Response {
    match st.clients.toggle_client_vpn(&p.ip, p.vpn_enabled).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct RenameClientPayload {
    ip: String,
    name: String,
}

async fn handle_rename_client(
    State(st): State<AppState>,
    Json(p): Json<RenameClientPayload>,
) -> Response {
    match st.clients.rename_client(&p.ip, &p.name).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct GroupClientPayload {
    ip: String,
    group: String,
}

async fn handle_set_client_group(
    State(st): State<AppState>,
    Json(p): Json<GroupClientPayload>,
) -> Response {
    match st.clients.set_client_group(&p.ip, &p.group).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct ZapretClientPayload {
    ip: String,
    mode: String,
}

async fn handle_set_client_zapret(
    State(st): State<AppState>,
    Json(p): Json<ZapretClientPayload>,
) -> Response {
    match st.clients.set_client_zapret(&p.ip, &p.mode).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

// === DNS, Config & Rules ===

async fn handle_get_dns(State(st): State<AppState>) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let dns = parse_dns_config(&yaml);
    Json(json!({ "success": true, "dns": dns })).into_response()
}

async fn handle_save_dns(
    State(st): State<AppState>,
    Json(payload): Json<DnsConfig>,
) -> Response {
    if payload.nameserver.is_empty() {
        return json_err(StatusCode::BAD_REQUEST, "Укажите хотя бы один основной DNS сервер");
    }
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let new_yaml = replace_dns_section_in_yaml(&yaml, &payload);
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({
            "success": true,
            "message": "Настройки DNS сохранены (с защитой default-nameserver и fake-ip-filter) и применены в Mihomo!"
        }))
        .into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, format!("Ошибка сохранения DNS: {}", e)),
    }
}

async fn handle_config_files(State(st): State<AppState>) -> Response {
    let mut files = vec![
        json!({ "id": "config", "name": "config.yaml (Основной конфиг)", "path": st.cfg.active_config_path().to_string_lossy() }),
        json!({ "id": "clients_rules", "name": "clients_rules.yaml (Правила клиентов)", "path": st.cfg.clients_rules_path.to_string_lossy() }),
    ];
    let prov_dir = st.cfg.proxy_providers_dir();
    if let Ok(entries) = fs::read_dir(&prov_dir) {
        for ent in entries.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            if fname.ends_with(".yaml") || fname.ends_with(".yml") {
                files.push(json!({
                    "id": format!("provider:{}", fname),
                    "name": format!("proxy_providers/{}", fname),
                    "path": ent.path().to_string_lossy()
                }));
            }
        }
    }
    Json(json!({ "success": true, "files": files })).into_response()
}

#[derive(Deserialize)]
struct ConfigQuery {
    file: Option<String>,
    routing: Option<String>,
}

fn resolve_config_file_by_id(cfg: &AppConfig, file_id: &str) -> Option<PathBuf> {
    if file_id == "config" {
        return Some(cfg.active_config_path());
    }
    if file_id == "clients_rules" {
        return Some(cfg.clients_rules_path.clone());
    }
    if let Some(pname) = file_id.strip_prefix("provider:") {
        if !pname.contains("..") && !pname.contains('/') && !pname.contains('\\') {
            return Some(cfg.proxy_providers_dir().join(pname));
        }
    }
    None
}

async fn handle_get_config(
    State(st): State<AppState>,
    Query(q): Query<ConfigQuery>,
) -> Response {
    let fid = q.file.as_deref().unwrap_or("config");
    if fid == "config_compiled" {
        let Ok(yaml) = read_active_yaml(&st.cfg) else {
            return (StatusCode::NOT_FOUND, "config.yaml не найден").into_response();
        };
        let out = if q.routing.as_deref() == Some("false") {
            strip_routing_rules(&yaml)
        } else {
            strip_local_rules(&yaml)
        };
        return (StatusCode::OK, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], out)
            .into_response();
    }
    let Some(path) = resolve_config_file_by_id(&st.cfg, fid) else {
        return (StatusCode::BAD_REQUEST, "Недопустимый файл конфигурации").into_response();
    };
    match fs::read_to_string(&path) {
        Ok(t) => (StatusCode::OK, [(header::CONTENT_TYPE, "text/plain; charset=utf-8")], t)
            .into_response(),
        Err(_) => (StatusCode::NOT_FOUND, "Файл не найден").into_response(),
    }
}

async fn handle_config_full(State(st): State<AppState>) -> Response {
    let yaml = read_active_yaml(&st.cfg).unwrap_or_default();
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/yaml; charset=utf-8")],
        strip_local_rules(&yaml),
    )
        .into_response()
}

async fn handle_config_lite(State(st): State<AppState>) -> Response {
    let yaml = read_active_yaml(&st.cfg).unwrap_or_default();
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/yaml; charset=utf-8")],
        strip_routing_rules(&yaml),
    )
        .into_response()
}

async fn handle_export_rules_yaml(State(st): State<AppState>) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return (StatusCode::NOT_FOUND, "config.yaml не найден").into_response();
    };
    let out = extract_outbound_rules(&yaml);
    (StatusCode::OK, [(header::CONTENT_TYPE, "text/yaml; charset=utf-8")], out).into_response()
}

async fn handle_save_config(
    State(st): State<AppState>,
    Query(q): Query<ConfigQuery>,
    body: String,
) -> Response {
    let fid = q.file.as_deref().unwrap_or("config");
    let Some(path) = resolve_config_file_by_id(&st.cfg, fid) else {
        return json_err(StatusCode::BAD_REQUEST, "Недопустимый файл конфигурации");
    };
    if let Err(e) = fs::write(&path, &body) {
        return json_err(StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    }
    if fid == "clients_rules" {
        let _ = st.clients.sync_clients_rules_to_config();
    }
    let _ = st.mihomo.reload_config().await;
    Json(json!({ "success": true })).into_response()
}

async fn handle_routing_groups(State(st): State<AppState>) -> Response {
    let yaml = read_active_yaml(&st.cfg).unwrap_or_default();
    let mut targets = vec!["DIRECT".to_string(), "REJECT".to_string()];
    for g in get_all_groups_from_config(&yaml) {
        if !targets.contains(&g) {
            targets.push(g);
        }
    }
    Json(json!({ "success": true, "targets": targets })).into_response()
}

async fn handle_get_dynamic_rules(State(st): State<AppState>) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let rules = parse_all_rules(&yaml);
    Json(json!({ "success": true, "rules": rules })).into_response()
}

#[derive(Deserialize)]
struct AddRulePayload {
    #[serde(rename = "type")]
    rule_type: String,
    value: String,
    target: String,
}

async fn handle_add_dynamic_rule(
    State(st): State<AppState>,
    Json(p): Json<AddRulePayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let mut val = p.value.trim().to_string();
    let mut no_resolve = false;
    if p.rule_type == "IP-CIDR" {
        no_resolve = true;
        if !val.contains('/') {
            if val.parse::<std::net::Ipv4Addr>().is_ok() {
                val.push_str("/32");
            } else {
                return json_err(StatusCode::BAD_REQUEST, "Некорректный IPv4");
            }
        }
    } else if p.rule_type == "IP-CIDR6" {
        no_resolve = true;
        if !val.contains('/') {
            val.push_str("/128");
        }
    }
    let mut dyn_rules = parse_dynamic_rules(&yaml);
    if dyn_rules.iter().any(|r| {
        r.rule_type == p.rule_type
            && r.value.eq_ignore_ascii_case(&val)
            && r.target == p.target
    }) {
        return json_err(StatusCode::BAD_REQUEST, "Такое правило уже существует");
    }
    dyn_rules.push(DynamicRule {
        rule_type: p.rule_type,
        value: val,
        target: p.target,
        no_resolve,
    });
    let new_yaml = update_dynamic_rules_in_yaml(&yaml, &dyn_rules);
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
struct DeleteRulePayload {
    #[serde(rename = "type")]
    rule_type: String,
    value: String,
    target: String,
}

async fn handle_delete_dynamic_rule(
    State(st): State<AppState>,
    Json(p): Json<DeleteRulePayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let dyn_rules = parse_dynamic_rules(&yaml);
    let orig = dyn_rules.len();
    let updated: Vec<_> = dyn_rules
        .into_iter()
        .filter(|r| !(r.rule_type == p.rule_type && r.value == p.value && r.target == p.target))
        .collect();
    if updated.len() == orig {
        return json_err(StatusCode::NOT_FOUND, "Правило не найдено");
    }
    let new_yaml = update_dynamic_rules_in_yaml(&yaml, &updated);
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UpdateRuleTargetPayload {
    line_index: usize,
    original_line: String,
    new_target: String,
}

async fn handle_update_dynamic_rule_target(
    State(st): State<AppState>,
    Json(p): Json<UpdateRuleTargetPayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let mut lines: Vec<String> = yaml.lines().map(|l| l.to_string()).collect();
    if p.line_index >= lines.len() || lines[p.line_index].trim() != p.original_line.trim() {
        return json_err(StatusCode::CONFLICT, "Конфигурация изменилась, обновите страницу");
    }
    lines[p.line_index] = modify_rule_line(&lines[p.line_index], &p.new_target);
    let new_yaml = lines.join("\n");
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReorderRuleRef {
    original_line: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReorderRulesPayload {
    from_line_index: usize,
    to_line_index: usize,
    position: Option<String>,
    from_rule: Option<ReorderRuleRef>,
    to_rule: Option<ReorderRuleRef>,
}

async fn handle_reorder_rules(
    State(st): State<AppState>,
    Json(p): Json<ReorderRulesPayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let mut lines: Vec<String> = yaml.lines().map(|l| l.to_string()).collect();
    let mut src = p.from_line_index;
    let mut dst = p.to_line_index;

    if let Some(ref fr) = p.from_rule {
        if let Some(ref orig) = fr.original_line {
            if lines.get(src).map(|l| l.trim()) != Some(orig.trim()) {
                if let Some(idx) = lines.iter().position(|l| l.trim() == orig.trim()) {
                    src = idx;
                }
            }
        }
    }
    if let Some(ref tr) = p.to_rule {
        if let Some(ref orig) = tr.original_line {
            if lines.get(dst).map(|l| l.trim()) != Some(orig.trim()) {
                if let Some(idx) = lines.iter().position(|l| l.trim() == orig.trim()) {
                    dst = idx;
                }
            }
        }
    }

    if src >= lines.len() || dst >= lines.len() {
        return json_err(StatusCode::BAD_REQUEST, "Некорректный индекс правила");
    }
    if src == dst {
        return Json(json!({ "success": true, "rules": parse_all_rules(&yaml) })).into_response();
    }

    let moved = lines.remove(src);
    let mut insert_idx = if src < dst { dst - 1 } else { dst };
    if p.position.as_deref() == Some("after") {
        insert_idx += 1;
    }
    lines.insert(insert_idx.min(lines.len()), moved);
    let new_yaml = lines.join("\n");
    match save_with_backup_and_reload(&st.cfg, &new_yaml, &st.mihomo).await {
        Ok(_) => Json(json!({ "success": true, "rules": parse_all_rules(&new_yaml) })).into_response(),
        Err(e) => json_err(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn handle_get_match_target(State(st): State<AppState>) -> Response {
    let yaml = read_active_yaml(&st.cfg).unwrap_or_default();
    let target = get_match_target(&yaml).unwrap_or_else(|| "DIRECT".to_string());
    let mut options: Vec<String> = get_global_groups_from_config(&yaml)
        .into_iter()
        .filter(|g| !g.is_empty() && g != "GLOBAL" && g != "MATCH")
        .collect();
    if options.is_empty() {
        options = vec![
            "🚀Auto-Best".to_string(),
            "⚙️Manual 1".to_string(),
            "⚙️Manual 2".to_string(),
            "⚙️Manual 3".to_string(),
        ];
    }
    for builtin in ["DIRECT", "REJECT"] {
        if !options.iter().any(|x| x == builtin) {
            options.push(builtin.to_string());
        }
    }
    Json(json!({ "success": true, "target": target, "options": options })).into_response()
}

#[derive(Deserialize)]
struct MatchTargetPayload {
    target: String,
}

async fn handle_set_match_target(
    State(st): State<AppState>,
    Json(p): Json<MatchTargetPayload>,
) -> Response {
    let Ok(yaml) = read_active_yaml(&st.cfg) else {
        return json_err(StatusCode::NOT_FOUND, "config.yaml не найден");
    };
    let new_yaml = set_match_target(&yaml, &p.target);
    let _ = fs::write(st.cfg.active_config_path(), &new_yaml);
    let _ = st
        .mihomo
        .request(Method::PUT, "/proxies/GLOBAL", Some(json!({ "name": p.target })), 3000)
        .await;
    let _ = st.mihomo.reload_config().await;
    Json(json!({ "success": true, "target": p.target })).into_response()
}

// === DPI Tuner (Заглушка) ===

async fn handle_dpi_status() -> Response {
    Json(status_stub()).into_response()
}

async fn handle_dpi_lock() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}

async fn handle_dpi_benchmark() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}

async fn handle_dpi_test_custom() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}

async fn handle_dpi_apply() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}

async fn handle_dpi_auto_heal_run() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}

async fn handle_dpi_auto_heal_settings() -> Response {
    (StatusCode::NOT_IMPLEMENTED, Json(action_stub())).into_response()
}
