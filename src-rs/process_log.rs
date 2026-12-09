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
    pub proxy_password: String,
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

fn encode_userinfo_part(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn build_proxy_url(cfg: &RuntimeNetworkConfig) -> Option<String> {
    if cfg.proxy_mode == "none" || cfg.proxy_mode == "system" || cfg.proxy_host.trim().is_empty() {
        return None;
    }
    let scheme = if cfg.proxy_mode == "socks5" {
        "socks5"
    } else {
        "http"
    };
    let host = cfg.proxy_host.trim();
    let port = cfg.proxy_port.trim();
    let user = cfg.proxy_username.trim();
    let auth = if !user.is_empty() {
        let u_enc = encode_userinfo_part(user);
        if !cfg.proxy_password.is_empty() {
            let p_enc = encode_userinfo_part(&cfg.proxy_password);
            format!("{u_enc}:{p_enc}@")
        } else {
            format!("{u_enc}@")
        }
    } else {
        String::new()
    };
    if port.is_empty() {
        Some(format!("{scheme}://{auth}{host}"))
    } else {
        Some(format!("{scheme}://{auth}{host}:{port}"))
    }
}

/// Prevent GUI builds on Windows from spawning visible console (`cmd.exe`) windows
/// for background CLI commands (`git`, `hg`, `ssh-add`, `powershell`, etc.).
pub fn configure_hidden_window(cmd: &mut std::process::Command) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(target_os = "windows"))]
    let _ = cmd;
}

/// Create a `Command` configured to run without a console window on Windows.
pub fn hidden_command<S: AsRef<std::ffi::OsStr>>(program: S) -> std::process::Command {
    let mut cmd = std::process::Command::new(program);
    configure_hidden_window(&mut cmd);
    cmd
}

/// Apply Valonsy proxy and SSL preferences to spawned Git processes without modifying ~/.gitconfig.
pub fn apply_git_network_env(cmd: &mut std::process::Command) {
    configure_hidden_window(cmd);
    let cfg = get_network_config();
    if cfg.proxy_mode != "none" && cfg.proxy_mode != "system" {
        if let Some(url) = build_proxy_url(&cfg) {
            cmd.env("HTTP_PROXY", &url)
                .env("HTTPS_PROXY", &url)
                .env("ALL_PROXY", &url)
                .env("http_proxy", &url)
                .env("https_proxy", &url)
                .env("all_proxy", &url);
        }
    }
    if !cfg.ssl_verify {
        cmd.env("GIT_SSL_NO_VERIFY", "true");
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
