use crate::models::ProcessLogEntry;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_PROCESS_LOGS: usize = 150;

static PROCESS_LOGS: OnceLock<Mutex<VecDeque<ProcessLogEntry>>> = OnceLock::new();
static NEXT_LOG_ID: OnceLock<Mutex<u64>> = OnceLock::new();

#[derive(Debug, Clone, Default)]
pub struct RuntimeNetworkConfig {
    pub proxy_mode: String,
    pub proxy_host: String,
    pub proxy_port: String,
    pub proxy_username: String,
    pub ssl_verify: bool,
}

static NETWORK_CFG: OnceLock<Mutex<RuntimeNetworkConfig>> = OnceLock::new();

pub fn get_network_config() -> RuntimeNetworkConfig {
    let lock = NETWORK_CFG.get_or_init(|| {
        Mutex::new(RuntimeNetworkConfig {
            proxy_mode: "none".into(),
            ssl_verify: true,
            ..Default::default()
        })
    });
    lock.lock().map(|g| g.clone()).unwrap_or_default()
}

pub fn set_network_config(cfg: RuntimeNetworkConfig) {
    let lock = NETWORK_CFG.get_or_init(|| Mutex::new(cfg.clone()));
    if let Ok(mut g) = lock.lock() {
        *g = cfg;
    }
}

pub fn build_proxy_url(cfg: &RuntimeNetworkConfig) -> Option<String> {
    if cfg.proxy_mode == "none" || cfg.proxy_host.trim().is_empty() {
        return None;
    }
    let scheme = if cfg.proxy_mode == "socks5" {
        "socks5"
    } else {
        "http"
    };
    let host = cfg.proxy_host.trim();
    let port = cfg.proxy_port.trim();
    let auth = if !cfg.proxy_username.trim().is_empty() {
        format!("{}@", cfg.proxy_username.trim())
    } else {
        String::new()
    };
    if port.is_empty() {
        Some(format!("{scheme}://{auth}{host}"))
    } else {
        Some(format!("{scheme}://{auth}{host}:{port}"))
    }
}

pub fn record_process(
    command: &str,
    args: &[&str],
    cwd: Option<&str>,
    exit_code: Option<i32>,
    output: &str,
) {
    let id_lock = NEXT_LOG_ID.get_or_init(|| Mutex::new(1));
    let id = id_lock
        .lock()
        .map(|mut g| {
            let v = *g;
            *g += 1;
            v
        })
        .unwrap_or(0);

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let ok = exit_code == Some(0);
    let clipped: String = output.chars().take(4000).collect();

    let entry = ProcessLogEntry {
        id,
        command: command.to_string(),
        args: args.iter().map(|s| (*s).to_string()).collect(),
        cwd: cwd.unwrap_or("").to_string(),
        status: if ok { "completed".into() } else { "failed".into() },
        exit_code,
        output: clipped,
        timestamp: ts,
    };

    let logs = PROCESS_LOGS.get_or_init(|| Mutex::new(VecDeque::with_capacity(MAX_PROCESS_LOGS)));
    if let Ok(mut q) = logs.lock() {
        if q.len() >= MAX_PROCESS_LOGS {
            q.pop_back();
        }
        q.push_front(entry);
    }
}

#[tauri::command]
pub fn list_process_logs() -> Vec<ProcessLogEntry> {
    let logs = PROCESS_LOGS.get_or_init(|| Mutex::new(VecDeque::new()));
    logs.lock()
        .map(|q| q.iter().cloned().collect())
        .unwrap_or_default()
}

#[tauri::command]
pub fn clear_process_logs() {
    let logs = PROCESS_LOGS.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut q) = logs.lock() {
        q.clear();
    }
}
