use crate::models::{PersistedAppState, ToolOption};
use std::path::PathBuf;
use std::process::Command;

fn state_file_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    base.join("gh-desktop-linux").join("state.json")
}

#[tauri::command]
pub fn load_app_state() -> PersistedAppState {
    let path = state_file_path();
    if let Ok(content) = std::fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<PersistedAppState>(&content) {
            return parsed;
        }
    }
    PersistedAppState::default()
}

#[tauri::command]
pub fn save_app_state(state: PersistedAppState) -> Result<(), String> {
    let path = state_file_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&state).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_default_repos_dir() -> String {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join("Documents").join("GitHub").to_string_lossy().to_string()
}

fn command_exists(cmd: &str) -> bool {
    Command::new("which")
        .arg(cmd)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[tauri::command]
pub fn detect_available_editors() -> Vec<ToolOption> {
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
        found.push(ToolOption {
            id: "xdg-open".to_string(),
            name: "System Default Editor".to_string(),
            command: "xdg-open".to_string(),
        });
    }
    found
}

#[tauri::command]
pub fn detect_available_shells() -> Vec<ToolOption> {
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
        found.push(ToolOption {
            id: "sh".to_string(),
            name: "Default Terminal".to_string(),
            command: "xterm".to_string(),
        });
    }
    found
}

#[tauri::command]
pub fn open_external_url(url: String) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map_err(|e| format!("Failed to open URL: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn open_in_file_manager(path: String) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(&path)
        .spawn()
        .map_err(|e| format!("Failed to open file manager: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn open_in_editor(editor_cmd: String, path: String) -> Result<(), String> {
    let cmd = if editor_cmd.trim().is_empty() {
        "xdg-open"
    } else {
        editor_cmd.trim()
    };
    Command::new(cmd)
        .arg(&path)
        .spawn()
        .map_err(|e| format!("Failed to launch editor '{cmd}': {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn open_in_terminal(shell_cmd: String, path: String) -> Result<(), String> {
    let cmd = if shell_cmd.trim().is_empty() {
        detect_available_shells()
            .into_iter()
            .next()
            .map(|s| s.command)
            .unwrap_or_else(|| "xterm".to_string())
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
    } else {
        proc.current_dir(&path);
    }
    proc.spawn()
        .map_err(|e| format!("Failed to launch terminal '{cmd}': {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn pick_folder_dialog(title: Option<String>) -> Option<String> {
    let heading = title.unwrap_or_else(|| "Select Folder".to_string());
    if command_exists("zenity") {
        if let Ok(out) = Command::new("zenity")
            .args(["--file-selection", "--directory", &format!("--title={heading}")])
            .output()
        {
            if out.status.success() {
                let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !p.is_empty() {
                    return Some(p);
                }
            }
        }
    }
    if command_exists("kdialog") {
        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", ".", "--title", &heading])
            .output()
        {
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
