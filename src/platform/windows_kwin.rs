use std::path::Path;

use zbus::blocking::{Connection, MessageIterator};

use crate::geometry::Rect;
use crate::platform::capture_kwin;

const SERVICE: &str = "org.kde.KWin";
const SCRIPTING: &str = "org.kde.kwin.Scripting";
const REPLY: &str = "Windows";

/// KWin only tells scripts where windows are, so this runs one that calls back over D-Bus.
pub fn list() -> Result<Vec<Rect>, String> {
    let bus = capture_kwin::connect()?;
    let name = format!("jscdShot-windows-{}", std::process::id());
    let path = dirs::runtime_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("{name}.js"));

    let reply = run_script(&bus, &name, &path);
    let _ = bus.call_method(
        Some(SERVICE),
        "/Scripting",
        Some(SCRIPTING),
        "unloadScript",
        &name,
    );
    let _ = std::fs::remove_file(&path);
    reply.map(|reply| parse(&reply)).map_err(|e| e.to_string())
}

fn run_script(bus: &Connection, name: &str, path: &Path) -> zbus::Result<String> {
    let address = bus.unique_name().map(|name| name.as_str()).unwrap_or("");
    std::fs::write(path, script(address))?;

    let messages = MessageIterator::from(bus);
    let id: i32 = bus
        .call_method(
            Some(SERVICE),
            "/Scripting",
            Some(SCRIPTING),
            "loadScript",
            &(path.to_string_lossy(), name),
        )?
        .body()
        .deserialize()?;
    bus.call_method(
        Some(SERVICE),
        format!("/Scripting/Script{id}"),
        Some("org.kde.kwin.Script"),
        "run",
        &(),
    )?;

    for message in messages {
        let message = message?;
        if message.header().member().is_some_and(|m| m == REPLY) {
            return message.body().deserialize();
        }
    }
    Err(zbus::Error::Failure("KWin closed the connection".into()))
}

/// Leaves out KWin's own invisible windows, which are transparent or hidden from the switcher.
fn script(address: &str) -> String {
    format!(
        r#"
const windows = workspace.stackingOrder.filter((w) =>
    w.managed && !w.specialWindow && !w.minimized && !w.skipSwitcher && w.opacity > 0
    && (w.desktops.length === 0 || w.desktops.includes(workspace.currentDesktop))
    && (w.activities.length === 0 || w.activities.includes(workspace.currentActivity)));
const areas = windows.reverse().map((w) => w.frameGeometry);
callDBus("{address}", "/", "io.github.kotakitamaru.jscdShot", "{REPLY}",
    areas.map((a) => [a.x, a.y, a.width, a.height].join(" ")).join("\n"));
"#
    )
}

/// One window per line: x, y, width and height.
pub fn parse(reply: &str) -> Vec<Rect> {
    reply
        .lines()
        .filter_map(|line| {
            let mut numbers = line.split(' ').map(|n| n.parse::<f32>().ok());
            let mut next = || numbers.next().flatten();
            Some(Rect::new(next()?, next()?, next()?, next()?))
        })
        .collect()
}
