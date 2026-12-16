use std::collections::HashMap;
use std::fmt::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

pub const NOTIFY_SAVED_FLAG: &str = "--notify-saved";

const APP_ICON: &str = "applets-screenshooter";
const CLICK_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Best effort: the screenshot is already saved, so notification problems are not an error.
/// Runs in a separate process because the app exits before the notification is clicked.
pub fn notify_saved(path: &Path) {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let _ = Command::new(exe)
        .arg(NOTIFY_SAVED_FLAG)
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

pub fn show_saved_notification(path: &Path) -> Result<(), String> {
    std::thread::spawn(|| {
        std::thread::sleep(CLICK_TIMEOUT);
        std::process::exit(0);
    });

    let bus =
        Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))?;
    if let Some(activation_token) =
        wait_for_click(&bus, path).map_err(|e| format!("Failed to show notification: {e}"))?
    {
        reveal_in_file_manager(&bus, path, &activation_token)?;
    }
    Ok(())
}

/// Returns the window activation token if the notification was clicked.
fn wait_for_click(bus: &Connection, path: &Path) -> zbus::Result<Option<String>> {
    let notifications = Proxy::new(
        bus,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )?;
    let signals = notifications.receive_all_signals()?;

    let id: u32 = notifications.call(
        "Notify",
        &(
            "jscdShot",
            0u32,
            APP_ICON,
            "Screenshot saved",
            path.display().to_string(),
            ["default", "Open folder"].as_slice(),
            HashMap::<&str, Value>::new(),
            -1i32,
        ),
    )?;

    let mut activation_token = String::new();
    for signal in signals {
        let header = signal.header();
        let body = signal.body();
        match header.member().map(|member| member.as_str()) {
            Some("ActivationToken") => {
                let (signal_id, token): (u32, String) = body.deserialize()?;
                if signal_id == id {
                    activation_token = token;
                }
            }
            Some("ActionInvoked") if body.deserialize::<(u32, String)>()?.0 == id => {
                return Ok(Some(activation_token));
            }
            Some("NotificationClosed") if body.deserialize::<(u32, u32)>()?.0 == id => {
                return Ok(None);
            }
            _ => {}
        }
    }
    Ok(None)
}

fn reveal_in_file_manager(
    bus: &Connection,
    path: &Path,
    activation_token: &str,
) -> Result<(), String> {
    let shown = bus.call_method(
        Some("org.freedesktop.FileManager1"),
        "/org/freedesktop/FileManager1",
        Some("org.freedesktop.FileManager1"),
        "ShowItems",
        &([file_uri(path)].as_slice(), activation_token),
    );
    if shown.is_ok() {
        return Ok(());
    }

    let dir = path.parent().unwrap_or(path);
    Command::new("xdg-open")
        .arg(dir)
        .env("XDG_ACTIVATION_TOKEN", activation_token)
        .status()
        .map(|_| ())
        .map_err(|e| format!("Failed to open {}: {e}", dir.display()))
}

pub fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            uri.push(byte as char);
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}
