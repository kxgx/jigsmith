//! JigSmith — generate 3D-printable through-hole soldering fixtures from a PCB
//! 3D STEP model. A fork of Mason (MIT), rebuilt around a slim in-house
//! parametric kernel: no Python, no CAD kernel download, no boolean engine.

pub mod tht;

pub use tht::*;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(tht::Engine::default())
        .invoke_handler(tauri::generate_handler![
            tht::analyze_step,
            tht::generate_fixture,
            tht::save_fixture,
        ])
        .run(tauri::generate_context!())
        .expect("error while running JigSmith");
}
