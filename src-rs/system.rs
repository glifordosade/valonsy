use crate::models::{PersistedAppState, SshAgentStatus, SshKeyInfo, ToolOption};
use std::path::PathBuf;
use std::process::Command;

fn state_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("valonsy").join("state.json")
}

fn legacy_state_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(std::env::temp_dir);
    base.join("gh-desktop-linux").join("state.json")
}

#[tauri::command]
pub async fn load_app_state() -> PersistedAppState {
    tokio::task::spawn_blocking(load_app_state_sync)
        .await
        .unwrap_or_default()
}

pub fn load_app_state_sync() -> PersistedAppState {
    let path = state_file_path();
    let candidate = if path.exists() {
        path
    } else {
        legacy_state_file_path()
    };
    if let Ok(content) = std::fs::read_to_string(candidate) {
        if let Ok(parsed) = serde_json::from_str::<PersistedAppState>(&content) {
            return parsed;
        }
    }
    PersistedAppState::default()
}

#[tauri::command]
pub async fn save_app_state(state: PersistedAppState) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let path = state_file_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn get_default_repos_dir() -> String {
    let home = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
    home.join("Documents").join("GitHub").to_string_lossy().to_string()
}

fn command_exists(cmd: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(cmd);
            if let Ok(meta) = std::fs::metadata(&candidate) {
                if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
                    return true;
                }
            }
        }
        return false;
    }
    #[cfg(windows)]
    {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string());
        let exts: Vec<String> = pathext
            .split(';')
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty())
            .collect();
        for dir in std::env::split_paths(&paths) {
            let direct = dir.join(cmd);
            if direct.is_file() {
                return true;
            }
            for ext in &exts {
                if dir.join(format!("{cmd}{ext}")).is_file() {
                    return true;
                }
            }
        }
        return false;
    }
    #[allow(unreachable_code)]
    false
}

#[tauri::command]
pub async fn detect_available_editors() -> Vec<ToolOption> {
    tokio::task::spawn_blocking(detect_available_editors_sync)
        .await
        .unwrap_or_default()
}

fn detect_available_editors_sync() -> Vec<ToolOption> {
    #[cfg(target_os = "windows")]
    let candidates = [
        ("code", "Visual Studio Code", "code"),
        ("cursor", "Cursor", "cursor"),
        ("zed", "Zed", "zed"),
        ("codium", "VSCodium", "codium"),
        ("subl", "Sublime Text", "subl"),
        ("notepad++", "Notepad++", "notepad++"),
        ("notepad", "Notepad", "notepad"),
    ];
    #[cfg(not(target_os = "windows"))]
    let candidates = [
        ("code", "Visual Studio Code", "code"),
        ("cursor", "Cursor", "cursor"),
        ("zed", "Zed", "zed"),
        ("codium", "VSCodium", "codium"),
        ("subl", "Sublime Text", "subl"),
        ("kate", "Kate", "kate"),
        ("gnome-text-editor", "GNOME Text Editor", "gnome-text-editor"),
        ("gedit", "gedit", "gedit"),
        ("nvim", "Neovim", "nvim"),
    ];
    let mut found: Vec<ToolOption> = candidates
        .iter()
        .filter(|(bin, _, _)| command_exists(bin))
        .map(|(id, name, cmd)| ToolOption {
            id: id.to_string(),
            name: name.to_string(),
            command: cmd.to_string(),
        })
        .collect();
    if found.is_empty() {
        #[cfg(target_os = "windows")]
        found.push(ToolOption {
            id: "notepad".to_string(),
            name: "Notepad".to_string(),
            command: "notepad".to_string(),
        });
        #[cfg(not(target_os = "windows"))]
        found.push(ToolOption {
            id: "xdg-open".to_string(),
            name: "System Default Editor".to_string(),
            command: "xdg-open".to_string(),
        });
    }
    found
}

#[tauri::command]
pub async fn detect_available_shells() -> Vec<ToolOption> {
    tokio::task::spawn_blocking(detect_available_shells_sync)
        .await
        .unwrap_or_default()
}

fn detect_available_shells_sync() -> Vec<ToolOption> {
    #[cfg(target_os = "windows")]
    let candidates = [
        ("wt", "Windows Terminal", "wt"),
        ("pwsh", "PowerShell 7", "pwsh"),
        ("powershell", "Windows PowerShell", "powershell"),
        ("cmd", "Command Prompt", "cmd"),
        ("bash", "Git Bash", "bash"),
    ];
    #[cfg(not(target_os = "windows"))]
    let candidates = [
        ("kitty", "Kitty", "kitty"),
        ("alacritty", "Alacritty", "alacritty"),
        ("wezterm", "WezTerm", "wezterm"),
        ("foot", "Foot", "foot"),
        ("gnome-terminal", "GNOME Terminal", "gnome-terminal"),
        ("konsole", "Konsole", "konsole"),
        ("xfce4-terminal", "Xfce Terminal", "xfce4-terminal"),
        ("xterm", "XTerm", "xterm"),
    ];
    let mut found: Vec<ToolOption> = candidates
        .iter()
        .filter(|(bin, _, _)| command_exists(bin))
        .map(|(id, name, cmd)| ToolOption {
            id: id.to_string(),
            name: name.to_string(),
            command: cmd.to_string(),
        })
        .collect();
    if found.is_empty() {
        #[cfg(target_os = "windows")]
        found.push(ToolOption {
            id: "cmd".to_string(),
            name: "Command Prompt".to_string(),
            command: "cmd".to_string(),
        });
        #[cfg(not(target_os = "windows"))]
        found.push(ToolOption {
            id: "sh".to_string(),
            name: "Default Terminal".to_string(),
            command: "xterm".to_string(),
        });
    }
    found
}

#[tauri::command]
pub async fn open_external_url(url: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        #[cfg(target_os = "macos")]
        Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        #[cfg(all(unix, not(target_os = "macos")))]
        Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open URL: {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_in_file_manager(path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "windows")]
        Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        #[cfg(target_os = "macos")]
        Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open Finder: {e}"))?;
        #[cfg(all(unix, not(target_os = "macos")))]
        Command::new("xdg-open")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open file manager: {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_in_editor(editor_cmd: String, path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let cmd = if editor_cmd.trim().is_empty() {
            if cfg!(target_os = "windows") {
                "explorer"
            } else if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            }
        } else {
            editor_cmd.trim()
        };
        Command::new(cmd)
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to launch editor '{cmd}': {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn open_in_terminal(shell_cmd: String, path: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        let fallback_shell = if cfg!(target_os = "windows") {
            "cmd"
        } else {
            "xterm"
        };
        let cmd = if shell_cmd.trim().is_empty() {
            detect_available_shells_sync()
                .into_iter()
                .next()
                .map(|s| s.command)
                .unwrap_or_else(|| fallback_shell.to_string())
        } else {
            shell_cmd.trim().to_string()
        };
        let mut proc = Command::new(&cmd);
        if cmd == "gnome-terminal" {
            proc.arg(format!("--working-directory={path}"));
        } else if cmd == "konsole" {
            proc.arg("--workdir").arg(&path);
        } else if cmd == "alacritty" || cmd == "kitty" {
            proc.arg("--working-directory").arg(&path);
        } else if cmd == "wezterm" {
            proc.arg("start").arg("--cwd").arg(&path);
        } else if cmd == "wt" {
            proc.arg("-d").arg(&path);
        } else if cmd == "pwsh" || cmd == "powershell" {
            proc.args(["-NoExit", "-Command", &format!("Set-Location -LiteralPath '{path}'")]);
        } else if cmd == "cmd" {
            proc.args(["/K", "cd", "/d", &path]);
        } else {
            proc.current_dir(&path);
        }
        proc.spawn()
            .map_err(|e| format!("Failed to launch terminal '{cmd}': {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(target_os = "windows")]
fn run_windows_powershell_dialog(script: &str) -> Option<String> {
    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .output()
    {
        if out.status.success() {
            let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !p.is_empty() {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(not(target_os = "windows"))]
fn run_dialog_sync(zenity_args: Vec<String>, kdialog_args: Vec<String>) -> Option<String> {
    if command_exists("zenity") {
        if let Ok(out) = Command::new("zenity").args(&zenity_args).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
        }
    }
    if command_exists("kdialog") {
        if let Ok(out) = Command::new("kdialog").args(&kdialog_args).output() {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
        }
    }
    None
}

#[tauri::command]
pub async fn pick_folder_dialog(title: Option<String>) -> Option<String> {
    tokio::task::spawn_blocking(move || {
        let heading = title.unwrap_or_else(|| "Select Folder".to_string());
        #[cfg(target_os = "windows")]
        {
            let esc = heading.replace('\'', "''");
            return run_windows_powershell_dialog(&format!(
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = '{esc}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}"
            ));
        }
        #[cfg(not(target_os = "windows"))]
        run_dialog_sync(
            vec![
                "--file-selection".into(),
                "--directory".into(),
                format!("--title={heading}"),
            ],
            vec!["--getexistingdirectory".into(), ".".into(), "--title".into(), heading],
        )
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
pub async fn pick_file_dialog(title: Option<String>, filter_pattern: Option<String>) -> Option<String> {
    tokio::task::spawn_blocking(move || {
        let heading = title.unwrap_or_else(|| "Select File".to_string());
        #[cfg(target_os = "windows")]
        {
            let esc = heading.replace('\'', "''");
            let _ = filter_pattern;
            return run_windows_powershell_dialog(&format!(
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = '{esc}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
            ));
        }
        #[cfg(not(target_os = "windows"))]
        {
            let mut z_args = vec!["--file-selection".into(), format!("--title={heading}")];
            if let Some(ref pat) = filter_pattern {
                if !pat.trim().is_empty() {
                    z_args.push(format!("--file-filter={pat}"));
                }
            }
            let k_filter = filter_pattern.unwrap_or_else(|| "*".to_string());
            run_dialog_sync(
                z_args,
                vec!["--getopenfilename".into(), ".".into(), k_filter, "--title".into(), heading],
            )
        }
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
pub async fn save_file_dialog(title: Option<String>, default_name: Option<String>) -> Option<String> {
    tokio::task::spawn_blocking(move || {
        let heading = title.unwrap_or_else(|| "Save File".to_string());
        let name = default_name.unwrap_or_else(|| "output".to_string());
        #[cfg(target_os = "windows")]
        {
            let esc = heading.replace('\'', "''");
            let esc_name = name.replace('\'', "''");
            return run_windows_powershell_dialog(&format!(
                "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.SaveFileDialog; $d.Title = '{esc}'; $d.FileName = '{esc_name}'; if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
            ));
        }
        #[cfg(not(target_os = "windows"))]
        run_dialog_sync(
            vec![
                "--file-selection".into(),
                "--save".into(),
                "--confirm-overwrite".into(),
                format!("--filename={name}"),
                format!("--title={heading}"),
            ],
            vec!["--getsavefilename".into(), name, "*".into(), "--title".into(), heading],
        )
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
pub fn set_interface_scale(app: tauri::AppHandle, scale_percent: u32) -> Result<(), String> {
    use tauri::Manager;
    let clamped = scale_percent.clamp(50, 250);
    let factor = (clamped as f64) / 100.0;
    if let Some(win) = app.get_webview_window("main") {
        win.set_zoom(factor).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ssh_dir_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Could not determine user home directory.".to_string())?;
    let dir = home.join(".ssh");
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create ~/.ssh: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    Ok(dir)
}

#[tauri::command]
pub async fn list_ssh_keys() -> Result<Vec<SshKeyInfo>, String> {
    tokio::task::spawn_blocking(|| -> Result<Vec<SshKeyInfo>, String> {
        let dir = ssh_dir_path()?;
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("Failed to read ~/.ssh: {e}"))?;
        let mut keys = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if !fname.ends_with(".pub") {
                continue;
            }
            let base_name = fname.trim_end_matches(".pub").to_string();
            let priv_path = dir.join(&base_name);
            let public_key = std::fs::read_to_string(&path).unwrap_or_default().trim().to_string();
            keys.push(SshKeyInfo {
                name: base_name,
                path: priv_path.to_string_lossy().to_string(),
                public_key_path: path.to_string_lossy().to_string(),
                public_key,
                has_private: priv_path.exists(),
            });
        }
        keys.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(keys)
    })
    .await
    .map_err(|e| format!("SSH key listing failed: {e}"))?
}

#[tauri::command]
pub async fn generate_ssh_key(
    name: String,
    comment: String,
    key_type: String,
) -> Result<SshKeyInfo, String> {
    tokio::task::spawn_blocking(move || -> Result<SshKeyInfo, String> {
        let clean_name = name.trim().replace(['/', '\\', ' '], "_");
        if clean_name.is_empty() || clean_name.contains("..") {
            return Err("Enter a valid SSH key filename.".to_string());
        }
        let dir = ssh_dir_path()?;
        let key_path = dir.join(&clean_name);
        if key_path.exists() {
            return Err(format!("SSH key '{}' already exists.", clean_name));
        }
        let ktype = match key_type.trim().to_lowercase().as_str() {
            "rsa" => "rsa",
            _ => "ed25519",
        };
        let key_path_str = key_path.to_string_lossy().to_string();
        let clean_comment = if comment.trim().is_empty() {
            "valonsy-git".to_string()
        } else {
            comment.trim().to_string()
        };
        let mut args = vec!["-t", ktype, "-C", &clean_comment, "-f", &key_path_str, "-N", ""];
        if ktype == "rsa" {
            args.extend_from_slice(&["-b", "4096"]);
        }
        let out = Command::new("ssh-keygen")
            .args(&args)
            .output()
            .map_err(|e| format!("Failed to invoke ssh-keygen: {e}"))?;
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let log_out = if !stderr.is_empty() { &stderr } else { &stdout };
        crate::process_log::record_process("ssh-keygen", &args, None, out.status.code(), log_out);
        if !out.status.success() {
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        let pub_path = dir.join(format!("{clean_name}.pub"));
        let public_key = std::fs::read_to_string(&pub_path).unwrap_or_default().trim().to_string();
        Ok(SshKeyInfo {
            name: clean_name,
            path: key_path_str,
            public_key_path: pub_path.to_string_lossy().to_string(),
            public_key,
            has_private: true,
        })
    })
    .await
    .map_err(|e| format!("SSH key generation failed: {e}"))?
}

fn read_ssh_agent_status_sync() -> SshAgentStatus {
    #[cfg(not(target_os = "windows"))]
    {
        let sock = std::env::var("SSH_AUTH_SOCK").unwrap_or_default();
        if sock.trim().is_empty() {
            return SshAgentStatus {
                running: false,
                loaded_keys: Vec::new(),
            };
        }
    }
    match Command::new("ssh-add").arg("-l").output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if out.status.success() {
                let loaded_keys = stdout
                    .lines()
                    .map(|l| l.trim().to_string())
                    .filter(|l| !l.is_empty())
                    .collect();
                SshAgentStatus {
                    running: true,
                    loaded_keys,
                }
            } else if stderr.contains("no identities") || stdout.contains("no identities") {
                SshAgentStatus {
                    running: true,
                    loaded_keys: Vec::new(),
                }
            } else {
                SshAgentStatus {
                    running: false,
                    loaded_keys: Vec::new(),
                }
            }
        }
        Err(_) => SshAgentStatus {
            running: false,
            loaded_keys: Vec::new(),
        },
    }
}

#[tauri::command]
pub async fn get_ssh_agent_status() -> SshAgentStatus {
    tokio::task::spawn_blocking(read_ssh_agent_status_sync)
        .await
        .unwrap_or(SshAgentStatus {
            running: false,
            loaded_keys: Vec::new(),
        })
}

#[tauri::command]
pub async fn add_ssh_key_to_agent(key_path: String) -> Result<SshAgentStatus, String> {
    tokio::task::spawn_blocking(move || -> Result<SshAgentStatus, String> {
        let p = key_path.trim();
        if p.is_empty() || !std::path::Path::new(p).exists() {
            return Err("Selected private SSH key file does not exist.".to_string());
        }
        let out = Command::new("ssh-add")
            .arg(p)
            .output()
            .map_err(|e| format!("Failed to invoke ssh-add: {e}"))?;
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let log_out = if !stderr.is_empty() { &stderr } else { &stdout };
        crate::process_log::record_process("ssh-add", &[p], None, out.status.code(), log_out);
        if !out.status.success() {
            return Err(if stderr.is_empty() { stdout } else { stderr });
        }
        Ok(read_ssh_agent_status_sync())
    })
    .await
    .map_err(|e| format!("Failed to add SSH key: {e}"))?
}

#[tauri::command]
pub async fn apply_network_settings(
    proxy_mode: String,
    proxy_host: String,
    proxy_port: String,
    proxy_username: String,
    proxy_password: Option<String>,
    ssl_verify: bool,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || -> Result<(), String> {
        let cfg = crate::process_log::RuntimeNetworkConfig {
            proxy_mode: proxy_mode.clone(),
            proxy_host: proxy_host.clone(),
            proxy_port: proxy_port.clone(),
            proxy_username: proxy_username.clone(),
            ssl_verify,
        };
        crate::process_log::set_network_config(cfg.clone());

        // Enforce process-proxy.exe (0x140003280) port bounds (1..=65535) when proxy port is provided
        if cfg.proxy_mode != "none" && cfg.proxy_mode != "system" && !cfg.proxy_port.trim().is_empty() {
            let parsed_port = cfg.proxy_port.trim().parse::<u32>().unwrap_or(0);
            if parsed_port == 0 || parsed_port > 0xffff {
                return Err("Proxy port must be between 1 and 65535.".to_string());
            }
        }
        let _ = (
            crate::git::PROCESS_PROXY_HANDSHAKE_BYTES,
            crate::git::PROCESS_PROXY_MAX_TOKEN_BYTES,
        );

        if cfg.proxy_mode != "none" && cfg.proxy_mode != "system" {
            if let Some(mut url) = crate::process_log::build_proxy_url(&cfg) {
                if let Some(pass) = proxy_password.filter(|s| !s.is_empty()) {
                    if !cfg.proxy_username.trim().is_empty() {
                        if let Some((scheme, rest)) = url.split_once("://") {
                            let target = rest.split_once('@').map(|(_, r)| r).unwrap_or(rest);
                            url = format!("{scheme}://{}:{pass}@{target}", cfg.proxy_username.trim());
                        }
                    }
                }
                let _ = Command::new("git")
                    .args(["config", "--global", "http.proxy", &url])
                    .output();
            }
        } else {
            let _ = Command::new("git")
                .args(["config", "--global", "--unset-all", "http.proxy"])
                .output();
        }
        let ssl_val = if ssl_verify { "true" } else { "false" };
        let _ = Command::new("git")
            .args(["config", "--global", "http.sslVerify", ssl_val])
            .output();

        crate::process_log::record_process(
            "network",
            &[&format!("mode={}", cfg.proxy_mode), &format!("sslVerify={ssl_val}")],
            None,
            Some(0),
            "Applied network & proxy configuration",
        );
        Ok(())
    })
    .await
    .map_err(|e| format!("Failed to apply network settings: {e}"))?
}
