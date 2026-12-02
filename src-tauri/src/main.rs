#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::process::ExitCode;

use wintune_core::commands::{self, AppState};
use wintune_core::{init_logging, AppPaths};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("WinTune Studio failed: {e}");
            eprintln!("WinTune Studio failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let paths = AppPaths::from_env().map_err(|e| format!("resolve app paths: {e}"))?;
    paths
        .ensure_dirs()
        .map_err(|e| format!("create app directories: {e}"))?;

    let _log_guard =
        init_logging(&paths.logs_dir, "info").map_err(|e| format!("init logging: {e}"))?;

    let state = AppState::new(paths);

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(commands::invoke_handler())
        .run(tauri::generate_context!())
        .map_err(|e| format!("tauri runtime error: {e}"))
}
