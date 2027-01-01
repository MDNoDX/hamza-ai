// Prevents an additional console window on Windows in release. Harmless on macOS.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    match hamza_desktop_lib::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            hamza_desktop_lib::startup::report(&e.to_string());
            std::process::ExitCode::FAILURE
        }
    }
}
