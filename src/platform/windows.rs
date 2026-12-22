use std::sync::mpsc::{self, Receiver};

use crate::geometry::Rect;
use crate::platform::{is_kde, windows_hyprland, windows_kwin};

/// Lists the visible windows, front to back, in global logical coordinates. Sends nothing on
/// desktops that do not tell where windows are.
pub fn list_in_background() -> Receiver<Vec<Rect>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let windows = if is_kde() {
            windows_kwin::list()
        } else if let Some(socket) = windows_hyprland::socket_path() {
            windows_hyprland::list(&socket)
        } else {
            return;
        };
        match windows {
            Ok(windows) => drop(sender.send(windows)),
            Err(err) => eprintln!("jscdShot: windows cannot be selected: {err}"),
        }
    });
    receiver
}
