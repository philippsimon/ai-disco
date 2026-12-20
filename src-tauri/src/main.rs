// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The app starts itself again as a low-priority stem worker (#271).
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some(ai_disco_engine::stems::worker::ARG) {
        std::process::exit(ai_disco_engine::stems::worker::main(&args[1..]));
    }
    ai_disco_lib::run()
}
