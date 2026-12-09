use std::path::PathBuf;
use std::sync::{Arc, Mutex};
#[cfg(target_os = "linux")]
use tauri::Manager;

#[derive(Clone)]
pub struct ScreenshotState {
    pub target_path: Arc<Mutex<Option<PathBuf>>>,
    pub captured: Arc<Mutex<bool>>,
}

pub fn trigger_screenshot_capture(app: &tauri::AppHandle, out_path: PathBuf) {
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};
        if let Some(win) = app.get_webview_window("main") {
            let app_handle = app.clone();
            let _ = win.with_webview(move |wv| {
                let webview = wv.inner();
                webview.snapshot(
                    SnapshotRegion::Visible,
                    SnapshotOptions::NONE,
                    gio::Cancellable::NONE,
                    move |result| {
                        match result {
                            Ok(surface) => {
                                if let Some(parent) = out_path.parent() {
                                    if !parent.as_os_str().is_empty() {
                                        let _ = std::fs::create_dir_all(parent);
                                    }
                                }
                                match std::fs::File::create(&out_path) {
                                    Ok(mut file) => {
                                        if let Err(err) = surface.write_to_png(&mut file) {
                                            eprintln!("Failed to write screenshot PNG: {err}");
                                        }
                                    }
                                    Err(err) => {
                                        eprintln!("Failed to create screenshot file: {err}");
                                    }
                                }
                            }
                            Err(err) => {
                                eprintln!("WebKit snapshot failed: {err}");
                            }
                        }
                        app_handle.exit(0);
                    },
                );
            });
        } else {
            app.exit(0);
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = out_path;
        app.exit(0);
    }
}

#[tauri::command]
pub fn complete_screenshot_capture(
    app: tauri::AppHandle,
    state: tauri::State<'_, ScreenshotState>,
) {
    let mut done = state.captured.lock().unwrap();
    if *done {
        return;
    }
    if let Some(path) = state.target_path.lock().unwrap().clone() {
        *done = true;
        trigger_screenshot_capture(&app, path);
    }
}
