// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    jigsmith_lib::install_crash_log();
    jigsmith_lib::run()
}
