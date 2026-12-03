//! Imp Lab build channel.
//!
//! A build channel is a folder holding several complete builds and a pointer to the current one:
//!
//! ```text
//! <root>/
//!   current.json              {"version":1,"build":"<id>"}
//!   imp-lab.exe               the launcher (starts the current build)
//!   builds/<id>/imp-lab.exe   one complete build (app + its extensions pack)
//! ```
//!
//! Each build lives in its own folder, so a new build never overwrites files a running one holds
//! open. The launcher starts whatever `current.json` names. A running build that finds itself in
//! `builds/` notices when `current.json` moves on and can hand off to the newer build.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// The pointer file at the channel root.
pub const CURRENT_FILE: &str = "current.json";
/// Folder under the channel root holding one folder per build.
pub const BUILDS_DIR: &str = "builds";
/// Supported `current.json` version.
pub const CURRENT_VERSION: u64 = 1;

/// File name of the app inside a build folder.
pub const APP_EXE: &str = if cfg!(windows) { "imp-lab.exe" } else { "imp-lab" };

/// Failures reading a build channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelError {
    /// `current.json` could not be read.
    Read(String),
    /// `current.json` is not a supported pointer.
    Invalid(String),
    /// The build `current.json` names has no app.
    MissingBuild(PathBuf),
}

impl fmt::Display for ChannelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChannelError::Read(msg) => write!(f, "cannot read {CURRENT_FILE}: {msg}"),
            ChannelError::Invalid(msg) => write!(f, "invalid {CURRENT_FILE}: {msg}"),
            ChannelError::MissingBuild(path) => {
                write!(f, "current build is missing its app: {}", path.display())
            }
        }
    }
}

impl std::error::Error for ChannelError {}

/// Whether `id` is a plain folder name (no separators, not `.` / `..`).
pub fn is_valid_build_id(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && !id.contains(['/', '\\', ':'])
        && !id.starts_with('.')
}

/// The build id a `current.json` document names.
pub fn parse_current(json: &str) -> Result<String, ChannelError> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| ChannelError::Invalid(e.to_string()))?;
    let version = value.get("version").and_then(|v| v.as_u64());
    if version != Some(CURRENT_VERSION) {
        return Err(ChannelError::Invalid(format!(
            "unsupported version {:?}",
            value.get("version")
        )));
    }
    let id = value
        .get("build")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ChannelError::Invalid("missing build".into()))?;
    if !is_valid_build_id(id) {
        return Err(ChannelError::Invalid(format!("bad build id `{id}`")));
    }
    Ok(id.to_string())
}

/// The current build id of the channel at `root`.
pub fn read_current(root: &Path) -> Result<String, ChannelError> {
    let text = fs::read_to_string(root.join(CURRENT_FILE))
        .map_err(|e| ChannelError::Read(e.to_string()))?;
    parse_current(&text)
}

/// The app of build `id` in the channel at `root`.
pub fn build_exe(root: &Path, id: &str) -> PathBuf {
    root.join(BUILDS_DIR).join(id).join(APP_EXE)
}

/// The app of the current build, checked to exist.
pub fn current_build_exe(root: &Path) -> Result<PathBuf, ChannelError> {
    let exe = build_exe(root, &read_current(root)?);
    if exe.is_file() {
        Ok(exe)
    } else {
        Err(ChannelError::MissingBuild(exe))
    }
}

/// A running build's place in its channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildChannel {
    /// Channel root (holds `current.json`).
    pub root: PathBuf,
    /// The running build's id (its folder name).
    pub own_id: String,
}

/// The channel an app at `exe` belongs to: its folder sits in `builds/` and the folder above
/// holds `current.json`. `None` for any other layout (a dev build, a plain copy of the exe).
pub fn channel_of_exe(exe: &Path) -> Option<BuildChannel> {
    let build_dir = exe.parent()?;
    let builds = build_dir.parent()?;
    if builds.file_name()? != BUILDS_DIR {
        return None;
    }
    let own_id = build_dir.file_name()?.to_str()?.to_string();
    if !is_valid_build_id(&own_id) {
        return None;
    }
    let root = builds.parent()?.to_path_buf();
    if !root.join(CURRENT_FILE).is_file() {
        return None;
    }
    Some(BuildChannel { root, own_id })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel_with(ids: &[&str], current: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().expect("tempdir");
        for id in ids {
            let build = dir.path().join(BUILDS_DIR).join(id);
            fs::create_dir_all(&build).expect("mkdir");
            fs::write(build.join(APP_EXE), b"").expect("exe");
        }
        fs::write(
            dir.path().join(CURRENT_FILE),
            format!(r#"{{"version":1,"build":"{current}"}}"#),
        )
        .expect("current");
        dir
    }

    #[test]
    fn parses_the_current_build() {
        assert_eq!(
            parse_current(r#"{"version":1,"build":"20261203-101500"}"#).unwrap(),
            "20261203-101500"
        );
    }

    #[test]
    fn rejects_bad_pointers() {
        assert!(parse_current(r#"{"version":2,"build":"a"}"#).is_err());
        assert!(parse_current(r#"{"version":1}"#).is_err());
        assert!(parse_current("not json").is_err());
        for bad in ["", "..", "../x", "a/b", r"a\b", "c:x", ".partial"] {
            let json = serde_json::json!({"version": 1, "build": bad}).to_string();
            assert!(parse_current(&json).is_err(), "accepted {bad:?}");
        }
    }

    #[test]
    fn current_build_exe_needs_the_app() {
        let dir = channel_with(&["b1"], "b1");
        assert_eq!(
            current_build_exe(dir.path()).unwrap(),
            dir.path().join("builds/b1").join(APP_EXE)
        );
        let missing = channel_with(&["b1"], "b2");
        assert!(matches!(
            current_build_exe(missing.path()),
            Err(ChannelError::MissingBuild(_))
        ));
    }

    #[test]
    fn finds_the_channel_of_a_build() {
        let dir = channel_with(&["b1", "b2"], "b2");
        let exe = dir.path().join("builds/b1").join(APP_EXE);
        assert_eq!(
            channel_of_exe(&exe),
            Some(BuildChannel {
                root: dir.path().to_path_buf(),
                own_id: "b1".into()
            })
        );
    }

    #[test]
    fn other_layouts_have_no_channel() {
        let dir = channel_with(&["b1"], "b1");
        // The launcher / a single-layout app at the root.
        assert_eq!(channel_of_exe(&dir.path().join(APP_EXE)), None);
        // A builds/ folder without current.json.
        fs::remove_file(dir.path().join(CURRENT_FILE)).unwrap();
        assert_eq!(
            channel_of_exe(&dir.path().join("builds/b1").join(APP_EXE)),
            None
        );
    }
}
