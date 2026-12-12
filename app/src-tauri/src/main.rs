// Prevents an extra console window on Windows in release builds (no effect on Linux).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|a| a == "--version") {
        println!("local-android-studio {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|a| a == "cli").unwrap_or(false) {
        std::process::exit(las_lib::cli::main(args[1..].to_vec()));
    }
    las_lib::run()
}
