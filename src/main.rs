#[cfg(all(target_os = "linux", target_env = "musl"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod clients;
mod config;
mod dns;
mod dpi;
mod logger;
mod mihomo;
mod routes;
mod system_stats;
mod telemetry_hub;
mod updater_bg;
mod yaml_utils;

use crate::clients::ClientsManager;
use crate::config::AppConfig;
use crate::logger::{init_global_logger, log_error, log_info};
use crate::mihomo::MihomoClient;
use crate::routes::{build_router, AppState};
use crate::system_stats::SystemMonitor;
use crate::telemetry_hub::TelemetryHub;
use crate::updater_bg::BackgroundUpdater;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Failed to initialize Tokio runtime");

    runtime.block_on(async_main());
}

async fn async_main() {
    let cfg = AppConfig::load();
    init_global_logger(&cfg.data_dir);
    log_info(format!(
        "Запуск Mihomo Controller Rust v{} (порт {}, конфиг {:?})",
        env!("CARGO_PKG_VERSION"),
        cfg.port,
        cfg.active_config_path()
    ));

    let mihomo = MihomoClient::new(cfg.clone());
    let sys = Arc::new(SystemMonitor::new(mihomo.shared_http().clone()));
    let clients = ClientsManager::new(cfg.clone(), mihomo.clone());
    let updater = BackgroundUpdater::new(cfg.clone(), mihomo.clone());
    let telemetry = TelemetryHub::new(mihomo.clone());

    let state = AppState {
        cfg: cfg.clone(),
        mihomo,
        sys,
        clients: Arc::clone(&clients),
        updater,
        telemetry,
        ping_cache: Arc::new(Mutex::new(HashMap::new())),
    };

    let app = build_router(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            log_error(format!("Ошибка привязки к {}: {}", addr, e));
            eprintln!("Bind error on {}: {}", addr, e);
            std::process::exit(1);
        }
    };

    log_info(format!("Веб-сервер слушает http://{}", addr));

    let clients_shutdown = Arc::clone(&clients);
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        shutdown_signal().await;
        log_info("Получен сигнал завершения. Сохраняем статистику трафика...");
        clients_shutdown.save_traffic_db_sync();
    });

    if let Err(e) = server.await {
        log_error(format!("Ошибка сервера: {}", e));
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
