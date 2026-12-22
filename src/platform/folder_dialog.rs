use std::collections::HashMap;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::platform::file_uri::path_from_uri;
use crate::platform::session_bus;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const CHOSEN: u32 = 0;

/// Opens the system's folder dialog. Returns `None` if it was closed without choosing.
pub fn choose(current: &Path) -> Result<Option<PathBuf>, String> {
    let bus = session_bus()?;
    ask(&bus, current).map_err(|e| format!("Failed to open the folder dialog: {e}"))
}

fn ask(bus: &Connection, current: &Path) -> zbus::Result<Option<PathBuf>> {
    let token = format!("jscdShot{}", std::process::id());
    let sender = bus.unique_name().map(|name| name.as_str()).unwrap_or("");
    let sender = sender.trim_start_matches(':').replace('.', "_");
    let request = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    // The portal answers with a signal, which could come before the method returns.
    let request = Proxy::new(bus, PORTAL, request, "org.freedesktop.portal.Request")?;
    let mut answers = request.receive_signal("Response")?;

    let mut folder = current.as_os_str().as_bytes().to_vec();
    folder.push(0);
    let options = HashMap::from([
        ("handle_token", Value::from(token)),
        ("directory", Value::from(true)),
        ("current_folder", Value::from(folder)),
    ]);
    let _: OwnedObjectPath = bus
        .call_method(
            Some(PORTAL),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.FileChooser"),
            "OpenFile",
            &("", "Save screenshots to", options),
        )?
        .body()
        .deserialize()?;

    let answer = answers
        .next()
        .ok_or_else(|| zbus::Error::Failure("it closed without an answer".into()))?;
    let body = answer.body();
    let (code, mut results): (u32, HashMap<String, OwnedValue>) = body.deserialize()?;
    if code != CHOSEN {
        return Ok(None);
    }
    let uris: Vec<String> = match results.remove("uris") {
        Some(uris) => uris.try_into()?,
        None => Vec::new(),
    };
    Ok(uris.first().and_then(|uri| path_from_uri(uri)))
}
