//! Imp Lab launcher: starts the current build of the build channel it sits in, then exits.
//!
//! It exits right away, so it never holds its own file open for long and a new export can
//! replace it. Arguments pass through to the app. On failure it writes `launcher-error.txt`
//! beside itself (there is no console to print to).

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use imp_lab_launcher::current_build_exe;

const ERROR_FILE: &str = "launcher-error.txt";

fn launch() -> Result<(), String> {
    let exe = env::current_exe().map_err(|e| format!("cannot find the launcher: {e}"))?;
    let root = exe
        .parent()
        .ok_or("the launcher has no folder")?
        .to_path_buf();
    let app = current_build_exe(&root).map_err(|e| e.to_string())?;
    let build_dir = app.parent().map(PathBuf::from).unwrap_or_else(|| root.clone());
    Command::new(&app)
        .args(env::args_os().skip(1))
        .current_dir(build_dir)
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", app.display()))?;
    Ok(())
}

fn main() -> ExitCode {
    match launch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            let path = env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(ERROR_FILE)))
                .unwrap_or_else(|| PathBuf::from(ERROR_FILE));
            let _ = fs::write(path, format!("Imp Lab launcher: {message}\n"));
            eprintln!("Imp Lab launcher: {message}");
            ExitCode::FAILURE
        }
    }
}
