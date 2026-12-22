use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::geometry::Rect;

/// `None` outside Hyprland.
pub fn socket_path() -> Option<PathBuf> {
    let instance = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let dir = dirs::runtime_dir()?.join("hypr").join(instance);
    Some(dir.join(".socket.sock"))
}

pub fn list(socket: &Path) -> Result<Vec<Rect>, String> {
    let monitors = request(socket, "j/monitors")?;
    let clients = request(socket, "j/clients")?;
    parse(&monitors, &clients)
}

fn request(socket: &Path, command: &str) -> Result<String, String> {
    let ask = || {
        let mut stream = UnixStream::connect(socket)?;
        stream.write_all(command.as_bytes())?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply)?;
        Ok(reply)
    };
    ask().map_err(|e: std::io::Error| format!("Hyprland did not answer {command}: {e}"))
}

pub fn parse(monitors: &str, clients: &str) -> Result<Vec<Rect>, String> {
    let read = |json| -> Result<Vec<Value>, String> {
        serde_json::from_str(json).map_err(|e| format!("Unexpected Hyprland reply: {e}"))
    };
    let shown: Vec<Value> = read(monitors)?
        .iter()
        .flat_map(|m| {
            [
                &m["activeWorkspace"]["name"],
                &m["specialWorkspace"]["name"],
            ]
        })
        .filter(|name| name.as_str().is_some_and(|name| !name.is_empty()))
        .cloned()
        .collect();

    let mut windows: Vec<Value> = read(clients)?
        .into_iter()
        .filter(|w| w["mapped"] != false && w["hidden"] != true && w["visible"] != false)
        .filter(|w| shown.contains(&w["workspace"]["name"]))
        .collect();
    // Hyprland lists windows back to front, but does not say that it paints floating windows above
    // tiled ones and fullscreen windows above both.
    windows.reverse();
    windows.sort_by_key(|w| {
        let fullscreen = w["fullscreen"] == true || w["fullscreen"].as_i64().unwrap_or(0) > 0;
        (!fullscreen, w["floating"] != true)
    });
    Ok(windows.iter().filter_map(area).collect())
}

fn area(window: &Value) -> Option<Rect> {
    let number = |key: &str, idx: usize| Some(window[key][idx].as_f64()? as f32);
    Some(Rect::new(
        number("at", 0)?,
        number("at", 1)?,
        number("size", 0)?,
        number("size", 1)?,
    ))
}
