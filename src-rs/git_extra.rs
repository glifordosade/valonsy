use crate::git::{parse_git_log_records, run_git, run_git_readonly, sanitize_rel_path, spawn_blocking_git};
use crate::models::{
    BlameLine, CommitInfo, GitFlowStatus, LfsFileInfo, LfsStatus, RebaseTodoItem, RemoteInfo,
    SubmoduleInfo, SubtreeEntry,
};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const LOG_FORMAT: &str = "%H%x1f%h%x1f%s%x1f%b%x1f%an%x1f%ae%x1f%at%x1f%D%x1f%P%x1e";

fn write_temp_script(prefix: &str, body: &str) -> Result<PathBuf, String> {
    let ext = if cfg!(windows) { "cmd" } else { "sh" };
    let p = std::env::temp_dir().join(format!("{prefix}-{}.{ext}", uuid::Uuid::new_v4()));
    std::fs::write(&p, body).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(&p).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o700);
        std::fs::set_permissions(&p, perms).map_err(|e| e.to_string())?;
    }
    Ok(p)
}

fn read_git_config_key(repo_path: &str, key: &str, default_val: &str) -> String {
    run_git_readonly(Some(repo_path), &["config", "--get", key])
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_val.to_string())
}

#[tauri::command]
pub async fn search_commit_history(
    path: String,
    query: Option<String>,
    author: Option<String>,
    file_path: Option<String>,
    since: Option<String>,
    until: Option<String>,
    branch_ref: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<CommitInfo>, String> {
    spawn_blocking_git(move || {
        let count = limit.unwrap_or(150).to_string();
        let pretty = format!("--pretty=format:{LOG_FORMAT}");
        let mut owned: Vec<String> = vec![
            "log".into(),
            "--date-order".into(),
            "-n".into(),
            count,
            pretty,
        ];
        if let Some(q) = query.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            owned.push("--regexp-ignore-case".into());
            owned.push(format!("--grep={q}"));
        }
        if let Some(a) = author.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            owned.push("--regexp-ignore-case".into());
            owned.push(format!("--author={a}"));
        }
        if let Some(s) = since.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            owned.push(format!("--since={s}"));
        }
        if let Some(u) = until.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            owned.push(format!("--until={u}"));
        }
        let clean_file = match file_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(fp) => {
                owned.push("--follow".into());
                Some(sanitize_rel_path(fp)?)
            }
            None => None,
        };
        if let Some(br) = branch_ref.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            owned.push(br.to_string());
        }
        if let Some(fp) = clean_file {
            owned.push("--".into());
            owned.push(fp);
        }
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let out = run_git_readonly(Some(&path), &refs).unwrap_or_default();
        Ok(parse_git_log_records(&out))
    })
    .await
}

#[tauri::command]
pub async fn reset_to_commit(path: String, sha: String, mode: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let flag = match mode.as_str() {
            "soft" => "--soft",
            "mixed" => "--mixed",
            "hard" => "--hard",
            _ => return Err("Unsupported reset mode".to_string()),
        };
        run_git(Some(&path), &["reset", flag, &sha])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_file_history(
    path: String,
    file_path: String,
    limit: Option<u32>,
) -> Result<Vec<CommitInfo>, String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let count = limit.unwrap_or(100).to_string();
        let pretty = format!("--pretty=format:{LOG_FORMAT}");
        let out = run_git_readonly(
            Some(&path),
            &["log", "--follow", "-n", &count, &pretty, "--", &rel],
        )?;
        Ok(parse_git_log_records(&out))
    })
    .await
}

#[tauri::command]
pub async fn get_file_blame(
    path: String,
    file_path: String,
    rev: Option<String>,
) -> Result<Vec<BlameLine>, String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let mut args = vec!["blame", "--line-porcelain"];
        let r = rev.unwrap_or_default();
        if !r.trim().is_empty() {
            args.push(r.trim());
        }
        args.push("--");
        args.push(&rel);
        let raw = run_git_readonly(Some(&path), &args)?;

        #[derive(Default, Clone)]
        struct CommitMeta {
            author: String,
            timestamp: i64,
            summary: String,
        }

        let mut cache: HashMap<String, CommitMeta> = HashMap::new();
        let mut result = Vec::new();
        let mut lines = raw.lines();

        while let Some(header) = lines.next() {
            let mut parts = header.split_whitespace();
            let Some(sha) = parts.next() else { continue };
            let _orig_ln = parts.next();
            let final_ln: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            if sha.len() < 7 {
                continue;
            }
            let mut meta = cache.get(sha).cloned().unwrap_or_default();
            let mut code_line = String::new();
            for line in lines.by_ref() {
                if let Some(content) = line.strip_prefix('\t') {
                    code_line = content.to_string();
                    break;
                }
                if let Some(a) = line.strip_prefix("author ") {
                    meta.author = a.to_string();
                } else if let Some(ts) = line.strip_prefix("author-time ") {
                    meta.timestamp = ts.parse().unwrap_or(0);
                } else if let Some(sum) = line.strip_prefix("summary ") {
                    meta.summary = sum.to_string();
                }
            }
            cache.insert(sha.to_string(), meta.clone());
            result.push(BlameLine {
                line_number: final_ln,
                sha: sha.to_string(),
                short_sha: sha.chars().take(7).collect(),
                author: meta.author,
                timestamp: meta.timestamp,
                summary: meta.summary,
                content: code_line,
            });
        }
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn get_rebase_commits(path: String, onto_sha: String) -> Result<Vec<CommitInfo>, String> {
    spawn_blocking_git(move || {
        let range = format!("{onto_sha}..HEAD");
        let pretty = format!("--pretty=format:{LOG_FORMAT}");
        let out = run_git_readonly(Some(&path), &["log", "--reverse", &pretty, &range])?;
        Ok(parse_git_log_records(&out))
    })
    .await
}

#[tauri::command]
pub async fn run_interactive_rebase(
    path: String,
    onto_sha: String,
    items: Vec<RebaseTodoItem>,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        if items.is_empty() {
            return Err("No commits selected for interactive rebase.".to_string());
        }
        let mut todo_lines = Vec::new();
        let mut messages: Vec<(String, String)> = Vec::new();
        for item in &items {
            let act = match item.action.as_str() {
                "pick" | "reword" | "edit" | "squash" | "fixup" | "drop" => item.action.as_str(),
                _ => return Err(format!("Invalid rebase action: {}", item.action)),
            };
            let resolved_sha = run_git_readonly(Some(&path), &["rev-parse", "--verify", item.sha.trim()])
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|_| item.sha.trim().to_string());
            todo_lines.push(format!("{act} {resolved_sha}"));
            if act == "reword" {
                let msg = item.new_message.clone().unwrap_or_default();
                let trimmed = msg.trim();
                if trimmed.is_empty() {
                    let short: String = resolved_sha.chars().take(7).collect();
                    return Err(format!(
                        "A new commit message is required for 'reword' on commit {short}."
                    ));
                }
                messages.push((resolved_sha, trimmed.to_string()));
            }
        }
        let todo_path = std::env::temp_dir().join(format!("valonsy-todo-{}.txt", uuid::Uuid::new_v4()));
        std::fs::write(&todo_path, todo_lines.join("\n") + "\n").map_err(|e| e.to_string())?;

        let seq_body = if cfg!(windows) {
            let todo_win = todo_path.to_string_lossy();
            format!("@echo off\r\ncopy /Y \"{todo_win}\" \"%~1\" >nul\r\n")
        } else {
            let todo_esc = todo_path.to_string_lossy().replace('\'', "'\\''");
            format!("#!/bin/sh\ncp '{todo_esc}' \"$1\"\n")
        };
        let seq_script = write_temp_script("valonsy-seq-ed", &seq_body)?;

        let mut msg_script = None;
        if !messages.is_empty() {
            let queue_dir = std::env::temp_dir().join(format!("valonsy-msgs-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&queue_dir).map_err(|e| e.to_string())?;
            for (sha, m) in &messages {
                let mp = queue_dir.join(format!("{sha}.txt"));
                std::fs::write(&mp, m).map_err(|e| e.to_string())?;
            }
            let ed_body = if cfg!(windows) {
                let qd_win = queue_dir.to_string_lossy();
                format!(
                    "@echo off\r\nsetlocal enabledelayedexpansion\r\nset \"donefile=\"\r\nfor /f \"delims=\" %%p in ('git rev-parse --git-path rebase-merge/done 2^>nul') do set \"donefile=%%p\"\r\nif defined donefile if exist \"%donefile%\" (\r\n  for /f \"usebackq tokens=1,2\" %%a in (\"%donefile%\") do (\r\n    set \"act=%%a\"\r\n    set \"sha=%%b\"\r\n  )\r\n  if /I \"!act!\"==\"reword\" if exist \"{qd_win}\\!sha!.txt\" copy /Y \"{qd_win}\\!sha!.txt\" \"%~1\" >nul\r\n)\r\n"
                )
            } else {
                let qd = queue_dir.to_string_lossy().replace('\'', "'\\''");
                format!(
                    "#!/bin/sh\ndone_file=$(git rev-parse --git-path rebase-merge/done 2>/dev/null)\nif [ -n \"$done_file\" ] && [ -f \"$done_file\" ]; then\n  last_line=$(tail -n 1 \"$done_file\")\n  act=$(printf '%s' \"$last_line\" | awk '{{print $1}}')\n  sha=$(printf '%s' \"$last_line\" | awk '{{print $2}}')\n  if [ \"$act\" = \"reword\" ] && [ -n \"$sha\" ] && [ -f '{qd}/'\"$sha\"'.txt' ]; then\n    cp '{qd}/'\"$sha\"'.txt' \"$1\"\n  fi\nfi\n"
                )
            };
            let ed_script = write_temp_script("valonsy-msg-ed", &ed_body)?;
            msg_script = Some((ed_script, queue_dir));
        }

        let mut cmd = crate::process_log::hidden_command("git");
        cmd.current_dir(&path)
            .stdin(Stdio::null())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_SEQUENCE_EDITOR", &seq_script);
        if let Some((ref ed, _)) = msg_script {
            cmd.env("GIT_EDITOR", ed);
        } else {
            cmd.env("GIT_EDITOR", "true");
        }
        if onto_sha == "--root" {
            cmd.args(["rebase", "-i", "--root"]);
        } else {
            cmd.args(["rebase", "-i", &onto_sha]);
        }

        let out = cmd.output().map_err(|e| e.to_string());
        let _ = std::fs::remove_file(&todo_path);
        let _ = std::fs::remove_file(&seq_script);
        if let Some((ed, qd)) = msg_script {
            let _ = std::fs::remove_file(ed);
            let _ = std::fs::remove_dir_all(qd);
        }
        let out = out?;
        if out.status.success() {
            Ok("Interactive rebase completed.".to_string())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            Err(if !stderr.is_empty() { stderr } else { stdout })
        }
    })
    .await
}

#[tauri::command]
pub async fn get_git_flow_status(path: String) -> Result<GitFlowStatus, String> {
    spawn_blocking_git(move || {
        let master = read_git_config_key(&path, "gitflow.branch.master", "");
        let develop = read_git_config_key(&path, "gitflow.branch.develop", "");
        let initialized = !master.is_empty() && !develop.is_empty();
        let has_cli = run_git_readonly(Some(&path), &["flow", "version"]).is_ok();
        let current = run_git_readonly(Some(&path), &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_else(|_| "HEAD".into())
            .trim()
            .to_string();

        Ok(GitFlowStatus {
            initialized,
            has_git_flow_cli: has_cli,
            master_branch: if master.is_empty() { "main".into() } else { master },
            develop_branch: if develop.is_empty() { "develop".into() } else { develop },
            feature_prefix: read_git_config_key(&path, "gitflow.prefix.feature", "feature/"),
            release_prefix: read_git_config_key(&path, "gitflow.prefix.release", "release/"),
            hotfix_prefix: read_git_config_key(&path, "gitflow.prefix.hotfix", "hotfix/"),
            version_prefix: read_git_config_key(&path, "gitflow.prefix.versiontag", ""),
            current_branch: current,
        })
    })
    .await
}

#[tauri::command]
pub async fn init_git_flow(
    path: String,
    master_branch: String,
    develop_branch: String,
    feature_prefix: String,
    release_prefix: String,
    hotfix_prefix: String,
    version_prefix: String,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let m = master_branch.trim();
        let d = develop_branch.trim();
        if m.is_empty() || d.is_empty() {
            return Err("Master and develop branch names are required.".into());
        }
        run_git(Some(&path), &["config", "gitflow.branch.master", m])?;
        run_git(Some(&path), &["config", "gitflow.branch.develop", d])?;
        run_git(Some(&path), &["config", "gitflow.prefix.feature", feature_prefix.trim()])?;
        run_git(Some(&path), &["config", "gitflow.prefix.release", release_prefix.trim()])?;
        run_git(Some(&path), &["config", "gitflow.prefix.hotfix", hotfix_prefix.trim()])?;
        run_git(Some(&path), &["config", "gitflow.prefix.versiontag", version_prefix.trim()])?;

        let has_master = run_git_readonly(Some(&path), &["show-ref", "--verify", &format!("refs/heads/{m}")]).is_ok();
        if !has_master {
            run_git(Some(&path), &["branch", m])?;
        }
        let has_dev = run_git_readonly(Some(&path), &["show-ref", "--verify", &format!("refs/heads/{d}")]).is_ok();
        if !has_dev {
            run_git(Some(&path), &["checkout", "-b", d, m])?;
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn git_flow_start(path: String, kind: String, name: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err("Name is required.".into());
        }
        let master = read_git_config_key(&path, "gitflow.branch.master", "main");
        let develop = read_git_config_key(&path, "gitflow.branch.develop", "develop");
        let (prefix, base) = match kind.as_str() {
            "feature" => (read_git_config_key(&path, "gitflow.prefix.feature", "feature/"), develop),
            "release" => (read_git_config_key(&path, "gitflow.prefix.release", "release/"), develop),
            "hotfix" => (read_git_config_key(&path, "gitflow.prefix.hotfix", "hotfix/"), master),
            _ => return Err("Invalid Git Flow type.".into()),
        };
        let branch_name = format!("{prefix}{clean_name}");
        run_git(Some(&path), &["checkout", "-b", &branch_name, &base])?;
        Ok(branch_name)
    })
    .await
}

#[tauri::command]
pub async fn git_flow_finish(
    path: String,
    kind: String,
    name: String,
    delete_branch: bool,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let clean_name = name.trim();
        let master = read_git_config_key(&path, "gitflow.branch.master", "main");
        let develop = read_git_config_key(&path, "gitflow.branch.develop", "develop");
        let version_prefix = read_git_config_key(&path, "gitflow.prefix.versiontag", "");
        let prefix = match kind.as_str() {
            "feature" => read_git_config_key(&path, "gitflow.prefix.feature", "feature/"),
            "release" => read_git_config_key(&path, "gitflow.prefix.release", "release/"),
            "hotfix" => read_git_config_key(&path, "gitflow.prefix.hotfix", "hotfix/"),
            _ => return Err("Invalid Git Flow type.".into()),
        };
        let branch_name = if clean_name.starts_with(&prefix) {
            clean_name.to_string()
        } else {
            format!("{prefix}{clean_name}")
        };
        let short_name = branch_name.strip_prefix(&prefix).unwrap_or(clean_name);

        if kind == "feature" {
            run_git(Some(&path), &["checkout", &develop])?;
            run_git(Some(&path), &["merge", "--no-ff", &branch_name])?;
        } else {
            run_git(Some(&path), &["checkout", &master])?;
            run_git(Some(&path), &["merge", "--no-ff", &branch_name])?;
            let tag_name = format!("{version_prefix}{short_name}");
            let tag_msg = format!("Tagging {kind} {tag_name}");
            let _ = run_git(Some(&path), &["tag", "-a", &tag_name, "-m", &tag_msg]);
            run_git(Some(&path), &["checkout", &develop])?;
            run_git(Some(&path), &["merge", "--no-ff", &branch_name])?;
        }
        if delete_branch {
            let _ = run_git(Some(&path), &["branch", "-d", &branch_name]);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn get_lfs_status(path: String) -> Result<LfsStatus, String> {
    spawn_blocking_git(move || {
        let ver_out = run_git_readonly(Some(&path), &["lfs", "version"]);
        let installed = ver_out.is_ok();
        let version = ver_out.ok().map(|v| v.lines().next().unwrap_or("").trim().to_string());

        let attrs_path = Path::new(&path).join(".gitattributes");
        let mut patterns = Vec::new();
        if let Ok(attrs) = std::fs::read_to_string(&attrs_path) {
            for line in attrs.lines() {
                let t = line.trim();
                if t.contains("filter=lfs") {
                    if let Some(pat) = t.split_whitespace().next() {
                        patterns.push(pat.to_string());
                    }
                }
            }
        }

        let mut files = Vec::new();
        if installed {
            if let Ok(ls) = run_git_readonly(Some(&path), &["lfs", "ls-files", "-l"]) {
                for line in ls.lines().take(500) {
                    let parts: Vec<&str> = line.split_whitespace().collect();
                    if parts.len() >= 3 {
                        let oid = parts[0].to_string();
                        let pointer = parts[1] == "-";
                        let fp = parts[2..].join(" ");
                        files.push(LfsFileInfo { oid, path: fp, pointer });
                    }
                }
            }
        }
        let initialized = !patterns.is_empty() || Path::new(&path).join(".git/lfs").exists();
        Ok(LfsStatus {
            installed,
            version,
            initialized,
            tracked_patterns: patterns,
            files,
        })
    })
    .await
}

#[tauri::command]
pub async fn lfs_install(path: String) -> Result<String, String> {
    spawn_blocking_git(move || run_git(Some(&path), &["lfs", "install"])).await
}

#[tauri::command]
pub async fn lfs_track(path: String, pattern: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        let pat = pattern.trim();
        if pat.is_empty() {
            return Err("Pattern is required.".into());
        }
        let out = run_git(Some(&path), &["lfs", "track", pat])?;
        let _ = run_git(Some(&path), &["add", ".gitattributes"]);
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn lfs_untrack(path: String, pattern: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        let pat = pattern.trim();
        run_git(Some(&path), &["lfs", "untrack", pat])
    })
    .await
}

#[tauri::command]
pub async fn lfs_action(path: String, action: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        let sub = match action.as_str() {
            "fetch" => "fetch",
            "pull" => "pull",
            "prune" => "prune",
            "checkout" => "checkout",
            _ => return Err("Unsupported LFS action.".into()),
        };
        run_git(Some(&path), &["lfs", sub])
    })
    .await
}

#[tauri::command]
pub async fn list_submodules(path: String) -> Result<Vec<SubmoduleInfo>, String> {
    spawn_blocking_git(move || {
        let out = run_git_readonly(Some(&path), &["submodule", "status"]).unwrap_or_default();
        let mut urls: HashMap<String, String> = HashMap::new();
        if let Ok(cfg) = run_git_readonly(
            Some(&path),
            &["config", "--file", ".gitmodules", "--get-regexp", r"^submodule\..*\.url$"],
        ) {
            for line in cfg.lines() {
                let mut sp = line.splitn(2, ' ');
                if let (Some(k), Some(v)) = (sp.next(), sp.next()) {
                    if let Some(name) = k.strip_prefix("submodule.").and_then(|s| s.strip_suffix(".url")) {
                        urls.insert(name.to_string(), v.trim().to_string());
                    }
                }
            }
        }
        let mut list = Vec::new();
        for line in out.lines() {
            let marker = line.chars().next().unwrap_or(' ');
            let trimmed = line.trim_start_matches([' ', '-', '+', 'U']);
            let mut parts = trimmed.split_whitespace();
            let Some(sha) = parts.next() else { continue };
            let Some(sub_path) = parts.next() else { continue };
            let status = match marker {
                '-' => "uninitialized",
                '+' => "modified",
                'U' => "conflict",
                _ => "synced",
            };
            let url = urls.get(sub_path).cloned().unwrap_or_default();
            list.push(SubmoduleInfo {
                name: sub_path.to_string(),
                path: sub_path.to_string(),
                sha: sha.chars().take(10).collect(),
                url,
                status: status.to_string(),
            });
        }
        Ok(list)
    })
    .await
}

#[tauri::command]
pub async fn add_submodule(path: String, url: String, sub_path: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let clean = sanitize_rel_path(sub_path.trim())?;
        if url.trim().is_empty() || clean.is_empty() {
            return Err("Submodule URL and relative path are required.".into());
        }
        run_git(Some(&path), &["submodule", "add", url.trim(), &clean])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn update_submodules(path: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["submodule", "update", "--init", "--recursive"])
    })
    .await
}

#[tauri::command]
pub async fn remove_submodule(path: String, sub_path: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let clean = sanitize_rel_path(sub_path.trim())?;
        let _ = run_git(Some(&path), &["submodule", "deinit", "-f", "--", &clean]);
        run_git(Some(&path), &["rm", "-f", "--", &clean])?;
        let mod_dir = Path::new(&path).join(".git/modules").join(&clean);
        if mod_dir.exists() {
            let _ = std::fs::remove_dir_all(mod_dir);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn list_subtrees(path: String) -> Result<Vec<SubtreeEntry>, String> {
    spawn_blocking_git(move || {
        let out = run_git_readonly(
            Some(&path),
            &[
                "log",
                "--grep=git-subtree-dir:",
                "-n",
                "100",
                "--pretty=format:%h%x1f%s%x1f%b%x1e",
            ],
        )
        .unwrap_or_default();
        let mut seen: HashMap<String, SubtreeEntry> = HashMap::new();
        for rec in out.split('\x1e') {
            let rec = rec.trim();
            if rec.is_empty() {
                continue;
            }
            let fields: Vec<&str> = rec.split('\x1f').collect();
            if fields.len() >= 3 {
                for line in fields[2].lines() {
                    if let Some(dir) = line.trim().strip_prefix("git-subtree-dir:") {
                        let prefix = dir.trim().to_string();
                        seen.entry(prefix.clone()).or_insert(SubtreeEntry {
                            prefix,
                            last_sha: fields[0].to_string(),
                            summary: fields[1].to_string(),
                        });
                    }
                }
            }
        }
        Ok(seen.into_values().collect())
    })
    .await
}

#[tauri::command]
pub async fn subtree_add(
    path: String,
    prefix: String,
    repo_url: String,
    branch_ref: String,
    squash: bool,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        let clean_prefix = sanitize_rel_path(prefix.trim())?;
        if clean_prefix.is_empty() || repo_url.trim().is_empty() || branch_ref.trim().is_empty() {
            return Err("Prefix, repository URL/remote, and branch/ref are required.".into());
        }
        let prefix_arg = format!("--prefix={clean_prefix}");
        let mut args = vec!["subtree", "add", &prefix_arg, repo_url.trim(), branch_ref.trim()];
        if squash {
            args.push("--squash");
        }
        run_git(Some(&path), &args)
    })
    .await
}

#[tauri::command]
pub async fn subtree_pull(
    path: String,
    prefix: String,
    repo_url: String,
    branch_ref: String,
    squash: bool,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        let clean_prefix = sanitize_rel_path(prefix.trim())?;
        let prefix_arg = format!("--prefix={clean_prefix}");
        let mut args = vec!["subtree", "pull", &prefix_arg, repo_url.trim(), branch_ref.trim()];
        if squash {
            args.push("--squash");
        }
        run_git(Some(&path), &args)
    })
    .await
}

#[tauri::command]
pub async fn subtree_push(
    path: String,
    prefix: String,
    repo_url: String,
    branch_ref: String,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        let clean_prefix = sanitize_rel_path(prefix.trim())?;
        let prefix_arg = format!("--prefix={clean_prefix}");
        run_git(
            Some(&path),
            &["subtree", "push", &prefix_arg, repo_url.trim(), branch_ref.trim()],
        )
    })
    .await
}

#[tauri::command]
pub async fn create_patch(
    path: String,
    mode: String,
    ref_spec: String,
    output_path: String,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        if output_path.trim().is_empty() {
            return Err("Output patch path is required.".into());
        }
        let patch_content = match mode.as_str() {
            "working" => run_git_readonly(Some(&path), &["diff", "HEAD"])?,
            "commit" => {
                let sha = ref_spec.trim();
                if sha.is_empty() {
                    return Err("Commit SHA is required.".into());
                }
                run_git_readonly(Some(&path), &["format-patch", "-1", "--stdout", sha])?
            }
            "range" => {
                let range = ref_spec.trim();
                if range.is_empty() {
                    return Err("Commit range (e.g. main..HEAD) is required.".into());
                }
                run_git_readonly(Some(&path), &["format-patch", "--stdout", range])?
            }
            _ => return Err("Invalid patch mode.".into()),
        };
        if patch_content.trim().is_empty() {
            return Err("No diff changes to export as a patch.".into());
        }
        std::fs::write(output_path.trim(), patch_content).map_err(|e| e.to_string())?;
        Ok(output_path)
    })
    .await
}

#[tauri::command]
pub async fn check_patch(path: String, patch_path: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        run_git_readonly(Some(&path), &["apply", "--check", "--stat", patch_path.trim()])
    })
    .await
}

#[tauri::command]
pub async fn apply_patch(path: String, patch_path: String, mode: String) -> Result<String, String> {
    spawn_blocking_git(move || {
        let pp = patch_path.trim();
        if pp.is_empty() {
            return Err("Patch file path is required.".into());
        }
        match mode.as_str() {
            "apply" => run_git(Some(&path), &["apply", pp]),
            "3way" => run_git(Some(&path), &["apply", "--3way", pp]),
            "am" => run_git(Some(&path), &["am", "--3way", pp]),
            _ => Err("Unsupported apply patch mode.".into()),
        }
    })
    .await
}

#[tauri::command]
pub async fn archive_repository(
    path: String,
    tree_ish: String,
    format: String,
    output_path: String,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        let fmt = match format.as_str() {
            "zip" => "zip",
            "tar.gz" => "tar.gz",
            _ => return Err("Unsupported archive format.".into()),
        };
        let target = if tree_ish.trim().is_empty() { "HEAD" } else { tree_ish.trim() };
        if output_path.trim().is_empty() {
            return Err("Output file path is required.".into());
        }
        let fmt_arg = format!("--format={fmt}");
        let out_arg = format!("--output={}", output_path.trim());
        run_git(Some(&path), &["archive", &fmt_arg, &out_arg, target])?;
        Ok(output_path)
    })
    .await
}

fn apply_patch_stdin(repo_path: &str, patch: &str, args: &[&str]) -> Result<(), String> {
    let mut cmd = crate::process_log::hidden_command("git");
    cmd.current_dir(repo_path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("Failed to start git apply: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(patch.as_bytes())
            .map_err(|e| format!("Failed writing patch to git apply: {e}"))?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    crate::process_log::record_process("git", args, Some(repo_path), out.status.code(), &stderr);
    if out.status.success() {
        Ok(())
    } else {
        Err(if stderr.is_empty() {
            "git apply failed".to_string()
        } else {
            stderr
        })
    }
}

fn extract_file_diff_header(repo_path: &str, file_path: &str, cached: bool) -> Option<String> {
    let mut args = vec!["diff", "--no-color", "-U0"];
    if cached {
        args.push("--cached");
    }
    args.push("--");
    args.push(file_path);
    let mut raw = run_git_readonly(Some(repo_path), &args).unwrap_or_default();
    if raw.trim().is_empty() && !cached {
        raw = run_git_readonly(
            Some(repo_path),
            &["diff", "--no-color", "-U0", "HEAD", "--", file_path],
        )
        .unwrap_or_default();
    }
    let mut header_lines = Vec::new();
    let mut saw_from = false;
    let mut saw_to = false;
    for line in raw.lines() {
        if line.starts_with("@@") {
            break;
        }
        if line.starts_with("--- ") {
            saw_from = true;
        } else if line.starts_with("+++ ") {
            saw_to = true;
        }
        header_lines.push(line);
    }
    if saw_from && saw_to {
        Some(format!("{}\n", header_lines.join("\n")))
    } else {
        None
    }
}

fn build_single_hunk_patch(
    repo_path: &str,
    file_path: &str,
    hunk_header: &str,
    lines: &[String],
    cached_diff: bool,
) -> String {
    let mut is_new_file = false;
    let header = if let Some(h) = extract_file_diff_header(repo_path, file_path, cached_diff) {
        is_new_file = h.contains("\n--- /dev/null\n") || h.contains("new file mode ");
        h
    } else {
        let all_add = !lines.is_empty() && lines.iter().all(|l| l.starts_with('+'));
        let all_del = !lines.is_empty() && lines.iter().all(|l| l.starts_with('-'));
        if hunk_header.starts_with("@@ -0,0 ") && all_add {
            is_new_file = true;
            format!(
                "diff --git a/{file_path} b/{file_path}\nnew file mode 100644\n--- /dev/null\n+++ b/{file_path}\n"
            )
        } else if hunk_header.contains(" +0,0 ") && all_del {
            format!(
                "diff --git a/{file_path} b/{file_path}\ndeleted file mode 100644\n--- a/{file_path}\n+++ /dev/null\n"
            )
        } else {
            format!("diff --git a/{file_path} b/{file_path}\n--- a/{file_path}\n+++ b/{file_path}\n")
        }
    };
    let mut patch = format!("{header}{hunk_header}\n");
    for l in lines {
        patch.push_str(l);
        patch.push('\n');
    }
    if is_new_file && !cached_diff {
        let full = std::path::Path::new(repo_path).join(file_path);
        if let Ok(bytes) = std::fs::read(full) {
            if !bytes.is_empty() && !bytes.ends_with(b"\n") {
                patch.push_str("\\ No newline at end of file\n");
            }
        }
    }
    patch
}

#[tauri::command]
pub async fn stage_hunk(
    path: String,
    file_path: String,
    hunk_header: String,
    hunk_lines: Vec<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let patch = build_single_hunk_patch(&path, &rel, &hunk_header, &hunk_lines, false);
        apply_patch_stdin(&path, &patch, &["apply", "--cached", "--unidiff-zero"])
    })
    .await
}

#[tauri::command]
pub async fn unstage_hunk(
    path: String,
    file_path: String,
    hunk_header: String,
    hunk_lines: Vec<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let patch = build_single_hunk_patch(&path, &rel, &hunk_header, &hunk_lines, true);
        apply_patch_stdin(&path, &patch, &["apply", "--cached", "--reverse", "--unidiff-zero"])
    })
    .await
}

#[tauri::command]
pub async fn discard_hunk(
    path: String,
    file_path: String,
    hunk_header: String,
    hunk_lines: Vec<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let patch = build_single_hunk_patch(&path, &rel, &hunk_header, &hunk_lines, false);
        apply_patch_stdin(&path, &patch, &["apply", "--reverse", "--unidiff-zero"])
    })
    .await
}

#[tauri::command]
pub async fn resolve_conflict(
    path: String,
    file_path: String,
    strategy: String,
) -> Result<(), String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        match strategy.as_str() {
            "ours" => {
                run_git(Some(&path), &["checkout", "--ours", "--", &rel])?;
                run_git(Some(&path), &["add", "--", &rel])?;
            }
            "theirs" => {
                run_git(Some(&path), &["checkout", "--theirs", "--", &rel])?;
                run_git(Some(&path), &["add", "--", &rel])?;
            }
            "mark-resolved" => {
                run_git(Some(&path), &["add", "--", &rel])?;
            }
            _ => return Err("Unsupported conflict resolution strategy.".to_string()),
        }
        Ok(())
    })
    .await
}

fn is_bare_git_tool_name(repo_path: &str, tool: &str, is_merge: bool) -> bool {
    if tool.contains(' ')
        || tool.contains('\t')
        || tool.contains('/')
        || tool.contains('\\')
        || tool.contains('"')
        || tool.contains('\'')
    {
        return false;
    }
    let section = if is_merge { "mergetool" } else { "difftool" };
    let cfg_key = format!("{section}.{tool}.cmd");
    if run_git_readonly(Some(repo_path), &["config", "--get", &cfg_key])
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
    {
        return true;
    }
    matches!(
        tool,
        "araxis"
            | "bc"
            | "bc3"
            | "bc4"
            | "code"
            | "diffuse"
            | "ecmerge"
            | "emerge"
            | "examdiff"
            | "guiffy"
            | "gvimdiff"
            | "kdiff3"
            | "kompare"
            | "meld"
            | "opendiff"
            | "p4merge"
            | "tkdiff"
            | "tortoisemerge"
            | "vimdiff"
            | "vscode"
            | "winmerge"
            | "xxdiff"
    )
}

fn quote_shell_path_if_needed(raw: &str) -> String {
    if std::path::Path::new(raw).exists() && raw.contains(' ') {
        if cfg!(windows) {
            format!("\"{raw}\"")
        } else {
            format!("'{}'", raw.replace('\'', "'\\''"))
        }
    } else {
        raw.to_string()
    }
}

fn run_external_tool(
    path: String,
    file_path: String,
    tool_cmd: Option<String>,
    is_merge: bool,
) -> Result<(), String> {
    let rel = sanitize_rel_path(&file_path)?;
    let tool = tool_cmd.unwrap_or_default().trim().to_string();
    let subcmd = if is_merge { "mergetool" } else { "difftool" };

    let mut owned_args: Vec<String> = Vec::new();
    if tool.is_empty() {
        owned_args.extend([subcmd.to_string(), "-y".to_string(), "--".to_string(), rel.clone()]);
    } else if is_bare_git_tool_name(&path, &tool, is_merge) {
        owned_args.extend([
            subcmd.to_string(),
            "-y".to_string(),
            "-t".to_string(),
            tool,
            "--".to_string(),
            rel.clone(),
        ]);
    } else if !is_merge {
        let cmd_val = quote_shell_path_if_needed(&tool);
        owned_args.extend([
            "difftool".to_string(),
            "-y".to_string(),
            format!("--extcmd={cmd_val}"),
            "--".to_string(),
            rel.clone(),
        ]);
    } else {
        let quoted = quote_shell_path_if_needed(&tool);
        let merge_cmd = if tool.contains("$MERGED") || tool.contains("$LOCAL") {
            quoted
        } else if tool.to_ascii_lowercase().contains("code") {
            format!("{quoted} \"$MERGED\"")
        } else {
            format!("{quoted} \"$LOCAL\" \"$BASE\" \"$REMOTE\" \"$MERGED\"")
        };
        owned_args.extend([
            "-c".to_string(),
            format!("mergetool.valonsy.cmd={merge_cmd}"),
            "-c".to_string(),
            "mergetool.valonsy.trustExitCode=true".to_string(),
            "mergetool".to_string(),
            "-y".to_string(),
            "-t".to_string(),
            "valonsy".to_string(),
            "--".to_string(),
            rel.clone(),
        ]);
    }

    let arg_refs: Vec<&str> = owned_args.iter().map(String::as_str).collect();
    let mut cmd = crate::process_log::hidden_command("git");
    cmd.current_dir(&path)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(&arg_refs)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start git {subcmd}: {e}"))?;

    // Wait briefly so immediate errors (missing tool, unknown config, invalid file) surface to UI.
    for _ in 0..7 {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().map_err(|e| e.to_string())?;
                let stdout = String::from_utf8_lossy(&out.stdout).to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).to_string();
                let combined = format!("{stdout}\n{stderr}").trim().to_string();
                crate::process_log::record_process(
                    "git",
                    &arg_refs,
                    Some(&path),
                    out.status.code(),
                    if combined.is_empty() {
                        if out.status.success() {
                            if is_merge { "External merge completed" } else { "External diff completed" }
                        } else {
                            "External tool exited with error"
                        }
                    } else {
                        &combined
                    },
                );
                if out.status.success() {
                    return Ok(());
                }
                return Err(if combined.is_empty() {
                    format!("External {subcmd} failed with exit code {:?}.", out.status.code())
                } else {
                    combined
                });
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(e) => return Err(format!("Failed checking git {subcmd} status: {e}")),
        }
    }

    let path_bg = path.clone();
    let owned_bg = owned_args.clone();
    std::thread::spawn(move || {
        let refs_bg: Vec<&str> = owned_bg.iter().map(String::as_str).collect();
        if let Ok(out) = child.wait_with_output() {
            let stdout = String::from_utf8_lossy(&out.stdout).to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).to_string();
            let combined = format!("{stdout}\n{stderr}").trim().to_string();
            crate::process_log::record_process(
                "git",
                &refs_bg,
                Some(&path_bg),
                out.status.code(),
                if combined.is_empty() {
                    if is_merge { "External merge closed" } else { "External diff closed" }
                } else {
                    &combined
                },
            );
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn launch_external_diff(
    path: String,
    file_path: String,
    tool_cmd: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || run_external_tool(path, file_path, tool_cmd, false)).await
}

#[tauri::command]
pub async fn launch_external_merge(
    path: String,
    file_path: String,
    tool_cmd: Option<String>,
) -> Result<(), String> {
    spawn_blocking_git(move || run_external_tool(path, file_path, tool_cmd, true)).await
}

#[tauri::command]
pub async fn list_remotes(path: String) -> Result<Vec<RemoteInfo>, String> {
    spawn_blocking_git(move || {
        let raw = run_git_readonly(Some(&path), &["remote", "-v"]).unwrap_or_default();
        let mut map: HashMap<String, RemoteInfo> = HashMap::new();
        for line in raw.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let name = parts[0].to_string();
                let url = parts[1].to_string();
                let kind = parts[2];
                let entry = map.entry(name.clone()).or_insert_with(|| RemoteInfo {
                    name,
                    fetch_url: String::new(),
                    push_url: String::new(),
                });
                if kind.contains("fetch") {
                    entry.fetch_url = url;
                } else if kind.contains("push") {
                    entry.push_url = url;
                }
            }
        }
        let mut out: Vec<RemoteInfo> = map.into_values().collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn add_remote(path: String, name: String, url: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let n = name.trim();
        let u = url.trim();
        if n.is_empty() || u.is_empty() {
            return Err("Remote name and URL are required.".to_string());
        }
        run_git(Some(&path), &["remote", "add", n, u])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_remote_url(path: String, name: String, url: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        let n = name.trim();
        let u = url.trim();
        run_git(Some(&path), &["remote", "set-url", n, u])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_remote(path: String, name: String) -> Result<(), String> {
    spawn_blocking_git(move || {
        run_git(Some(&path), &["remote", "remove", name.trim()])?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn fetch_remote(path: String, name: String) -> Result<String, String> {
    spawn_blocking_git(move || run_git(Some(&path), &["fetch", name.trim(), "--prune"])).await
}

fn split_shell_args(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    if let Some(&next) = chars.peek() {
                        if next == '"' || next == '\\' || next == '$' {
                            cur.push(next);
                            chars.next();
                            continue;
                        }
                    }
                    cur.push(c);
                } else {
                    cur.push(c);
                }
            }
            None => {
                if c.is_whitespace() {
                    if in_token {
                        tokens.push(std::mem::take(&mut cur));
                        in_token = false;
                    }
                } else if c == '\'' || c == '"' {
                    quote = Some(c);
                    in_token = true;
                } else if c == '\\' {
                    in_token = true;
                    if let Some(next) = chars.next() {
                        cur.push(next);
                    }
                } else {
                    in_token = true;
                    cur.push(c);
                }
            }
        }
    }
    if in_token {
        tokens.push(cur);
    }
    tokens
}

fn expand_custom_action_vars(
    tok: &str,
    repo_path: &str,
    file_path: &str,
    sha: &str,
    branch: &str,
) -> String {
    tok.replace("$REPO", repo_path)
        .replace("$FILE", file_path)
        .replace("$SHA", sha)
        .replace("$BRANCH", branch)
}

#[tauri::command]
pub async fn run_custom_action(
    repo_path: String,
    command: String,
    args: String,
    file_path: Option<String>,
    sha: Option<String>,
    branch: Option<String>,
) -> Result<String, String> {
    spawn_blocking_git(move || {
        let cmd_str = command.trim();
        if cmd_str.is_empty() {
            return Err("Command is empty.".to_string());
        }
        let f = file_path.unwrap_or_default();
        let s = sha.unwrap_or_default();
        let b = branch.unwrap_or_default();

        let (prog, mut expanded_args): (String, Vec<String>) = if std::path::Path::new(cmd_str).exists() {
            (cmd_str.to_string(), Vec::new())
        } else {
            let mut cmd_parts = split_shell_args(cmd_str)
                .into_iter()
                .map(|tok| expand_custom_action_vars(&tok, &repo_path, &f, &s, &b));
            let first = cmd_parts.next().ok_or_else(|| "Command is empty.".to_string())?;
            (first, cmd_parts.collect())
        };

        for tok in split_shell_args(&args) {
            expanded_args.push(expand_custom_action_vars(&tok, &repo_path, &f, &s, &b));
        }

        let refs: Vec<&str> = expanded_args.iter().map(String::as_str).collect();
        let out = crate::process_log::hidden_command(&prog)
            .stdin(Stdio::null())
            .current_dir(&repo_path)
            .env("REPO_PATH", &repo_path)
            .env("SELECTED_FILE", &f)
            .env("SELECTED_SHA", &s)
            .env("CURRENT_BRANCH", &b)
            .args(&refs)
            .output()
            .map_err(|e| format!("Failed running custom action '{prog}': {e}"))?;

        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        let combined = format!("{stdout}\n{stderr}").trim().to_string();
        crate::process_log::record_process(&prog, &refs, Some(&repo_path), out.status.code(), &combined);
        if out.status.success() {
            Ok(if combined.is_empty() {
                "Custom action completed.".to_string()
            } else {
                combined
            })
        } else {
            Err(if combined.is_empty() {
                "Custom action failed.".to_string()
            } else {
                combined
            })
        }
    })
    .await
}

fn parse_conflict_blocks_from_lines(lines: &[String]) -> Vec<crate::models::ConflictBlock> {
    let mut blocks = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let line = &lines[i];
        if let Some(cur_rest) = line.strip_prefix("<<<<<<<") {
            let start_idx = i;
            let current_label = cur_rest.trim().to_string();
            let mut base_start: Option<usize> = None;
            let mut sep_idx: Option<usize> = None;
            let mut end_idx: Option<usize> = None;
            let mut j = i + 1;
            while j < lines.len() {
                if lines[j].starts_with("|||||||") && sep_idx.is_none() && base_start.is_none() {
                    base_start = Some(j);
                } else if lines[j].starts_with("=======") && sep_idx.is_none() {
                    sep_idx = Some(j);
                } else if lines[j].starts_with(">>>>>>>") && sep_idx.is_some() {
                    end_idx = Some(j);
                    break;
                } else if lines[j].starts_with("<<<<<<<") {
                    break;
                }
                j += 1;
            }
            if let (Some(sep), Some(end)) = (sep_idx, end_idx) {
                let cur_end = base_start.unwrap_or(sep);
                let current_lines = lines[start_idx + 1..cur_end].to_vec();
                let base_lines = match base_start {
                    Some(bs) => lines[bs + 1..sep].to_vec(),
                    None => Vec::new(),
                };
                let incoming_lines = lines[sep + 1..end].to_vec();
                let incoming_label = lines[end]
                    .strip_prefix(">>>>>>>")
                    .unwrap_or("")
                    .trim()
                    .to_string();
                blocks.push(crate::models::ConflictBlock {
                    index: blocks.len(),
                    start_line: (start_idx + 1) as u32,
                    sep_line: (sep + 1) as u32,
                    end_line: (end + 1) as u32,
                    current_label,
                    incoming_label,
                    current_lines,
                    base_lines,
                    incoming_lines,
                });
                i = end + 1;
                continue;
            }
        }
        i += 1;
    }
    blocks
}

#[tauri::command]
pub async fn read_file_conflicts(
    path: String,
    file_path: String,
) -> Result<crate::models::FileConflictsData, String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let full = std::path::Path::new(&path).join(&rel);
        let bytes = std::fs::read(&full)
            .map_err(|e| format!("Failed reading conflicted file {rel}: {e}"))?;
        if bytes.len() > 2 * 1024 * 1024 {
            return Ok(crate::models::FileConflictsData {
                path: rel,
                is_binary: false,
                is_too_large: true,
                file_lines: Vec::new(),
                conflicts: Vec::new(),
            });
        }
        if bytes.contains(&0) {
            return Ok(crate::models::FileConflictsData {
                path: rel,
                is_binary: true,
                is_too_large: false,
                file_lines: Vec::new(),
                conflicts: Vec::new(),
            });
        }
        let text = String::from_utf8_lossy(&bytes);
        let file_lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        let conflicts = parse_conflict_blocks_from_lines(&file_lines);
        Ok(crate::models::FileConflictsData {
            path: rel,
            is_binary: false,
            is_too_large: false,
            file_lines,
            conflicts,
        })
    })
    .await
}

#[tauri::command]
pub async fn resolve_conflict_hunk(
    path: String,
    file_path: String,
    conflict_index: Option<usize>,
    choice: String,
) -> Result<u32, String> {
    spawn_blocking_git(move || {
        let rel = sanitize_rel_path(&file_path)?;
        let full = std::path::Path::new(&path).join(&rel);
        let raw = std::fs::read_to_string(&full)
            .map_err(|e| format!("Failed reading conflicted file {rel}: {e}"))?;
        let line_ending = if raw.contains("\r\n") { "\r\n" } else { "\n" };
        let had_trailing_nl = raw.ends_with('\n');
        let lines: Vec<String> = raw.lines().map(|l| l.to_string()).collect();
        let blocks = parse_conflict_blocks_from_lines(&lines);
        if blocks.is_empty() {
            return Ok(0);
        }

        let apply_all = conflict_index.is_none() || choice.starts_with("all-");
        let mode = choice.strip_prefix("all-").unwrap_or(choice.as_str());
        if !matches!(mode, "current" | "incoming" | "both" | "incoming-then-current") {
            return Err("Unsupported conflict choice.".to_string());
        }

        let mut new_lines: Vec<String> = Vec::with_capacity(lines.len());
        let mut cursor = 0usize;
        for block in &blocks {
            let b_start = (block.start_line as usize).saturating_sub(1);
            let b_end = (block.end_line as usize).saturating_sub(1);
            new_lines.extend_from_slice(&lines[cursor..b_start]);
            let should_resolve = apply_all || conflict_index == Some(block.index);
            if should_resolve {
                match mode {
                    "current" => new_lines.extend_from_slice(&block.current_lines),
                    "incoming" => new_lines.extend_from_slice(&block.incoming_lines),
                    "both" => {
                        new_lines.extend_from_slice(&block.current_lines);
                        new_lines.extend_from_slice(&block.incoming_lines);
                    }
                    "incoming-then-current" => {
                        new_lines.extend_from_slice(&block.incoming_lines);
                        new_lines.extend_from_slice(&block.current_lines);
                    }
                    _ => {}
                }
            } else {
                new_lines.extend_from_slice(&lines[b_start..=b_end]);
            }
            cursor = b_end + 1;
        }
        if cursor < lines.len() {
            new_lines.extend_from_slice(&lines[cursor..]);
        }

        let mut updated = new_lines.join(line_ending);
        if had_trailing_nl && !updated.is_empty() {
            updated.push_str(line_ending);
        }
        std::fs::write(&full, updated.as_bytes())
            .map_err(|e| format!("Failed writing resolved file {rel}: {e}"))?;

        let remaining = parse_conflict_blocks_from_lines(&new_lines).len() as u32;
        if remaining == 0 {
            run_git(Some(&path), &["add", "--", &rel])?;
        }
        Ok(remaining)
    })
    .await
}
