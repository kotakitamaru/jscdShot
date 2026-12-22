use std::collections::HashMap;
use std::fmt::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use zbus::blocking::proxy::SignalIterator;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

use crate::platform::spawn_helper;

pub const NOTIFY_SAVED_FLAG: &str = "--notify-saved";

const APP_ICON: &str = "jscdShot";
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const SERVER_TIMEOUT: i32 = -1;
const UPDATE_TIMEOUT_MS: i32 = 30_000;
const INSTALL_ACTION: &str = "install";
const SKIP_ACTION: &str = "skip";

/// Best effort: the screenshot is already saved, so notification problems are not an error.
/// Runs in a separate process because the app exits before the notification is clicked.
pub fn notify_saved(path: &Path) {
    spawn_helper([NOTIFY_SAVED_FLAG.as_ref(), path.as_os_str()]);
}

pub fn show_saved_notification(path: &Path) -> Result<(), String> {
    let bus = connect()?;
    let clicked = ask(
        &bus,
        "Screenshot saved",
        &path.display().to_string(),
        &["default", "Open folder"],
        SERVER_TIMEOUT,
    )?;
    if let Some(click) = clicked {
        reveal_in_file_manager(&bus, path, &click.activation_token)?;
    }
    Ok(())
}

pub enum UpdateAnswer {
    Install,
    Skip,
    Later,
}

pub fn offer_update(version: &str) -> Result<UpdateAnswer, String> {
    let clicked = ask(
        &connect()?,
        &format!("jscdShot {version} is available"),
        concat!(
            "Get the latest features and fixes. Your current version is ",
            env!("CARGO_PKG_VERSION"),
            "."
        ),
        &[
            INSTALL_ACTION,
            "Update",
            "later",
            "Later",
            SKIP_ACTION,
            "Skip this version",
        ],
        UPDATE_TIMEOUT_MS,
    )?;
    Ok(match clicked.as_ref().map(|click| click.action.as_str()) {
        Some(INSTALL_ACTION) => UpdateAnswer::Install,
        Some(SKIP_ACTION) => UpdateAnswer::Skip,
        _ => UpdateAnswer::Later,
    })
}

pub fn show_update_result(version: &str, result: &Result<(), String>) -> Result<(), String> {
    let (title, body) = match result {
        Ok(()) => (
            format!("jscdShot was updated to {version}"),
            "The new version is ready for your next screenshot.",
        ),
        Err(err) => (
            format!("jscdShot {version} could not be installed"),
            err.as_str(),
        ),
    };
    send(
        &notifications(&connect()?)?,
        &title,
        body,
        &[],
        SERVER_TIMEOUT,
    )
    .map(|_| ())
    .map_err(describe)
}

struct Click {
    action: String,
    activation_token: String,
}

fn connect() -> Result<Connection, String> {
    Connection::session().map_err(|e| format!("Failed to connect to session D-Bus: {e}"))
}

fn describe(error: zbus::Error) -> String {
    format!("Failed to show notification: {error}")
}

fn notifications(bus: &Connection) -> Result<Proxy<'static>, String> {
    Proxy::new(
        bus,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .map_err(describe)
}

fn send(
    notifications: &Proxy,
    title: &str,
    body: &str,
    actions: &[&str],
    timeout_ms: i32,
) -> zbus::Result<u32> {
    // Keeps a notification with its own timeout out of the history, where its buttons would be dead.
    let transient = timeout_ms != SERVER_TIMEOUT;
    notifications.call(
        "Notify",
        &(
            "jscdShot",
            0u32,
            APP_ICON,
            title,
            body,
            actions,
            HashMap::from([("transient", Value::from(transient))]),
            timeout_ms,
        ),
    )
}

/// Returns the clicked action, or `None` if the notification closed without one. Ends the process
/// if there is no answer at all.
fn ask(
    bus: &Connection,
    title: &str,
    body: &str,
    actions: &[&str],
    timeout_ms: i32,
) -> Result<Option<Click>, String> {
    std::thread::spawn(|| {
        std::thread::sleep(ANSWER_TIMEOUT);
        std::process::exit(0);
    });

    let notifications = notifications(bus)?;
    let signals = notifications.receive_all_signals().map_err(describe)?;
    let id = send(&notifications, title, body, actions, timeout_ms).map_err(describe)?;
    wait_for_click(signals, id).map_err(describe)
}

fn wait_for_click(signals: SignalIterator, id: u32) -> zbus::Result<Option<Click>> {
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
            Some("ActionInvoked") => {
                let (signal_id, action): (u32, String) = body.deserialize()?;
                if signal_id == id {
                    return Ok(Some(Click {
                        action,
                        activation_token,
                    }));
                }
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
