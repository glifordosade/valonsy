use crate::models::{ChangedFile, CommitInfo, HgShelveEntry, RepoStatus, RepositoryEntry};
use crate::process_log::record_process;
use std::path::Path;
use std::process::Command;

fn run_hg(repo_path: Option<&str>, args: &[&str], readonly: bool) -> Result<String, String> {
    let mut cmd = Command::new("hg");
    cmd.env("HGPLAIN", "1");
    if let Some(dir) = repo_path {
        cmd.current_dir(dir);
    }
    cmd.args(args);
    let out = cmd.output().map_err(|e| {
        format!("Mercurial (hg) not available on this system ({e}). Please install mercurial.")
    })?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if !readonly {
        let msg = if !stderr.is_empty() { &stderr } else { stdout.trim() };
        record_process("hg", args, repo_path, out.status.code(), msg);
    }
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if !stderr.is_empty() {
            stderr
        } else {
            stdout.trim().to_string()
        })
    }
}

#[tauri::command]
pub async fn hg_check_installed() -> Option<String> {
    tokio::task::spawn_blocking(|| {
        Command::new("hg")
            .arg("--version")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()
                    .unwrap_or("Mercurial installed")
                    .to_string()
            })
    })
    .await
    .unwrap_or(None)
}

#[tauri::command]
pub async fn hg_get_status(path: String) -> Result<RepoStatus, String> {
    tokio::task::spawn_blocking(move || {
        let branch = run_hg(Some(&path), &["branch"], true)
            .unwrap_or_else(|_| "default".into())
            .trim()
            .to_string();
        let st = run_hg(Some(&path), &["status"], true)?;
        let mut changes = Vec::new();
        for line in st.lines() {
            if line.len() < 3 {
                continue;
            }
            let code = line.chars().next().unwrap_or('M');
            let fp = line[2..].trim().to_string();
            let status = match code {
                'A' | '?' => "added",
                'R' | '!' => "deleted",
                _ => "modified",
            };
            changes.push(ChangedFile {
                path: fp,
                old_path: None,
                status: status.to_string(),
                staged: true,
                unstaged: true,
            });
        }
        Ok(RepoStatus {
            branch,
            detached: false,
            upstream: None,
            ahead: 0,
            behind: 0,
            changes,
            operation_in_progress: None,
            has_commits: true,
            remote_url: None,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_log(path: String, limit: Option<u32>) -> Result<Vec<CommitInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let cnt = limit.unwrap_or(100).to_string();
        let tmpl = "{node}\\x1f{rev}:{node|short}\\x1f{desc|firstline}\\x1f{desc}\\x1f{author|person}\\x1f{author|email}\\x1f{date|hgdate}\\x1f{branch} {tags}\\x1e";
        let out = run_hg(Some(&path), &["log", "-l", &cnt, "--template", tmpl], true)?;
        let mut commits = Vec::new();
        for rec in out.split('\x1e') {
            let rec = rec.trim();
            if rec.is_empty() {
                continue;
            }
            let f: Vec<&str> = rec.split('\x1f').collect();
            if f.len() >= 8 {
                let ts = f[6]
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse::<i64>().ok())
                    .unwrap_or(0);
                let refs = f[7]
                    .split_whitespace()
                    .filter(|s| !s.is_empty() && *s != "tip")
                    .map(|s| s.to_string())
                    .collect();
                commits.push(CommitInfo {
                    sha: f[0].to_string(),
                    short_sha: f[1].to_string(),
                    summary: f[2].to_string(),
                    body: f[3].trim().to_string(),
                    author_name: f[4].to_string(),
                    author_email: f[5].to_string(),
                    timestamp: ts,
                    refs,
                    parents: Vec::new(),
                });
            }
        }
        Ok(commits)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_commit(path: String, message: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let msg = message.trim();
        if msg.is_empty() {
            return Err("Commit message is required.".into());
        }
        run_hg(Some(&path), &["commit", "-A", "-m", msg], false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_pull(path: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || run_hg(Some(&path), &["pull", "-u"], false))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_push(path: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || run_hg(Some(&path), &["push"], false))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_list_shelves(path: String) -> Result<Vec<HgShelveEntry>, String> {
    tokio::task::spawn_blocking(move || {
        let out = run_hg(Some(&path), &["shelve", "--list"], true).unwrap_or_default();
        let mut list = Vec::new();
        for line in out.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let name = trimmed.split_whitespace().next().unwrap_or("").to_string();
            list.push(HgShelveEntry {
                name,
                summary: trimmed.to_string(),
            });
        }
        Ok(list)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_shelve(path: String, name: Option<String>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let clean = name.unwrap_or_default();
        if clean.trim().is_empty() {
            run_hg(Some(&path), &["shelve"], false)
        } else {
            run_hg(Some(&path), &["shelve", "-n", clean.trim()], false)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_unshelve(path: String, name: Option<String>, keep: bool) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let clean = name.unwrap_or_default();
        let mut args = vec!["unshelve"];
        if keep {
            args.push("--keep");
        }
        if !clean.trim().is_empty() {
            args.push(clean.trim());
        }
        run_hg(Some(&path), &args, false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_delete_shelve(path: String, name: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || run_hg(Some(&path), &["shelve", "-d", name.trim()], false))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_graft(path: String, rev: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let r = rev.trim();
        if r.is_empty() {
            return Err("Revision or changeset hash is required for Graft.".into());
        }
        run_hg(Some(&path), &["graft", r], false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_strip(path: String, rev: String) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let r = rev.trim();
        if r.is_empty() {
            return Err("Revision is required for Strip.".into());
        }
        run_hg(Some(&path), &["strip", r], false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_init_repo(path: String) -> Result<RepositoryEntry, String> {
    tokio::task::spawn_blocking(move || {
        run_hg(None, &["init", &path], false)?;
        let name = Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "hg-repo".into());
        Ok(RepositoryEntry {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            path,
            alias: None,
            remote_url: None,
            owner: None,
            is_github: false,
            is_tutorial: false,
            last_fetched_at: None,
            vcs: "hg".into(),
            bookmark_folder: None,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
