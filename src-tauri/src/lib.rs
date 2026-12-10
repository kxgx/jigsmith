//! JigSmith — generate 3D-printable through-hole soldering fixtures from a PCB
//! 3D STEP model. A fork of Mason (MIT).
//!
//! The fixture solid is built with solidcore (SolidCraft's B-rep kernel).
//!
//! A GUI that "just doesn't open" leaves the person with nothing to report, so
//! this file writes every startup step and every panic to a log it can actually
//! create — next to the exe, in %TEMP%, or in %LOCALAPPDATA% — and shows a
//! message box when the app cannot start.

pub mod tht;

pub use tht::*;

use std::path::PathBuf;
use tauri::Manager;

/// Every place the startup log may go, in the order it is tried. The exe's own
/// folder comes first: it is the one place a person can find without knowing
/// Windows' folder layout, and it is writable whenever the app was unzipped to
/// a normal folder.
fn log_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            paths.push(dir.join("jigsmith-startup.log"));
        }
    }
    paths.push(std::env::temp_dir().join("jigsmith-startup.log"));
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        paths.push(PathBuf::from(base).join("JigSmith").join("startup.log"));
    }
    paths
}

/// Append to the first log file that can be written.
fn append(line: &str) {
    use std::io::Write;
    for path in log_paths() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            let _ = writeln!(f, "{line}");
            return;
        }
    }
}

/// A native message box, so a failed start is never silent.
#[cfg(windows)]
fn alert(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "JigSmith 治具匠"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn alert(message: &str) {
    eprintln!("{message}");
}

/// Record every panic to a file (and say so on screen).
pub fn install_crash_log() {
    std::env::set_var("RUST_BACKTRACE", "full");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    append(&format!(
        "--- start t={stamp} exe={:?} cwd={:?} ---",
        std::env::current_exe(),
        std::env::current_dir()
    ));
    std::panic::set_hook(Box::new(|info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        append(&format!("!!! panic: {info}"));
        append(&format!("{backtrace}"));
        alert(&format!(
            "JigSmith 启动时崩溃了。\n\n{info}\n\n日志（jigsmith-startup.log）已写在 exe 同目录或 %TEMP%。"
        ));
    }));
}

/// The WebView2 profile folder, trying a few writable locations.
fn webview_data_dir(app: &tauri::App) -> PathBuf {
    if let Ok(dir) = app.path().app_local_data_dir() {
        let candidate = dir.join("WebView2");
        if std::fs::create_dir_all(&candidate).is_ok() {
            return candidate;
        }
    }
    let temp = std::env::temp_dir().join("jigsmith-webview2");
    if std::fs::create_dir_all(&temp).is_ok() {
        return temp;
    }
    let beside_exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("JigSmithData")))
        .unwrap_or_else(|| temp.clone());
    let _ = std::fs::create_dir_all(&beside_exe);
    beside_exe
}

pub fn run() {
    let mut builder = tauri::Builder::default();

    builder = builder.setup(|app| {
        let data_dir = webview_data_dir(app);
        append(&format!("--- webview data dir: {:?} ---", data_dir));
        match tauri::WebviewWindowBuilder::new(
            app,
            "main",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("JigSmith 治具匠")
        .inner_size(1320.0, 860.0)
        .min_inner_size(1000.0, 620.0)
        .resizable(true)
        .data_directory(data_dir)
        .build()
        {
            Ok(_) => {
                append("--- window built ---");
                Ok(())
            }
            Err(err) => {
                append(&format!("!!! window failed: {err}"));
                Err(Box::new(err) as Box<dyn std::error::Error>)
            }
        }
    });

    let result = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(tht::Engine::default())
        .invoke_handler(tauri::generate_handler![
            tht::analyze_step,
            tht::generate_fixture,
            tht::save_fixture,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => {
            app.run(|_handle, _event| {});
        }
        Err(err) => {
            append(&format!("!!! run failed: {err}"));
            alert(&format!(
                "JigSmith 无法启动。\n\n{err}\n\n日志已写在 exe 同目录或 %TEMP%\\jigsmith-startup.log。"
            ));
            std::process::exit(1);
        }
    }
}
