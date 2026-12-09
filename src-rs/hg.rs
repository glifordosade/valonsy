use crate::models::{
    BranchInfo, ChangedFile, CommitFileChange, CommitInfo, FileDiff, HgShelveEntry, RepoStatus,
    RepositoryEntry,
};
use crate::process_log::{hidden_command, record_process};
use std::path::Path;
use std::process::Stdio;

const HG_NULL_NODE: &str = "0000000000000000000000000000000000000000";

fn run_hg(repo_path: Option<&str>, args: &[&str], readonly: bool) -> Result<String, String> {
    let mut cmd = hidden_command("hg");
    cmd.env("HGPLAIN", "1").stdin(Stdio::null());
    crate::process_log::apply_git_network_env(&mut cmd);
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

fn run_hg_with_auth(
    repo_path: &str,
    subcmd_args: &[&str],
    token: Option<&str>,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<String, String> {
    let mut cmd = hidden_command("hg");
    cmd.env("HGPLAIN", "1").stdin(Stdio::null()).current_dir(repo_path);
    crate::process_log::apply_git_network_env(&mut cmd);

    let mut owned_cfg: Vec<String> = Vec::new();
    let auth_pair = match (username, password, token) {
        (Some(u), Some(p), _) if !u.trim().is_empty() => Some((u.trim().to_string(), p.to_string())),
        (_, _, Some(tok)) if !tok.trim().is_empty() => {
            Some(("x-access-token".to_string(), tok.trim().to_string()))
        }
        _ => None,
    };
    if let Some((u, p)) = auth_pair {
        owned_cfg.push("--config".to_string());
        owned_cfg.push("auth.valonsy.prefix=*".to_string());
        owned_cfg.push("--config".to_string());
        owned_cfg.push(format!("auth.valonsy.username={u}"));
        owned_cfg.push("--config".to_string());
        owned_cfg.push(format!("auth.valonsy.password={p}"));
    }
    for c in &owned_cfg {
        cmd.arg(c);
    }
    cmd.args(subcmd_args);
    let out = cmd.output().map_err(|e| {
        format!("Mercurial (hg) not available on this system ({e}). Please install mercurial.")
    })?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let msg = if !stderr.is_empty() { &stderr } else { stdout.trim() };
    // Record only subcommand args so auth passwords never enter process logs.
    record_process("hg", subcmd_args, Some(repo_path), out.status.code(), msg);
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
        hidden_command("hg")
            .stdin(Stdio::null())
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
                staged: false,
                unstaged: true,
            });
        }
        let has_commits = run_hg(Some(&path), &["log", "-l", "1", "--template", "{rev}"], true)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let remote_url = run_hg(Some(&path), &["paths", "default"], true)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        Ok(RepoStatus {
            branch,
            detached: false,
            upstream: None,
            ahead: 0,
            behind: 0,
            changes,
            operation_in_progress: None,
            has_commits,
            remote_url,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_log(path: String, limit: Option<u32>) -> Result<Vec<CommitInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let cnt = limit.unwrap_or(100).to_string();
        let tmpl = "{node}\\x1f{rev}:{node|short}\\x1f{desc|firstline}\\x1f{desc}\\x1f{author|person}\\x1f{author|email}\\x1f{date|hgdate}\\x1f{branch} {tags}\\x1f{p1node}\\x1f{p2node}\\x1e";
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
                let mut parents = Vec::new();
                for idx in [8usize, 9usize] {
                    if let Some(p) = f.get(idx).map(|s| s.trim()) {
                        if !p.is_empty() && p != HG_NULL_NODE {
                            parents.push(p.to_string());
                        }
                    }
                }
                commits.push(CommitInfo {
                    sha: f[0].to_string(),
                    short_sha: f[1].to_string(),
                    summary: f[2].to_string(),
                    body: f[3].trim().to_string(),
                    author_name: f[4].to_string(),
                    author_email: f[5].to_string(),
                    timestamp: ts,
                    refs,
                    parents,
                });
            }
        }
        Ok(commits)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_list_branches(path: String) -> Result<Vec<BranchInfo>, String> {
    tokio::task::spawn_blocking(move || {
        let active = run_hg(Some(&path), &["branch"], true)
            .unwrap_or_else(|_| "default".into())
            .trim()
            .to_string();
        let raw = run_hg(Some(&path), &["branches"], true).unwrap_or_default();
        let mut out = Vec::new();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let name = trimmed.split_whitespace().next().unwrap_or("").to_string();
            if name.is_empty() {
                continue;
            }
            let sha = trimmed
                .split(':')
                .nth(1)
                .map(|s| s.split_whitespace().next().unwrap_or("").to_string())
                .unwrap_or_default();
            out.push(BranchInfo {
                is_current: name == active,
                name,
                is_remote: false,
                upstream: None,
                last_commit_sha: sha,
                last_commit_timestamp: 0,
                last_commit_author: String::new(),
            });
        }
        if out.is_empty() && !active.is_empty() {
            out.push(BranchInfo {
                name: active,
                is_remote: false,
                is_current: true,
                upstream: None,
                last_commit_sha: String::new(),
                last_commit_timestamp: 0,
                last_commit_author: String::new(),
            });
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_checkout_branch(path: String, name: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        run_hg(Some(&path), &["update", name.trim()], false)?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_get_file_diff(
    path: String,
    file_path: String,
    status: String,
    ignore_whitespace: bool,
) -> Result<FileDiff, String> {
    tokio::task::spawn_blocking(move || {
        let rel = crate::git::sanitize_rel_path(&file_path)?;
        if status == "added" {
            let is_untracked = run_hg(Some(&path), &["status", "--unknown", "--", &rel], true)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if is_untracked {
                if let Some(diff) = crate::git::read_added_file_diff(&path, &rel) {
                    return Ok(diff);
                }
            }
        }
        let mut args = vec!["diff", "-g"];
        if ignore_whitespace {
            args.push("-w");
        }
        args.push("--");
        args.push(&rel);
        let raw = run_hg(Some(&path), &args, true).unwrap_or_default();
        Ok(crate::git::parse_unified_diff(&rel, &raw))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_get_commit_files(path: String, sha: String) -> Result<Vec<CommitFileChange>, String> {
    tokio::task::spawn_blocking(move || {
        let raw = run_hg(Some(&path), &["status", "--change", sha.trim()], true).unwrap_or_default();
        let mut files = Vec::new();
        for line in raw.lines() {
            if line.len() < 3 {
                continue;
            }
            let code = line.chars().next().unwrap_or('M');
            let fp = line[2..].trim().to_string();
            let status = match code {
                'A' => "added",
                'R' => "deleted",
                _ => "modified",
            };
            files.push(CommitFileChange {
                path: fp,
                old_path: None,
                status: status.to_string(),
            });
        }
        Ok(files)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_get_commit_file_diff(
    path: String,
    sha: String,
    file_path: String,
    ignore_whitespace: bool,
) -> Result<FileDiff, String> {
    tokio::task::spawn_blocking(move || {
        let rel = crate::git::sanitize_rel_path(&file_path)?;
        let mut args = vec!["diff", "-c", sha.trim(), "-g"];
        if ignore_whitespace {
            args.push("-w");
        }
        args.push("--");
        args.push(&rel);
        let raw = run_hg(Some(&path), &args, true).unwrap_or_default();
        Ok(crate::git::parse_unified_diff(&rel, &raw))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_commit(
    path: String,
    message: String,
    files: Option<Vec<String>>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        let msg = message.trim();
        if msg.is_empty() {
            return Err("Commit message is required.".into());
        }
        let clean_files: Vec<String> = files
            .unwrap_or_default()
            .into_iter()
            .filter_map(|f| crate::git::sanitize_rel_path(&f).ok())
            .filter(|s| !s.is_empty())
            .collect();
        let mut args: Vec<&str> = vec!["commit", "-A", "-m", msg];
        if !clean_files.is_empty() {
            args.push("--");
            for f in &clean_files {
                args.push(f.as_str());
            }
        }
        run_hg(Some(&path), &args, false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_pull(
    path: String,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        run_hg_with_auth(
            &path,
            &["pull", "-u"],
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn hg_push(
    path: String,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<String, String> {
    tokio::task::spawn_blocking(move || {
        run_hg_with_auth(
            &path,
            &["push"],
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )
    })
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
