#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args_os().skip(1).any(|arg| arg == "--mcp") {
        std::process::exit(confereai_lib::mcp::run());
    }
    confereai_lib::run()
}
