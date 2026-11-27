// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Claude runs this on every status line refresh: no stdout, always exit 0.
        Some("statusline") => std::process::exit(roster_lib::statusline::cli(&args[1..])),
        // One collection pass printed as JSON, for checking the backend without the window.
        Some("dump") => {
            let snap = roster_lib::collect::collect_once(&roster_lib::config::load());
            println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_default());
        }
        _ => roster_lib::run(),
    }
}
