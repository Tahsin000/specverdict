mod command;
mod elevation;
#[cfg(any(target_os = "macos", test))]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod mac;
mod model;
mod report;
mod scan;
mod verdict;
mod workspace;

use model::{Scan, TestResult};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, State, Theme, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::Mutex;

#[derive(Default)]
struct Session {
    scan: Mutex<Option<Scan>>,
    scanning: AtomicBool,
}

const NO_SCAN: &str = "Run a scan first";

#[tauri::command]
async fn run_scan(app: AppHandle, session: State<'_, Session>) -> Result<Scan, String> {
    if session.scanning.swap(true, Ordering::SeqCst) {
        return Err("A scan is already running".into());
    }
    let result = scan::run(move |done| {
        let _ = app.emit("scan-progress", (done, scan::PROBE_COUNT));
    })
    .await;
    *session.scan.lock().await = Some(result.clone());
    session.scanning.store(false, Ordering::SeqCst);
    Ok(result)
}

#[tauri::command]
async fn evaluate(tests: Vec<TestResult>, session: State<'_, Session>) -> Result<verdict::Verdict, String> {
    let guard = session.scan.lock().await;
    Ok(verdict::evaluate(guard.as_ref().ok_or(NO_SCAN)?, &tests))
}

#[tauri::command]
async fn report_html(tests: Vec<TestResult>, session: State<'_, Session>) -> Result<String, String> {
    let guard = session.scan.lock().await;
    let scan = guard.as_ref().ok_or(NO_SCAN)?;
    Ok(report::html(scan, &verdict::evaluate(scan, &tests), &tests))
}

/// Saves the report and returns its full path. Without a folder it goes to the default one.
#[tauri::command]
async fn save_report(
    format: report::Format,
    folder: Option<PathBuf>,
    tests: Vec<TestResult>,
    app: AppHandle,
    session: State<'_, Session>,
) -> Result<PathBuf, String> {
    let guard = session.scan.lock().await;
    let scan = guard.as_ref().ok_or(NO_SCAN)?;
    let folder = folder.map_or_else(|| report_folder(&app), Ok)?;
    report::save(format, &folder, scan, &verdict::evaluate(scan, &tests), &tests)
}

/// Beside the program on Windows, so reports stay on the USB drive. A Mac app cannot write
/// into its own bundle, and macOS may run it from a hidden read-only copy, so Downloads it is.
#[cfg(target_os = "macos")]
fn report_folder(app: &AppHandle) -> Result<PathBuf, String> {
    use tauri::Manager;
    app.path().download_dir().map_err(|e| e.to_string())
}

#[cfg(not(target_os = "macos"))]
fn report_folder(_app: &AppHandle) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.parent()
        .map(PathBuf::from)
        .ok_or_else(|| "The program folder could not be found".into())
}

#[tauri::command]
fn default_folder(app: AppHandle) -> Result<PathBuf, String> {
    report_folder(&app)
}

#[derive(serde::Serialize)]
struct Host {
    platform: model::Platform,
    elevated: bool,
}

#[tauri::command]
fn host() -> Host {
    Host { platform: model::Platform::current(), elevated: elevation::is_elevated() }
}

#[tauri::command]
async fn restart_elevated(app: AppHandle) -> Result<(), String> {
    tokio::task::spawn_blocking(elevation::relaunch_elevated)
        .await
        .map_err(|e| e.to_string())??;
    app.exit(0);
    Ok(())
}

pub fn run() {
    if tauri::webview_version().is_err() {
        elevation::show_error(
            "SpecVerdict needs the Microsoft Edge WebView2 Runtime, which is missing on this laptop.\n\n\
             Install it from Microsoft (search for: WebView2 Evergreen Runtime), then start SpecVerdict again.",
        );
        return;
    }
    workspace::sweep();
    let folder = workspace::folder();
    let webview_folder = folder.clone();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Session::default())
        .invoke_handler(tauri::generate_handler![
            run_scan,
            evaluate,
            report_html,
            save_report,
            default_folder,
            host,
            restart_elevated
        ])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("SpecVerdict")
                .inner_size(1280.0, 800.0)
                .min_inner_size(1120.0, 720.0)
                .center()
                .theme(Some(Theme::Dark))
                .background_color(tauri::window::Color(6, 10, 8, 255))
                .data_directory(webview_folder)
                // WebKit ignores the folder above. This keeps its data in memory instead.
                .incognito(cfg!(target_os = "macos"))
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!());

    match app {
        Ok(app) => {
            app.run_return(|_, _| {});
        }
        Err(e) => elevation::show_error(&format!("SpecVerdict could not start.\n\n{e}")),
    }
    workspace::remove(&folder, Duration::from_secs(8));
}
