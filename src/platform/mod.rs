pub mod capture;
pub mod clipboard_wl;
pub mod file_uri;
pub mod folder_dialog;
pub mod gpu;
pub mod notify;
pub mod packs;
pub mod shell_wl;
pub mod update;
pub mod windows;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::LazyLock;

use zbus::blocking::Connection;

/// Best effort: starts this program again for work that outlives the overlay.
fn spawn_helper(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<Child> {
    Command::new(own_path()?)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Read once at startup, because Linux reports a different path after an update replaces the file.
fn own_path() -> Option<&'static Path> {
    static PATH: LazyLock<Option<PathBuf>> = LazyLock::new(|| std::env::current_exe().ok());
    PATH.as_deref()
}

/// What the command printed, or its error.
fn succeeded(output: Output) -> Result<String, String> {
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

fn session_bus() -> Result<Connection, String> {
    Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))
}

fn is_kde() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| names_kde(&desktop))
}

pub fn names_kde(current_desktop: &str) -> bool {
    current_desktop.split(':').any(|name| name == "KDE")
}
