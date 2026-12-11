use crate::models::{
    BranchInfo, ChangedFile, CommitFileChange, CommitInfo, DiffHunk, DiffLine, FileDiff,
    GlobalGitConfig, RepoSettingsInfo, RepoStatus, RepoWatchFingerprint, RepositoryEntry,
    StashInfo,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::process::Stdio;
use std::time::{Instant, UNIX_EPOCH};

/// Sanitize relative repository paths against traversal and drive prefixes (matching Setup.exe 0x405758 / 0x405de0 / 0x407326).
pub(crate) fn sanitize_rel_path(rel: &str) -> Result<String, String> {
    if rel.len() > TRAMPOLINE_MAX_PAYLOAD_BYTES {
        return Err("Relative path exceeds 4096-byte buffer limit.".to_string());
    }
    if let Some(idx) = rel.rfind(['/', '\\']) {
        if idx > 0x207 {
            return Err("Directory prefix exceeds 519-byte limit.".to_string());
        }
    }
    if rel.contains('\0') || rel.contains('\r') || rel.contains('\n') {
        return Err("Invalid control character in relative path.".to_string());
    }
    if rel.starts_with("\\\\") || rel.starts_with("//") {
        return Err("Invalid UNC prefix in relative path.".to_string());
    }
    if rel.as_bytes().get(1) == Some(&b':') {
        return Err("Invalid drive prefix in relative path.".to_string());
    }
    if rel.contains("/../")
        || rel.contains("\\..\\")
        || rel.contains("/..\\")
        || rel.contains("\\../")
        || rel.starts_with("../")
        || rel.starts_with("..\\")
        || rel.ends_with("/..")
        || rel.ends_with("\\..")
        || rel == ".."
    {
        return Err("Invalid path traversal component.".to_string());
    }
    Ok(rel.trim_start_matches(['/', '\\']).to_string())
}

const MAX_DIFF_BYTES: usize = 512 * 1024;
const MAX_DIFF_LINES: usize = 5000;
const MAX_STATUS_CHANGES: usize = 2500;
const MAX_STASHES: usize = 25;

pub(crate) async fn spawn_blocking_git<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("Background task failed: {e}"))?
}

fn run_git_internal(
    repo_path: Option<&str>,
    args: &[&str],
    readonly: bool,
) -> Result<String, String> {
    let mut cmd = crate::process_log::hidden_command("git");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.stdin(Stdio::null());
    crate::process_log::apply_git_network_env(&mut cmd);
    if readonly {
        cmd.env("GIT_OPTIONAL_LOCKS", "0");
    }
    if let Some(dir) = repo_path {
        cmd.current_dir(dir);
    }
    cmd.args(args);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to invoke git: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let log_out = if !stderr.is_empty() { &stderr } else { stdout.trim() };
    crate::process_log::record_process("git", args, repo_path, out.status.code(), log_out);
    if out.status.success() {
        Ok(stdout)
    } else {
        let s_trim = stdout.trim();
        Err(if !stderr.is_empty() { stderr } else { s_trim.to_string() })
    }
}

pub(crate) fn run_git(repo_path: Option<&str>, args: &[&str]) -> Result<String, String> {
    run_git_internal(repo_path, args, false)
}

pub(crate) fn run_git_readonly(repo_path: Option<&str>, args: &[&str]) -> Result<String, String> {
    run_git_internal(repo_path, args, true)
}

fn run_git_with_auth(
    repo_path: Option<&str>,
    args: &[&str],
    token: Option<&str>,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<String, String> {
    let mut cmd = crate::process_log::hidden_command("git");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.stdin(Stdio::null());
    crate::process_log::apply_git_network_env(&mut cmd);
    if let Some(dir) = repo_path {
        cmd.current_dir(dir);
    }
    if let (Some(u), Some(p)) = (username, password) {
        let askpass = write_temp_askpass(u, p)?;
        cmd.env("GIT_ASKPASS", &askpass);
        cmd.args(args);
        let out = cmd
            .output()
            .map_err(|e| format!("Failed to invoke git: {e}"));
        let _ = std::fs::remove_file(&askpass);
        let out = out?;
        if out.status.success() {
            return Ok(String::from_utf8_lossy(&out.stdout).to_string());
        }
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(stderr);
    }

    if let Some(tok) = token {
        if !tok.is_empty() {
            let askpass = write_temp_askpass("x-access-token", tok)?;
            cmd.env("GIT_ASKPASS", &askpass);
            cmd.args(args);
            let out = cmd
                .output()
                .map_err(|e| format!("Failed to invoke git: {e}"));
            let _ = std::fs::remove_file(&askpass);
            let out = out?;
            if out.status.success() {
                return Ok(String::from_utf8_lossy(&out.stdout).to_string());
            }
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(stderr);
        }
    }

    cmd.args(args);
    let out = cmd
        .output()
        .map_err(|e| format!("Failed to invoke git: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let log_out = if !stderr.is_empty() { &stderr } else { stdout.trim() };
    crate::process_log::record_process("git", args, repo_path, out.status.code(), log_out);
    if out.status.success() {
        Ok(stdout)
    } else {
        let s_trim = stdout.trim();
        Err(if !stderr.is_empty() { stderr } else { s_trim.to_string() })
    }
}

/// Loopback trampoline buffer ceiling from desktop-askpass-trampoline.exe (0x1400010c0)
/// and git-credential-desktop.exe (0x140001127).
pub(crate) const TRAMPOLINE_MAX_PAYLOAD_BYTES: usize = 0x1000;
/// ProcessProxy_0002 handshake frame size (`0x92` = 18-byte header + 128-byte token)
/// and max token bytes (`0x80`) from process-proxy.exe (0x140003280).
pub(crate) const PROCESS_PROXY_HANDSHAKE_BYTES: usize = 0x92;
pub(crate) const PROCESS_PROXY_MAX_TOKEN_BYTES: usize = 0x80;

fn write_temp_askpass(username: &str, password: &str) -> Result<std::path::PathBuf, String> {
    if username.len() > TRAMPOLINE_MAX_PAYLOAD_BYTES || password.len() > TRAMPOLINE_MAX_PAYLOAD_BYTES {
        return Err(format!(
            "Credential exceeds trampoline buffer limit of {TRAMPOLINE_MAX_PAYLOAD_BYTES} bytes."
        ));
    }
    let dir = std::env::temp_dir();
    #[cfg(windows)]
    {
        let file = dir.join(format!("valonsy-askpass-{}.cmd", uuid::Uuid::new_v4()));
        let sanitize_cmd = |s: &str| s.replace('^', "^^").replace('&', "^&").replace('|', "^|").replace('<', "^<").replace('>', "^>").replace('%', "%%");
        let u = sanitize_cmd(username);
        let p = sanitize_cmd(password);
        let script = format!(
            "@echo off\r\nset PROMPT=%~1\r\necho %PROMPT% | findstr /I \"Username\" >nul\r\nif %errorlevel%==0 (\r\n  echo({u}\r\n) else (\r\n  echo({p}\r\n)\r\n"
        );
        std::fs::write(&file, script).map_err(|e| format!("Failed to create askpass helper: {e}"))?;
        return Ok(file);
    }
    #[cfg(not(windows))]
    {
        let file = dir.join(format!("valonsy-askpass-{}.sh", uuid::Uuid::new_v4()));
        let escaped_user = username.replace('\'', "'\\''");
        let escaped_pass = password.replace('\'', "'\\''");
        let script = format!(
            "#!/bin/sh\ncase \"$1\" in\n  *Username*|*username*) printf '%s\\n' '{escaped_user}' ;;\n  *) printf '%s\\n' '{escaped_pass}' ;;\nesac\n"
        );
        std::fs::write(&file, script).map_err(|e| format!("Failed to create askpass helper: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&file)
                .map_err(|e| e.to_string())?
                .permissions();
            perms.set_mode(0o700);
            std::fs::set_permissions(&file, perms).map_err(|e| e.to_string())?;
        }
        Ok(file)
    }
}

#[tauri::command]
pub async fn get_global_git_config() -> GlobalGitConfig {
    tokio::task::spawn_blocking(|| {
        let user_name = run_git_readonly(None, &["config", "--global", "user.name"])
            .unwrap_or_default()
            .trim()
            .to_string();
        let user_email = run_git_readonly(None, &["config", "--global", "user.email"])
            .unwrap_or_default()
            .trim()
            .to_string();
        let default_branch = run_git_readonly(None, &["config", "--global", "init.defaultBranch"])
            .unwrap_or_else(|_| "main".to_string())
            .trim()
            .to_string();
        let default_branch = if default_branch.is_empty() {
            "main".to_string()
        } else {
            default_branch
        };
        let git_version = run_git_readonly(None, &["--version"])
            .ok()
            .map(|v| v.trim().to_string());

        GlobalGitConfig {
            user_name,
            user_email,
            default_branch,
            git_version,
        }
    })
    .await
    .unwrap_or(GlobalGitConfig {
        user_name: String::new(),
        user_email: String::new(),
        default_branch: "main".to_string(),
        git_version: None,
    })
}

#[tauri::command]
pub async fn set_global_git_config(
    user_name: String,
    user_email: String,
    default_branch: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        if !user_name.trim().is_empty() {
            run_git(None, &["config", "--global", "user.name", user_name.trim()])?;
        }
        if !user_email.trim().is_empty() {
            run_git(None, &["config", "--global", "user.email", user_email.trim()])?;
        }
        if let Some(branch) = default_branch {
            if !branch.trim().is_empty() {
                run_git(
                    None,
                    &["config", "--global", "init.defaultBranch", branch.trim()],
                )?;
            }
        }
        Ok(())
    })
    .await
}

pub fn parse_github_owner(remote_url: &str) -> (Option<String>, bool) {
    let trimmed = remote_url.trim();
    if trimmed.contains("github.com") {
        // https://github.com/owner/repo.git or git@github.com:owner/repo.git
        if let Some(idx) = trimmed.find("github.com") {
            let rest = &trimmed[idx + "github.com".len()..];
            let rest = rest.trim_start_matches([':', '/']);
            let parts: Vec<&str> = rest.split('/').collect();
            if parts.len() >= 2 {
                return (Some(parts[0].to_string()), true);
            }
        }
        return (None, true);
    }
    (None, false)
}

fn resolve_primary_remote(repo_path: &str) -> String {
    if run_git_readonly(Some(repo_path), &["remote", "get-url", "origin"]).is_ok() {
        return "origin".to_string();
    }
    if let Ok(out) = run_git_readonly(Some(repo_path), &["remote"]) {
        if let Some(first) = out.lines().map(str::trim).find(|s| !s.is_empty()) {
            return first.to_string();
        }
    }
    "origin".to_string()
}

fn read_primary_remote_url(repo_path: &str) -> Option<String> {
    let remote = resolve_primary_remote(repo_path);
    run_git_readonly(Some(repo_path), &["remote", "get-url", &remote])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn add_local_repository_sync(path: String) -> Result<RepositoryEntry, String> {
    let p = Path::new(&path);
    if !p.exists() || !p.is_dir() {
        return Err("Selected folder does not exist.".to_string());
    }
    if p.join(".hg").is_dir() {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "hg-repository".to_string());
        return Ok(RepositoryEntry {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            path: p.to_string_lossy().to_string(),
            alias: None,
            remote_url: None,
            owner: None,
            is_github: false,
            is_tutorial: false,
            last_fetched_at: None,
            vcs: "hg".to_string(),
            bookmark_folder: None,
        });
    }
    let toplevel = run_git_readonly(Some(&path), &["rev-parse", "--show-toplevel"])
        .map_err(|_| "This directory does not appear to be a Git or Mercurial repository.".to_string())?;
    let root = toplevel.trim().to_string();
    let name = Path::new(&root)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "repository".to_string());
    let remote_url = read_primary_remote_url(&root);
    let (owner, is_github) = remote_url
        .as_deref()
        .map(parse_github_owner)
        .unwrap_or((None, false));

    Ok(RepositoryEntry {
        id: uuid::Uuid::new_v4().to_string(),
        name,
        path: root,
        alias: None,
        remote_url,
        owner,
        is_github,
        is_tutorial: false,
        last_fetched_at: None,
        vcs: "git".to_string(),
        bookmark_folder: None,
    })
}

#[tauri::command]
pub async fn add_local_repository(path: String) -> Result<RepositoryEntry, String> {
    spawn_blocking_git(move || add_local_repository_sync(path)).await
}

#[tauri::command]
pub async fn initialize_local_git_repository(path: String) -> Result<RepositoryEntry, String> {
    spawn_blocking_git(move || {
        let trimmed = path.trim();
        let p = Path::new(trimmed);
        if !p.exists() || !p.is_dir() {
            return Err("Selected folder does not exist.".to_string());
        }
        if !p.join(".git").exists()
            && run_git(Some(trimmed), &["init", "-b", "main"]).is_err()
        {
            run_git(Some(trimmed), &["init"])?;
        }
        add_local_repository_sync(trimmed.to_string())
    })
    .await
}

#[tauri::command]
pub async fn connect_existing_remote_and_push(
    path: String,
    remote_url: String,
    branch: String,
    merge_unrelated: bool,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<RepositoryEntry, String> {
    spawn_blocking_git(move || {
        let trimmed_url = remote_url.trim();
        if trimmed_url.is_empty() {
            return Err("Please enter or choose your GitHub repository URL.".to_string());
        }
        if trimmed_url.len() > TRAMPOLINE_MAX_PAYLOAD_BYTES {
            return Err(format!(
                "Repository URL exceeds maximum payload length of {TRAMPOLINE_MAX_PAYLOAD_BYTES} bytes."
            ));
        }
        if run_git_readonly(Some(&path), &["rev-parse", "--verify", "HEAD"]).is_err() {
            return Err("Please create at least one commit in Changes first before pushing.".to_string());
        }
        if run_git_readonly(Some(&path), &["remote", "get-url", "origin"]).is_ok() {
            run_git(Some(&path), &["remote", "set-url", "origin", trimmed_url])?;
        } else {
            run_git(Some(&path), &["remote", "add", "origin", trimmed_url])?;
        }
        let target_branch = if branch.trim().is_empty() {
            "main".to_string()
        } else {
            branch.trim().to_string()
        };
        if merge_unrelated {
            run_git_with_auth(
                Some(&path),
                &["fetch", "origin"],
                token.as_deref(),
                username.as_deref(),
                password.as_deref(),
            )?;
            let remote_branch_ref = format!("refs/remotes/origin/{target_branch}");
            if run_git_readonly(Some(&path), &["show-ref", "--verify", "--quiet", &remote_branch_ref]).is_ok() {
                run_git_with_auth(
                    Some(&path),
                    &[
                        "pull",
                        "origin",
                        &target_branch,
                        "--allow-unrelated-histories",
                        "--no-edit",
                    ],
                    token.as_deref(),
                    username.as_deref(),
                    password.as_deref(),
                )?;
            }
        }
        run_git_with_auth(
            Some(&path),
            &["push", "-u", "origin", &target_branch],
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )?;
        add_local_repository_sync(path)
    })
    .await
}

#[tauri::command]
pub async fn create_repository(
    parent_path: String,
    name: String,
    description: String,
    init_readme: bool,
    gitignore_template: String,
    license_name: String,
    default_branch: String,
) -> Result<RepositoryEntry, String> {
    spawn_blocking_git(move || {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err("Repository name cannot be empty.".to_string());
        }
        let repo_dir = Path::new(&parent_path).join(clean_name);
        if repo_dir.exists() {
            let entries = std::fs::read_dir(&repo_dir)
                .map_err(|e| e.to_string())?
                .count();
            if entries > 0 {
                return Err(format!("Folder '{}' already exists and is not empty.", repo_dir.display()));
            }
        } else {
            std::fs::create_dir_all(&repo_dir).map_err(|e| format!("Failed to create folder: {e}"))?;
        }

        let root = repo_dir.to_string_lossy().to_string();
        let branch = if default_branch.trim().is_empty() {
            "main"
        } else {
            default_branch.trim()
        };

        if run_git(Some(&root), &["init", "-b", branch]).is_err() {
            run_git(Some(&root), &["init"])?;
            let _ = run_git(Some(&root), &["checkout", "-b", branch]);
        }

        let mut has_files = false;
        if init_readme {
            let readme = if description.trim().is_empty() {
                format!("# {clean_name}\n")
            } else {
                format!("# {clean_name}\n\n{}\n", description.trim())
            };
            std::fs::write(repo_dir.join("README.md"), readme).map_err(|e| e.to_string())?;
            has_files = true;
        }

        if !gitignore_template.trim().is_empty() && gitignore_template != "None" {
            let content = default_gitignore_for(&gitignore_template);
            std::fs::write(repo_dir.join(".gitignore"), content).map_err(|e| e.to_string())?;
            has_files = true;
        }

        if !license_name.trim().is_empty() && license_name != "None" {
            let license = default_license_text(&license_name);
            std::fs::write(repo_dir.join("LICENSE"), license).map_err(|e| e.to_string())?;
            has_files = true;
        }

        if has_files {
            run_git(Some(&root), &["add", "."])?;
            let _ = run_git(Some(&root), &["commit", "-m", "Initial commit"]);
        }

        Ok(RepositoryEntry {
            id: uuid::Uuid::new_v4().to_string(),
            name: clean_name.to_string(),
            path: root,
            alias: None,
            remote_url: None,
            owner: None,
            is_github: false,
            is_tutorial: false,
            last_fetched_at: None,
            vcs: "git".to_string(),
            bookmark_folder: None,
        })
    })
    .await
}

#[tauri::command]
pub async fn create_tutorial_repository() -> Result<RepositoryEntry, String> {
    spawn_blocking_git(|| {
        let home = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
        let base = home.join("Valonsy-Tutorial");
        if base.exists() {
            let _ = std::fs::remove_dir_all(&base);
        }
        std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
        let root = base.to_string_lossy().to_string();
        if run_git(Some(&root), &["init", "-b", "main"]).is_err() {
            run_git(Some(&root), &["init"])?;
        }
        std::fs::write(
            base.join("README.md"),
            "# Welcome to Valonsy Tutorial\n\nEdit this file or switch branches to practice committing and reviewing diffs.\n",
        )
        .map_err(|e| e.to_string())?;
        run_git(Some(&root), &["add", "README.md"])?;
        run_git(Some(&root), &["commit", "-m", "Initial tutorial commit"])?;
        std::fs::write(
            base.join("README.md"),
            "# Welcome to Valonsy Tutorial\n\nEdit this file or switch branches to practice committing and reviewing diffs.\n\n- Try staging and committing this change!\n",
        )
        .map_err(|e| e.to_string())?;

        Ok(RepositoryEntry {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Valonsy-Tutorial".to_string(),
            path: root,
            alias: None,
            remote_url: None,
            owner: None,
            is_github: false,
            is_tutorial: true,
            last_fetched_at: None,
            vcs: "git".to_string(),
            bookmark_folder: None,
        })
    })
    .await
}

#[tauri::command]
pub async fn clone_repository(
    url: String,
    dest_path: String,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<RepositoryEntry, String> {
    spawn_blocking_git(move || {
        let trimmed_url = url.trim();
        if trimmed_url.is_empty() {
            return Err("Repository URL cannot be empty.".to_string());
        }
        if let Some(parent) = Path::new(&dest_path).parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        run_git_with_auth(
            None,
            &["clone", trimmed_url, &dest_path],
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )?;

        let mut entry = add_local_repository_sync(dest_path)?;
        entry.remote_url = Some(trimmed_url.to_string());
        let (owner, is_github) = parse_github_owner(trimmed_url);
        entry.owner = owner;
        entry.is_github = is_github;
        Ok(entry)
    })
    .await
}

#[tauri::command]
pub async fn get_repo_status(path: String) -> Result<RepoStatus, String> {
    spawn_blocking_git(move || {
        let out = run_git_readonly(
            Some(&path),
            &["status", "--porcelain=v2", "-z", "--branch", "--untracked-files=normal"],
        )?;

        let mut branch = String::from("main");
        let mut detached = false;
        let mut upstream: Option<String> = None;
        let mut ahead = 0i32;
        let mut behind = 0i32;
        let mut changes: Vec<ChangedFile> = Vec::new();
        let mut has_commits = true;

        let mut tokens = out.split('\0');
        while let Some(rec) = tokens.next() {
            if rec.is_empty() {
                continue;
            }
            if let Some(rest) = rec.strip_prefix("# branch.head ") {
                if rest == "(detached)" {
                    detached = true;
                    branch = run_git_readonly(Some(&path), &["rev-parse", "--short", "HEAD"])
                        .unwrap_or_else(|_| "HEAD".to_string())
                        .trim()
                        .to_string();
                } else {
                    branch = rest.to_string();
                }
            } else if rec == "# branch.oid (initial)" {
                has_commits = false;
            } else if let Some(rest) = rec.strip_prefix("# branch.upstream ") {
                upstream = Some(rest.to_string());
            } else if let Some(rest) = rec.strip_prefix("# branch.ab ") {
                for part in rest.split_whitespace() {
                    if let Some(a) = part.strip_prefix('+') {
                        ahead = a.parse().unwrap_or(0);
                    } else if let Some(b) = part.strip_prefix('-') {
                        behind = b.parse().unwrap_or(0);
                    }
                }
            } else if rec.starts_with('#') {
                continue;
            } else if let Some(rest) = rec.strip_prefix("? ") {
                if changes.len() >= MAX_STATUS_CHANGES {
                    continue;
                }
                changes.push(ChangedFile {
                    path: rest.to_string(),
                    old_path: None,
                    status: "added".to_string(),
                    staged: false,
                    unstaged: true,
                });
            } else if rec.starts_with("1 ") || rec.starts_with("2 ") {
                let is_rename = rec.starts_with("2 ");
                let orig_path = if is_rename {
                    tokens.next().map(|s| s.to_string()).filter(|s| !s.is_empty())
                } else {
                    None
                };
                if changes.len() >= MAX_STATUS_CHANGES {
                    continue;
                }
                let max_fields = if is_rename { 10 } else { 9 };
                let parts: Vec<&str> = rec.splitn(max_fields, ' ').collect();
                if parts.len() >= max_fields {
                    let xy = parts[1];
                    let x = xy.chars().next().unwrap_or('.');
                    let y = xy.chars().nth(1).unwrap_or('.');
                    let staged = x != '.';
                    let unstaged = y != '.';
                    let file_path = parts[max_fields - 1].to_string();
                    let status = if x == 'R' || y == 'R' {
                        "renamed"
                    } else if x == 'A' || y == 'A' {
                        "added"
                    } else if x == 'D' || y == 'D' {
                        "deleted"
                    } else if x == 'C' || y == 'C' {
                        "copied"
                    } else {
                        "modified"
                    };
                    changes.push(ChangedFile {
                        path: file_path,
                        old_path: orig_path,
                        status: status.to_string(),
                        staged,
                        unstaged,
                    });
                }
            } else if rec.starts_with("u ") {
                if changes.len() >= MAX_STATUS_CHANGES {
                    continue;
                }
                let parts: Vec<&str> = rec.splitn(11, ' ').collect();
                if parts.len() == 11 {
                    changes.push(ChangedFile {
                        path: parts[10].to_string(),
                        old_path: None,
                        status: "conflicted".to_string(),
                        staged: false,
                        unstaged: true,
                    });
                }
            }
        }

        let git_dir = run_git_readonly(Some(&path), &["rev-parse", "--git-dir"])
            .unwrap_or_else(|_| ".git".to_string())
            .trim()
            .to_string();
        let git_path = Path::new(&path).join(git_dir);
        let operation_in_progress = if git_path.join("rebase-merge").exists()
            || git_path.join("rebase-apply").exists()
        {
            Some("rebase".to_string())
        } else if git_path.join("MERGE_HEAD").exists() {
            Some("merge".to_string())
        } else if git_path.join("CHERRY_PICK_HEAD").exists() {
            Some("cherry-pick".to_string())
        } else if git_path.join("REVERT_HEAD").exists() {
            Some("revert".to_string())
        } else {
            None
        };

        let remote_url = read_primary_remote_url(&path);

        Ok(RepoStatus {
            branch,
            detached,
            upstream,
            ahead,
            behind,
            changes,
            operation_in_progress,
            has_commits,
            remote_url,
        })
    })
    .await
}

fn file_mtime_stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let len = meta.len();
            let nanos = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            format!("{len}:{nanos}")
        }
        Err(_) => "missing".to_string(),
    }
}

#[tauri::command]
pub async fn check_repo_fingerprint(
    path: String,
    last_fingerprint: Option<String>,
    active_file: Option<String>,
    last_active_file_stamp: Option<String>,
) -> Result<RepoWatchFingerprint, String> {
    spawn_blocking_git(move || {
        let start = Instant::now();
        let repo_root = Path::new(&path);
        if !repo_root.exists() {
            return Err("Repository folder no longer exists.".to_string());
        }

        let active_file_stamp = match active_file {
            Some(rel) if !rel.is_empty() => {
                let safe = sanitize_rel_path(&rel)?;
                Some(file_mtime_stamp(&repo_root.join(safe)))
            }
            _ => None,
        };

        let status_out = run_git_readonly(
            Some(&path),
            &["status", "--porcelain=v2", "--branch", "--untracked-files=normal"],
        )?;
        let head_sha = run_git_readonly(Some(&path), &["rev-parse", "HEAD"]).unwrap_or_default();
        let refs_sig = run_git_readonly(
            Some(&path),
            &["for-each-ref", "--format=%(refname):%(objectname:short)", "refs/heads", "refs/remotes"],
        )
        .unwrap_or_default();
        let git_dir_rel = run_git_readonly(Some(&path), &["rev-parse", "--git-dir"])
            .unwrap_or_else(|_| ".git".to_string());
        let git_dir = repo_root.join(git_dir_rel.trim());
        let index_stamp = file_mtime_stamp(&git_dir.join("index"));
        let head_stamp = file_mtime_stamp(&git_dir.join("HEAD"));

        let mut hasher = DefaultHasher::new();
        status_out.hash(&mut hasher);
        head_sha.hash(&mut hasher);
        refs_sig.hash(&mut hasher);
        index_stamp.hash(&mut hasher);
        head_stamp.hash(&mut hasher);
        let fingerprint = format!("{:016x}", hasher.finish());

        let status_changed = match last_fingerprint {
            Some(prev) => prev != fingerprint,
            None => true,
        };
        let active_file_changed = match (&active_file_stamp, &last_active_file_stamp) {
            (Some(curr), Some(prev)) => curr != prev,
            (Some(_), None) => true,
            _ => false,
        };

        Ok(RepoWatchFingerprint {
            status_changed,
            active_file_changed,
            fingerprint,
            active_file_stamp,
            elapsed_ms: start.elapsed().as_millis() as u64,
        })
    })
    .await
}

pub(crate) fn read_added_file_diff(repo_path: &str, file_path: &str) -> Option<FileDiff> {
    let full_file = Path::new(repo_path).join(file_path);
    if let Ok(meta) = std::fs::metadata(&full_file) {
        if meta.is_dir() {
            return Some(FileDiff {
                path: file_path.to_string(),
                is_binary: false,
                is_too_large: false,
                additions: 0,
                deletions: 0,
                hunks: Vec::new(),
                raw_patch: String::new(),
            });
        }
        if meta.len() > MAX_DIFF_BYTES as u64 {
            return Some(FileDiff {
                path: file_path.to_string(),
                is_binary: false,
                is_too_large: true,
                additions: 0,
                deletions: 0,
                hunks: Vec::new(),
                raw_patch: String::new(),
            });
        }
    }
    let bytes = std::fs::read(&full_file).ok()?;
    if bytes.len() > MAX_DIFF_BYTES {
        return Some(FileDiff {
            path: file_path.to_string(),
            is_binary: false,
            is_too_large: true,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_patch: String::new(),
        });
    }
    if bytes.contains(&0) {
        return Some(FileDiff {
            path: file_path.to_string(),
            is_binary: true,
            is_too_large: false,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_patch: String::new(),
        });
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines_vec: Vec<&str> = text.lines().collect();
    if lines_vec.len() > MAX_DIFF_LINES {
        return Some(FileDiff {
            path: file_path.to_string(),
            is_binary: false,
            is_too_large: true,
            additions: lines_vec.len() as u32,
            deletions: 0,
            hunks: Vec::new(),
            raw_patch: String::new(),
        });
    }
    let count = lines_vec.len() as u32;
    let diff_lines: Vec<DiffLine> = lines_vec
        .into_iter()
        .enumerate()
        .map(|(i, l)| DiffLine {
            kind: "add".to_string(),
            old_line: None,
            new_line: Some((i + 1) as u32),
            content: l.to_string(),
        })
        .collect();
    let header = format!("@@ -0,0 +1,{count} @@");
    Some(FileDiff {
        path: file_path.to_string(),
        is_binary: false,
        is_too_large: false,
        additions: count,
        deletions: 0,
        hunks: if count > 0 {
            vec![DiffHunk {
                header,
                old_start: 0,
                old_lines: 0,
                new_start: 1,
                new_lines: count,
                lines: diff_lines,
            }]
        } else {
            Vec::new()
        },
        raw_patch: String::new(),
    })
}

#[tauri::command]
pub async fn get_file_diff(
    path: String,
    file_path: String,
    status: String,
    staged: bool,
    ignore_whitespace: bool,
) -> Result<FileDiff, String> {
    spawn_blocking_git(move || {
        let file_path = sanitize_rel_path(&file_path)?;
        if status == "added" && !staged {
            if let Some(diff) = read_added_file_diff(&path, &file_path) {
                return Ok(diff);
            }
        }

        let mut args = vec!["diff", "--no-color", "-U3"];
        if ignore_whitespace {
            args.push("-w");
        }
        if staged {
            args.push("--cached");
        }
        args.push("--");
        args.push(&file_path);

        let mut raw = run_git_readonly(Some(&path), &args).unwrap_or_default();
        if raw.trim().is_empty() && !staged {
            let mut head_args = vec!["diff", "--no-color", "-U3", "HEAD"];
            if ignore_whitespace {
                head_args.push("-w");
            }
            head_args.push("--");
            head_args.push(&file_path);
            raw = run_git_readonly(Some(&path), &head_args).unwrap_or_default();
        }

        Ok(parse_unified_diff(&file_path, &raw))
    })
    .await
}

pub fn parse_unified_diff(file_path: &str, raw: &str) -> FileDiff {
    if raw.len() > MAX_DIFF_BYTES {
        return FileDiff {
            path: file_path.to_string(),
            is_binary: false,
            is_too_large: true,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_patch: String::new(),
        };
    }
    if raw.contains("Binary files ") || raw.contains("GIT binary patch") {
        return FileDiff {
            path: file_path.to_string(),
            is_binary: true,
            is_too_large: false,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            raw_patch: String::new(),
        };
    }

    let mut hunks: Vec<DiffHunk> = Vec::new();
    let mut current_hunk: Option<DiffHunk> = None;
    let mut old_ln = 0u32;
    let mut new_ln = 0u32;
    let mut additions = 0u32;
    let mut deletions = 0u32;
    let mut total_lines = 0usize;

    for line in raw.lines() {
        total_lines += 1;
        if total_lines > MAX_DIFF_LINES {
            return FileDiff {
                path: file_path.to_string(),
                is_binary: false,
                is_too_large: true,
                additions,
                deletions,
                hunks: Vec::new(),
                raw_patch: String::new(),
            };
        }
        if line.starts_with("@@") {
            if let Some(h) = current_hunk.take() {
                hunks.push(h);
            }
            let (os, ol, ns, nl) = parse_hunk_header(line);
            old_ln = os;
            new_ln = ns;
            current_hunk = Some(DiffHunk {
                header: line.to_string(),
                old_start: os,
                old_lines: ol,
                new_start: ns,
                new_lines: nl,
                lines: Vec::new(),
            });
        } else if let Some(ref mut h) = current_hunk {
            if let Some(rest) = line.strip_prefix('+') {
                additions += 1;
                h.lines.push(DiffLine {
                    kind: "add".to_string(),
                    old_line: None,
                    new_line: Some(new_ln),
                    content: rest.to_string(),
                });
                new_ln += 1;
            } else if let Some(rest) = line.strip_prefix('-') {
                deletions += 1;
                h.lines.push(DiffLine {
                    kind: "delete".to_string(),
                    old_line: Some(old_ln),
                    new_line: None,
                    content: rest.to_string(),
                });
                old_ln += 1;
            } else if let Some(rest) = line.strip_prefix(' ') {
                h.lines.push(DiffLine {
                    kind: "context".to_string(),
                    old_line: Some(old_ln),
                    new_line: Some(new_ln),
                    content: rest.to_string(),
                });
                old_ln += 1;
                new_ln += 1;
            }
        }
    }

    if let Some(h) = current_hunk.take() {
        hunks.push(h);
    }

    FileDiff {
        path: file_path.to_string(),
        is_binary: false,
        is_too_large: false,
        additions,
        deletions,
        hunks,
        raw_patch: String::new(),
    }
}

fn parse_hunk_header(line: &str) -> (u32, u32, u32, u32) {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let parse_range = |s: &str| -> (u32, u32) {
        let s = s.trim_start_matches(['-', '+']);
        let mut sp = s.split(',');
        let start = sp.next().and_then(|v| v.parse().ok()).unwrap_or(1);
        let len = sp.next().and_then(|v| v.parse().ok()).unwrap_or(1);
        (start, len)
    };
    let (os, ol) = parts.get(1).map(|s| parse_range(s)).unwrap_or((1, 0));
    let (ns, nl) = parts.get(2).map(|s| parse_range(s)).unwrap_or((1, 0));
    (os, ol, ns, nl)
}

fn stage_files_sync(path: &str, files: &[String]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "--"];
    let refs: Vec<&str> = files.iter().map(|s| s.as_str()).collect();
    args.extend(refs);
    run_git(Some(path), &args)?;
    Ok(())
}

#[tauri::command]
pub async fn stage_files(path: String, files: Vec<String>) -> Result<(), String> {
    spawn_blocking_git(move || stage_files_sync(&path, &files)).await
}

fn unstage_files_sync(path: &str, files: &[String]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let mut args = vec!["reset", "HEAD", "--"];
    let refs: Vec<&str> = files.iter().map(|s| s.as_str()).collect();
    args.extend(refs);
    if run_git(Some(path), &args).is_err() {
        let mut rm_args = vec!["rm", "--cached", "--"];
        let refs2: Vec<&str> = files.iter().map(|s| s.as_str()).collect();
        rm_args.extend(refs2);
        run_git(Some(path), &rm_args)?;
    }
    Ok(())
}

#[tauri::command]
pub async fn unstage_files(path: String, files: Vec<String>) -> Result<(), String> {
    spawn_blocking_git(move || unstage_files_sync(&path, &files)).await
}

#[tauri::command]
pub async fn discard_changes(path: String, files: Vec<ChangedFile>) -> Result<(), String> {
    spawn_blocking_git(move || {
        for f in files {
            let safe_path = sanitize_rel_path(&f.path)?;
            if f.status == "added" && !f.staged {
                let full = Path::new(&path).join(&safe_path);
                if full.exists() {
                    std::fs::remove_file(full).map_err(|e| e.to_string())?;
                }
            } else {
                let _ = run_git(Some(&path), &["reset", "HEAD", "--", &safe_path]);
                if run_git(Some(&path), &["checkout", "--", &safe_path]).is_err() {
                    let full = Path::new(&path).join(&safe_path);
                    if full.exists() {
                        let _ = std::fs::remove_file(full);
                    }
                }
            }
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn discard_all_changes(path: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let _ = run_git(Some(&path), &["reset", "--hard", "HEAD"]);
        run_git(Some(&path), &["clean", "-fd"])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn commit_changes(
    path: String,
    selected_files: Vec<String>,
    unstage_files: Option<Vec<String>>,
    preserve_index: Option<bool>,
    summary: String,
    description: String,
    co_authors: Vec<String>,
    amend: bool,
    allow_empty: bool,
    no_verify: bool,
    signoff: bool,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let clean_summary = summary.trim();
        if clean_summary.is_empty() {
            return Err("Commit summary is required.".to_string());
        }

        if preserve_index.unwrap_or(false) {
            if let Some(ref to_unstage) = unstage_files {
                unstage_files_sync(&path, to_unstage)?;
            }
            if !selected_files.is_empty() {
                stage_files_sync(&path, &selected_files)?;
            }
        } else if !selected_files.is_empty() {
            let _ = run_git(Some(&path), &["reset", "HEAD"]);
            stage_files_sync(&path, &selected_files)?;
        }

        let mut message = clean_summary.to_string();
        let clean_desc = description.trim();
        if !clean_desc.is_empty() {
            message.push_str("\n\n");
            message.push_str(clean_desc);
        }
        if !co_authors.is_empty() {
            message.push('\n');
            for ca in co_authors {
                if !ca.trim().is_empty() {
                    message.push_str(&format!("\nCo-authored-by: {}", ca.trim()));
                }
            }
        }

        let mut args = vec!["commit", "-m", &message];
        if amend {
            args.push("--amend");
        }
        if allow_empty {
            args.push("--allow-empty");
        }
        if no_verify {
            args.push("--no-verify");
        }
        if signoff {
            args.push("--signoff");
        }

        run_git(Some(&path), &args)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn undo_last_commit(path: String) -> Result<(String, String), String> {
    spawn_blocking_git(move || {
        let msg = run_git_readonly(Some(&path), &["log", "-1", "--pretty=%B"])?;
        run_git(Some(&path), &["reset", "--soft", "HEAD~1"])?;
        let mut lines = msg.lines();
        let summary = lines.next().unwrap_or("").to_string();
        let rest: Vec<&str> = lines.collect();
        let desc = rest.join("\n").trim().to_string();
        Ok((summary, desc))
    })
    .await
}

pub(crate) fn parse_git_log_records(out: &str) -> Vec<CommitInfo> {
    let mut commits = Vec::new();
    for rec in out.split('\x1e') {
        let rec = rec.trim();
        if rec.is_empty() {
            continue;
        }
        let fields: Vec<&str> = rec.split('\x1f').collect();
        if fields.len() >= 9 {
            let refs = fields[7]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let parents = fields[8]
                .split_whitespace()
                .map(|s| s.to_string())
                .collect();
            commits.push(CommitInfo {
                sha: fields[0].to_string(),
                short_sha: fields[1].to_string(),
                summary: fields[2].to_string(),
                body: fields[3].trim().to_string(),
                author_name: fields[4].to_string(),
                author_email: fields[5].to_string(),
                timestamp: fields[6].parse().unwrap_or(0),
                refs,
                parents,
            });
        }
    }
    commits
}

fn get_commit_history_sync(
    path: String,
    limit: Option<u32>,
    branch_ref: Option<String>,
) -> Result<Vec<CommitInfo>, String> {
    let count = limit.unwrap_or(100).to_string();
    let format = "%H%x1f%h%x1f%s%x1f%b%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%P%x1e";
    let pretty_arg = format!("--pretty=format:{format}");
    let mut args = vec!["log", "--date-order", "-n", &count, &pretty_arg];
    let target = branch_ref.unwrap_or_default();
    if target == "__all__" {
        args.push("--all");
    } else if !target.is_empty() {
        args.push(&target);
    }
    let out = match run_git_readonly(Some(&path), &args) {
        Ok(o) => o,
        Err(_) => return Ok(Vec::new()),
    };

    Ok(parse_git_log_records(&out))
}

#[tauri::command]
pub async fn get_commit_history(
    path: String,
    limit: Option<u32>,
    branch_ref: Option<String>,
) -> Result<Vec<CommitInfo>, String> {
    spawn_blocking_git(move || get_commit_history_sync(path, limit, branch_ref)).await
}

#[tauri::command]
pub async fn get_commit_files(path: String, sha: String) -> Result<Vec<CommitFileChange>, String> {
    spawn_blocking_git(move || {
        let out = run_git_readonly(
            Some(&path),
            &["diff-tree", "--no-commit-id", "--name-status", "-z", "-r", "--root", &sha],
        )?;
        let mut files = Vec::new();
        let mut tokens = out.split('\0');
        while let Some(status_tok) = tokens.next() {
            if status_tok.is_empty() || files.len() >= MAX_STATUS_CHANGES {
                break;
            }
            let code = status_tok.chars().next().unwrap_or('M');
            let status = match code {
                'A' => "added",
                'D' => "deleted",
                'R' => "renamed",
                'C' => "copied",
                _ => "modified",
            };
            let Some(first_path) = tokens.next() else {
                break;
            };
            let (file_path, old_path) = if matches!(code, 'R' | 'C') {
                let Some(new_path) = tokens.next() else {
                    break;
                };
                (new_path.to_string(), Some(first_path.to_string()))
            } else {
                (first_path.to_string(), None)
            };
            files.push(CommitFileChange {
                path: file_path,
                old_path,
                status: status.to_string(),
            });
        }
        Ok(files)
    })
    .await
}

#[tauri::command]
pub async fn get_commit_file_diff(
    path: String,
    sha: String,
    file_path: String,
    ignore_whitespace: bool,
) -> Result<FileDiff, String> {
    spawn_blocking_git(move || {
        let mut args = vec!["show", "--no-color", "--format=", "-U3"];
        if ignore_whitespace {
            args.push("-w");
        }
        args.push(&sha);
        args.push("--");
        args.push(&file_path);
        let raw = run_git_readonly(Some(&path), &args).unwrap_or_default();
        Ok(parse_unified_diff(&file_path, &raw))
    })
    .await
}

#[tauri::command]
pub async fn revert_commit(path: String, sha: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["revert", "--no-edit", &sha])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn cherry_pick_commit(path: String, sha: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["cherry-pick", &sha])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn checkout_commit(path: String, sha: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["checkout", &sha])?;
        Ok(())
    })
    .await
}

fn list_branches_sync(path: &str) -> Result<Vec<BranchInfo>, String> {
    let format = "%(HEAD)%1f%(refname:short)%1f%(refname)%1f%(upstream:short)%1f%(objectname:short)%1f%(committerdate:unix)%1f%(authorname)";
    let fmt_arg = format!("--format={format}");
    let out = run_git_readonly(
        Some(path),
        &["for-each-ref", "--sort=-committerdate", &fmt_arg, "refs/heads", "refs/remotes"],
    )
    .unwrap_or_default();

    let mut branches = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for line in out.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\x1f').collect();
        if fields.len() >= 6 {
            let full_ref = fields[2];
            if full_ref.ends_with("/HEAD") || full_ref == "refs/stash" {
                continue;
            }
            let is_remote = full_ref.starts_with("refs/remotes/");
            let name = fields[1].trim().to_string();
            if name.is_empty() || !seen.insert((is_remote, name.clone())) {
                continue;
            }
            branches.push(BranchInfo {
                name,
                is_remote,
                is_current: fields[0].trim() == "*",
                upstream: if fields[3].trim().is_empty() {
                    None
                } else {
                    Some(fields[3].trim().to_string())
                },
                last_commit_sha: fields[4].trim().to_string(),
                last_commit_timestamp: fields[5].trim().parse().unwrap_or(0),
                last_commit_author: fields.get(6).map(|s| s.trim()).unwrap_or("").to_string(),
            });
        }
    }
    // Fallback for unborn HEAD on a newly initialized repository with zero commits yet
    if !branches.iter().any(|b| !b.is_remote && b.is_current) {
        if let Ok(sym) = run_git_readonly(Some(path), &["symbolic-ref", "--short", "HEAD"]) {
            let sym = sym.trim().to_string();
            if !sym.is_empty() && seen.insert((false, sym.clone())) {
                branches.insert(
                    0,
                    BranchInfo {
                        name: sym,
                        is_remote: false,
                        is_current: true,
                        upstream: None,
                        last_commit_sha: String::new(),
                        last_commit_timestamp: 0,
                        last_commit_author: String::new(),
                    },
                );
            }
        }
    }
    Ok(branches)
}

#[tauri::command]
pub async fn list_branches(path: String) -> Result<Vec<BranchInfo>, String> {
    spawn_blocking_git(move || list_branches_sync(&path)).await
}

#[tauri::command]
pub async fn create_branch(
    path: String,
    name: String,
    start_point: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let clean = name.trim();
        if clean.is_empty() {
            return Err("Branch name cannot be empty.".to_string());
        }
        if clean.len() > TRAMPOLINE_MAX_PAYLOAD_BYTES {
            return Err(format!(
                "Branch name exceeds maximum buffer length of {TRAMPOLINE_MAX_PAYLOAD_BYTES} bytes."
            ));
        }
        let mut args = vec!["checkout", "-b", clean];
        let sp = start_point.unwrap_or_default();
        if !sp.trim().is_empty() {
            args.push(sp.trim());
        }
        run_git(Some(&path), &args)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn checkout_branch(path: String, name: String, stash_changes: bool) -> Result<(), String> {
    spawn_blocking_git(move || {
        if stash_changes {
            let _ = run_git(
                Some(&path),
                &["stash", "push", "-u", "-m", &format!("Desktop stash before switching to {name}")],
            );
        }
        if let Some(local) = name.strip_prefix("origin/") {
            if run_git_readonly(Some(&path), &["show-ref", "--verify", &format!("refs/heads/{local}")]).is_ok() {
                run_git(Some(&path), &["checkout", local])?;
            } else {
                run_git(Some(&path), &["checkout", "-b", local, &name])?;
            }
        } else {
            run_git(Some(&path), &["checkout", &name])?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn rename_branch(path: String, old_name: String, new_name: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["branch", "-m", &old_name, new_name.trim()])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn delete_branch(path: String, name: String, force: bool) -> Result<(), String> {
    spawn_blocking_git(move || {
        let flag = if force { "-D" } else { "-d" };
        run_git(Some(&path), &["branch", flag, &name])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn merge_branch(path: String, branch: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["merge", &branch])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn squash_and_merge_branch(path: String, branch: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["merge", "--squash", &branch])?;
        let msg = format!("Squash merge branch '{branch}'");
        run_git(Some(&path), &["commit", "-m", &msg])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn rebase_branch(path: String, upstream: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["rebase", &upstream])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn abort_git_operation(path: String, op: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        match op.as_str() {
            "merge" => run_git(Some(&path), &["merge", "--abort"])?,
            "rebase" => run_git(Some(&path), &["rebase", "--abort"])?,
            "cherry-pick" => run_git(Some(&path), &["cherry-pick", "--abort"])?,
            "revert" => run_git(Some(&path), &["revert", "--abort"])?,
            _ => return Err("No operation to abort.".to_string()),
        };
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn continue_git_operation(path: String, op: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        match op.as_str() {
            "merge" => run_git(Some(&path), &["commit", "--no-edit"])?,
            "rebase" => run_git(Some(&path), &["rebase", "--continue"])?,
            "cherry-pick" => run_git(Some(&path), &["cherry-pick", "--continue"])?,
            "revert" => run_git(Some(&path), &["revert", "--continue"])?,
            _ => return Err("No operation to continue.".to_string()),
        };
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn compare_branches(path: String, base: String, head: String) -> Result<Vec<CommitInfo>, String> {
    spawn_blocking_git(move || {
        let range = format!("{base}..{head}");
        get_commit_history_sync(path, Some(100), Some(range))
    })
    .await
}

#[tauri::command]
pub async fn fetch_origin(
    path: String,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let remote = resolve_primary_remote(&path);
        run_git_with_auth(
            Some(&path),
            &["fetch", "--prune", &remote],
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn pull_origin(
    path: String,
    strategy: Option<String>,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let remote = resolve_primary_remote(&path);
        let args: Vec<&str> = match strategy.as_deref() {
            Some("rebase") => vec!["pull", "--rebase", &remote],
            Some("merge") => vec!["pull", "--no-rebase", &remote],
            Some("ff-only") => vec!["pull", "--ff-only", &remote],
            _ => vec!["pull", &remote],
        };
        run_git_with_auth(
            Some(&path),
            &args,
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn push_origin(
    path: String,
    branch: String,
    force: bool,
    set_upstream: bool,
    token: Option<String>,
    username: Option<String>,
    password: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let remote = resolve_primary_remote(&path);
        let mut args = vec!["push"];
        if force {
            args.push("--force-with-lease");
        }
        if set_upstream {
            args.push("-u");
        }
        args.push(&remote);
        args.push(&branch);
        run_git_with_auth(
            Some(&path),
            &args,
            token.as_deref(),
            username.as_deref(),
            password.as_deref(),
        )?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn list_stashes(path: String) -> Result<Vec<StashInfo>, String> {
    spawn_blocking_git(move || {
        let out = run_git_readonly(
            Some(&path),
            &["stash", "list", "--pretty=format:%gd%x1f%gs%x1f%H%x1f%at"],
        )
        .unwrap_or_default();
        let mut stashes = Vec::new();
        for (idx, line) in out.lines().take(MAX_STASHES).enumerate() {
            let fields: Vec<&str> = line.split('\x1f').collect();
            if fields.len() >= 4 {
                let name = fields[0].to_string();
                let msg = fields[1].to_string();
                let branch = msg
                    .strip_prefix("WIP on ")
                    .or_else(|| msg.strip_prefix("On "))
                    .and_then(|s| s.split(':').next())
                    .unwrap_or("main")
                    .to_string();
                let files_out = run_git_readonly(
                    Some(&path),
                    &["stash", "show", "--name-only", &name],
                )
                .unwrap_or_default();
                let files: Vec<String> = files_out.lines().map(|s| s.to_string()).collect();
                stashes.push(StashInfo {
                    index: idx as u32,
                    name,
                    branch,
                    message: msg,
                    sha: fields[2].to_string(),
                    timestamp: fields[3].parse().unwrap_or(0),
                    files,
                });
            }
        }
        Ok(stashes)
    })
    .await
}

#[tauri::command]
pub async fn stash_all_changes(path: String, message: Option<String>) -> Result<(), String> {
    spawn_blocking_git(move || {
        let mut args = vec!["stash", "push", "-u"];
        let msg = message.unwrap_or_default();
        if !msg.trim().is_empty() {
            args.push("-m");
            args.push(msg.trim());
        }
        run_git(Some(&path), &args)?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn pop_stash(path: String, stash_ref: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["stash", "pop", &stash_ref])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn drop_stash(path: String, stash_ref: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["stash", "drop", &stash_ref])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_stash_file_diff(
    path: String,
    stash_ref: String,
    file_path: String,
) -> Result<FileDiff, String> {
    spawn_blocking_git(move || {
        let raw = run_git_readonly(
            Some(&path),
            &["stash", "show", "-p", "--no-color", &stash_ref, "--", &file_path],
        )
        .unwrap_or_default();
        Ok(parse_unified_diff(&file_path, &raw))
    })
    .await
}

#[tauri::command]
pub async fn create_tag(path: String, name: String, target_sha: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["tag", name.trim(), &target_sha])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn delete_tag(path: String, name: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["tag", "-d", &name])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_repo_settings(path: String) -> Result<RepoSettingsInfo, String> {
    spawn_blocking_git(move || {
        let remote_name = resolve_primary_remote(&path);
        let remote_url = run_git_readonly(Some(&path), &["remote", "get-url", &remote_name])
            .unwrap_or_default()
            .trim()
            .to_string();
        let gitignore_path = Path::new(&path).join(".gitignore");
        let gitignore_content = std::fs::read_to_string(gitignore_path).unwrap_or_default();
        Ok(RepoSettingsInfo {
            remote_name,
            remote_url,
            gitignore_content,
        })
    })
    .await
}

#[tauri::command]
pub async fn save_repo_settings(
    path: String,
    remote_url: String,
    gitignore_content: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let remote_name = resolve_primary_remote(&path);
        let trimmed = remote_url.trim();
        if trimmed.is_empty() {
            let _ = run_git(Some(&path), &["remote", "remove", &remote_name]);
        } else if run_git_readonly(Some(&path), &["remote", "get-url", &remote_name]).is_ok() {
            run_git(Some(&path), &["remote", "set-url", &remote_name, trimmed])?;
        } else {
            run_git(Some(&path), &["remote", "add", &remote_name, trimmed])?;
        }
        if let Some(content) = gitignore_content {
            let gitignore_path = Path::new(&path).join(".gitignore");
            if !content.is_empty() || gitignore_path.exists() {
                std::fs::write(gitignore_path, content).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })
    .await
}

fn default_gitignore_for(template: &str) -> &'static str {
    match template {
        "Node" => "node_modules/\ndist/\n.env\nnpm-debug.log*\n",
        "Rust" => "target/\n**/*.rs.bk\nCargo.lock\n",
        "Python" => "__pycache__/\n*.py[cod]\n.venv/\nvenv/\ndist/\n*.egg-info/\n",
        "Go" => "*.exe\n*.test\n*.out\nvendor/\n",
        "Java" => "*.class\n*.jar\ntarget/\nbuild/\n.gradle/\n",
        "C++" => "build/\n*.o\n*.obj\n*.so\n*.a\n",
        _ => ".DS_Store\n",
    }
}

fn default_license_text(name: &str) -> &'static str {
    match name {
        "MIT" => "MIT License\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the \"Software\"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software.\n",
        "Apache-2.0" => "Apache License\nVersion 2.0, January 2004\nhttp://www.apache.org/licenses/\n",
        "GPL-3.0" => "GNU GENERAL PUBLIC LICENSE\nVersion 3, 29 June 2007\n",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_branches_includes_all_branches_after_creating_new_branch() {
        let dir = std::env::temp_dir().join(format!("valonsy-branch-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_string_lossy().to_string();

        run_git(Some(&path), &["init", "-b", "main"]).unwrap();
        run_git(Some(&path), &["config", "user.name", "Test User"]).unwrap();
        run_git(Some(&path), &["config", "user.email", "test@example.com"]).unwrap();
        std::fs::write(dir.join("README.md"), "# Test\n").unwrap();
        run_git(Some(&path), &["add", "."]).unwrap();
        run_git(Some(&path), &["commit", "-m", "Initial commit"]).unwrap();
        run_git(Some(&path), &["checkout", "-b", "feature/test"]).unwrap();

        let branches = list_branches_sync(&path).unwrap();
        assert!(branches.iter().any(|b| !b.is_remote && b.name == "main" && !b.is_current));
        assert!(branches.iter().any(|b| !b.is_remote && b.name == "feature/test" && b.is_current));

        run_git(Some(&path), &["checkout", "main"]).unwrap();
        let after = list_branches_sync(&path).unwrap();
        assert!(after.iter().any(|b| !b.is_remote && b.name == "main" && b.is_current));
        assert!(after.iter().any(|b| !b.is_remote && b.name == "feature/test" && !b.is_current));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
