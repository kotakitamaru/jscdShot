use std::path::Path;
use std::process::{Command, Stdio};

/// Best effort: the screenshot is already saved, so a missing `notify-send` is not an error.
pub fn notify_saved(path: &Path) {
    let _ = Command::new("notify-send")
        .args(["--app-name=jscdShot", "--icon=applets-screenshooter"])
        .arg("Screenshot saved")
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
