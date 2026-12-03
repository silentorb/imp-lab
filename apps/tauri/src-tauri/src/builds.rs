//! Build handoff: a build running from a build channel (`<root>/builds/<id>/`, see
//! `imp_lab_launcher`) notices when `current.json` names a newer build and, when the webview
//! asks, starts that build with a snapshot of the open documents and exits.
//!
//! Outside a channel (dev runs, a single-folder export) none of this does anything.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::Duration;

use imp_lab_launcher::{channel_of_exe, current_build_exe, read_current, BuildChannel};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::user_state::{self, UserDir};

/// Event the webview gets when `current.json` names a build other than this one.
pub const BUILD_AVAILABLE_EVENT: &str = "lab://build-available";
/// Command-line flag the new build gets: the path of the handoff snapshot.
pub const HANDOFF_ARG: &str = "--handoff";
const HANDOFF_FILE: &str = "handoff.json";
const POLL_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BuildAvailable {
    id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildChannelInfo {
    own_id: String,
    latest_id: Option<String>,
}

/// This process's build channel, if it runs from one.
fn channel() -> Option<&'static BuildChannel> {
    static CHANNEL: OnceLock<Option<BuildChannel>> = OnceLock::new();
    CHANNEL
        .get_or_init(|| std::env::current_exe().ok().and_then(|exe| channel_of_exe(&exe)))
        .as_ref()
}

/// Polls `current.json` and tells the webview once per newer build id.
pub fn spawn_build_poller(app: AppHandle) {
    let Some(channel) = channel() else {
        return;
    };
    eprintln!(
        "imp-lab builds: running build {} of {}",
        channel.own_id,
        channel.root.display()
    );
    std::thread::spawn(move || {
        let mut announced: Option<String> = None;
        loop {
            std::thread::sleep(POLL_INTERVAL);
            let Ok(latest) = read_current(&channel.root) else {
                continue;
            };
            if latest == channel.own_id || announced.as_deref() == Some(latest.as_str()) {
                continue;
            }
            if let Err(err) = app.emit(BUILD_AVAILABLE_EVENT, BuildAvailable { id: latest.clone() }) {
                eprintln!("imp-lab builds: failed to emit {BUILD_AVAILABLE_EVENT}: {err}");
            }
            announced = Some(latest);
        }
    });
}

/// This build and the channel's current one (`None` outside a channel).
#[tauri::command]
pub fn build_channel_info() -> Option<BuildChannelInfo> {
    let channel = channel()?;
    Some(BuildChannelInfo {
        own_id: channel.own_id.clone(),
        latest_id: read_current(&channel.root).ok(),
    })
}

fn handoff_path() -> PathBuf {
    UserDir::resolve()
        .map(|dir| dir.path().to_path_buf())
        .unwrap_or_else(std::env::temp_dir)
        .join(HANDOFF_FILE)
}

/// Starts the channel's current build with `snapshot_json` (the open documents) and exits.
#[tauri::command]
pub fn handoff_to_build(app: AppHandle, snapshot_json: String) -> Result<(), String> {
    let channel = channel().ok_or("not running from a build channel")?;
    let latest = read_current(&channel.root).map_err(|e| e.to_string())?;
    if latest == channel.own_id {
        return Err("already running the current build".into());
    }
    let exe = current_build_exe(&channel.root).map_err(|e| e.to_string())?;

    let path = handoff_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("handoff dir: {e}"))?;
    }
    user_state::write_atomic(&path, snapshot_json.as_bytes())
        .map_err(|e| format!("write handoff: {e}"))?;
    // Exiting skips the window's close event: save geometry and UI state now.
    user_state::capture_window_state(&app);
    user_state::flush_store(&app);

    let build_dir = exe.parent().unwrap_or(Path::new("."));
    Command::new(&exe)
        .arg(HANDOFF_ARG)
        .arg(&path)
        .current_dir(build_dir)
        .spawn()
        .map_err(|e| {
            let _ = std::fs::remove_file(&path);
            format!("cannot start build {latest}: {e}")
        })?;
    eprintln!("imp-lab builds: handed off to build {latest}");
    app.exit(0);
    Ok(())
}

/// The handoff path from this process's arguments (`--handoff <path>`).
fn handoff_arg(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if arg == HANDOFF_ARG {
            return args.next().map(PathBuf::from);
        }
    }
    None
}

/// The snapshot a previous build handed this one (once: the file is deleted after reading).
#[tauri::command]
pub fn take_handoff() -> Option<String> {
    let path = handoff_arg(std::env::args())?;
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_handoff_arg() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            handoff_arg(args(&["imp-lab", "--handoff", "/c/h.json"])),
            Some(PathBuf::from("/c/h.json"))
        );
        assert_eq!(handoff_arg(args(&["imp-lab"])), None);
        assert_eq!(handoff_arg(args(&["imp-lab", "--handoff"])), None);
    }
}
