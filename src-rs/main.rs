#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod git;
mod github_api;
mod models;
mod screenshot;
mod system;

use screenshot::{trigger_screenshot_capture, ScreenshotState};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn parse_screenshot_arg() -> Option<PathBuf> {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" {
            if let Some(p) = args.get(i + 1) {
                return Some(PathBuf::from(p));
            }
        } else if let Some(rest) = args[i].strip_prefix("--screenshot=") {
            return Some(PathBuf::from(rest));
        }
        i += 1;
    }
    None
}

fn has_cli_flag(flag: &str) -> bool {
    std::env::args().any(|arg| arg == flag)
}

fn main() {
    if has_cli_flag("--checkInstall") {
        // Matches Setup.exe (0x407326 -> 0x4023d9) silent install readiness check
        return;
    }
    let screenshot_path = parse_screenshot_arg();
    let screenshot_state = ScreenshotState {
        target_path: Arc::new(Mutex::new(screenshot_path.clone())),
        captured: Arc::new(Mutex::new(false)),
    };

    tauri::Builder::default()
        .manage(screenshot_state.clone())
        .invoke_handler(tauri::generate_handler![
            system::load_app_state,
            system::save_app_state,
            system::get_default_repos_dir,
            system::detect_available_editors,
            system::detect_available_shells,
            system::open_external_url,
            system::open_in_file_manager,
            system::open_in_editor,
            system::open_in_terminal,
            system::pick_folder_dialog,
            system::set_interface_scale,
            git::get_global_git_config,
            git::set_global_git_config,
            git::add_local_repository,
            git::create_repository,
            git::create_tutorial_repository,
            git::clone_repository,
            git::get_repo_status,
            git::check_repo_fingerprint,
            git::get_file_diff,
            git::stage_files,
            git::unstage_files,
            git::discard_changes,
            git::discard_all_changes,
            git::commit_changes,
            git::undo_last_commit,
            git::get_commit_history,
            git::get_commit_files,
            git::get_commit_file_diff,
            git::revert_commit,
            git::cherry_pick_commit,
            git::checkout_commit,
            git::list_branches,
            git::create_branch,
            git::checkout_branch,
            git::rename_branch,
            git::delete_branch,
            git::merge_branch,
            git::squash_and_merge_branch,
            git::rebase_branch,
            git::abort_git_operation,
            git::continue_git_operation,
            git::compare_branches,
            git::fetch_origin,
            git::pull_origin,
            git::push_origin,
            git::list_stashes,
            git::stash_all_changes,
            git::pop_stash,
            git::drop_stash,
            git::get_stash_file_diff,
            git::create_tag,
            git::delete_tag,
            git::get_repo_settings,
            git::save_repo_settings,
            github_api::validate_enterprise_url,
            github_api::authenticate_with_token,
            github_api::fetch_github_repositories,
            github_api::fetch_pull_requests,
            github_api::publish_github_repository,
            screenshot::complete_screenshot_capture,
        ])
        .setup(move |app| {
            let is_shot = screenshot_path.is_some();
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("GitHub Desktop")
                .inner_size(1120.0, 740.0)
                .min_inner_size(960.0, 660.0)
                .resizable(true)
                .focused(!is_shot);

            if is_shot {
                builder = builder.initialization_script("window.__GH_DESKTOP_SCREENSHOT_MODE__ = true;");
            }

            let win = builder.build()?;
            let persisted = system::load_app_state_sync();
            let initial_scale = (persisted.preferences.interface_scale.clamp(50, 250) as f64) / 100.0;
            if (initial_scale - 1.0).abs() > f64::EPSILON {
                let _ = win.set_zoom(initial_scale);
            }
            if is_shot {
                let _ = win.set_focusable(false);
            }

            if let Some(out_path) = screenshot_path.clone() {
                let handle = app.handle().clone();
                let state = screenshot_state.clone();
                #[cfg(target_os = "linux")]
                glib::timeout_add_local_once(Duration::from_millis(2600), move || {
                    let mut done = state.captured.lock().unwrap();
                    if !*done {
                        *done = true;
                        trigger_screenshot_capture(&handle, out_path);
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
