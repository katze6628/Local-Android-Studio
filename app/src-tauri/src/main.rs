// Prevents an extra console window on Windows in release builds (no effect on Linux).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("local-android-studio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    las_lib::run()
}
