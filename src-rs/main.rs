#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod git;
mod git_extra;
mod github_api;
mod hg;
mod models;
mod process_log;
mod screenshot;
mod system;

#[cfg(target_os = "linux")]
use screenshot::trigger_screenshot_capture;
use screenshot::ScreenshotState;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
#[cfg(target_os = "linux")]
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
    #[cfg(target_os = "windows")]
    if let Some(portable_dir) = system::portable_data_dir() {
        let wv_dir = portable_dir.join("webview2");
        let _ = std::fs::create_dir_all(&wv_dir);
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", wv_dir);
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
            system::pick_file_dialog,
            system::save_file_dialog,
            system::set_interface_scale,
            system::list_ssh_keys,
            system::generate_ssh_key,
            system::get_ssh_agent_status,
            system::add_ssh_key_to_agent,
            system::apply_network_settings,
            process_log::list_process_logs,
            process_log::clear_process_logs,
            git::get_global_git_config,
            git::set_global_git_config,
            git::add_local_repository,
            git::initialize_local_git_repository,
            git::connect_existing_remote_and_push,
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
            git_extra::search_commit_history,
            git_extra::reset_to_commit,
            git_extra::get_file_history,
            git_extra::get_file_blame,
            git_extra::get_rebase_commits,
            git_extra::run_interactive_rebase,
            git_extra::get_git_flow_status,
            git_extra::init_git_flow,
            git_extra::git_flow_start,
            git_extra::git_flow_finish,
            git_extra::get_lfs_status,
            git_extra::lfs_install,
            git_extra::lfs_track,
            git_extra::lfs_untrack,
            git_extra::lfs_action,
            git_extra::list_submodules,
            git_extra::add_submodule,
            git_extra::update_submodules,
            git_extra::remove_submodule,
            git_extra::list_subtrees,
            git_extra::subtree_add,
            git_extra::subtree_pull,
            git_extra::subtree_push,
            git_extra::create_patch,
            git_extra::check_patch,
            git_extra::apply_patch,
            git_extra::archive_repository,
            git_extra::stage_hunk,
            git_extra::unstage_hunk,
            git_extra::discard_hunk,
            git_extra::resolve_conflict,
            git_extra::read_file_conflicts,
            git_extra::resolve_conflict_hunk,
            git_extra::launch_external_diff,
            git_extra::launch_external_merge,
            git_extra::list_remotes,
            git_extra::add_remote,
            git_extra::set_remote_url,
            git_extra::remove_remote,
            git_extra::fetch_remote,
            git_extra::run_custom_action,
            hg::hg_check_installed,
            hg::hg_get_status,
            hg::hg_log,
            hg::hg_list_branches,
            hg::hg_checkout_branch,
            hg::hg_get_file_diff,
            hg::hg_get_commit_files,
            hg::hg_get_commit_file_diff,
            hg::hg_commit,
            hg::hg_pull,
            hg::hg_push,
            hg::hg_list_shelves,
            hg::hg_shelve,
            hg::hg_unshelve,
            hg::hg_delete_shelve,
            hg::hg_graft,
            hg::hg_strip,
            hg::hg_init_repo,
            github_api::validate_enterprise_url,
            github_api::authenticate_with_token,
            github_api::authenticate_host_account,
            github_api::fetch_host_repositories,
            github_api::fetch_github_repositories,
            github_api::fetch_pull_requests,
            github_api::fetch_host_pull_requests,
            github_api::publish_github_repository,
            github_api::publish_host_repository,
            screenshot::complete_screenshot_capture,
        ])
        .setup(move |app| {
            let is_shot = screenshot_path.is_some();
            let mut builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Valonsy")
                .inner_size(1120.0, 740.0)
                .min_inner_size(960.0, 660.0)
                .resizable(true)
                .focused(!is_shot);

            if is_shot {
                builder = builder.initialization_script("window.__VALONSY_SCREENSHOT_MODE__ = true;");
            }
            if let Some(icon) = app.default_window_icon().cloned() {
                builder = builder.icon(icon)?;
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

            #[cfg(target_os = "linux")]
            if let Some(out_path) = screenshot_path.clone() {
                let handle = app.handle().clone();
                let state = screenshot_state.clone();
                glib::timeout_add_local_once(Duration::from_millis(2600), move || {
                    let mut done = state.captured.lock().unwrap();
                    if !*done {
                        *done = true;
                        trigger_screenshot_capture(&handle, out_path);
                    }
                });
            }
            #[cfg(not(target_os = "linux"))]
            let _ = (&screenshot_path, &screenshot_state);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
