use std::io::{Read, Write};
use std::process::{Command, Stdio};

use wl_clipboard_rs::copy::{MimeType, Options, Source};
use wl_clipboard_rs::paste::{ClipboardType, MimeType as PasteType, Seat, get_contents};

use crate::platform::own_path;

pub const SERVE_CLIPBOARD_FLAG: &str = "--serve-clipboard";
const COPIED: &[u8] = b"copied";

const TEXT: &str = "text";
pub const PNG: &str = "image/png";

pub fn copy_png(png: &[u8]) -> Result<(), String> {
    copy(PNG, png)
}

pub fn copy_text(text: &str) -> Result<(), String> {
    copy(TEXT, text.as_bytes())
}

/// Returns once the helper has put the content on the clipboard.
fn copy(kind: &str, content: &[u8]) -> Result<(), String> {
    let exe = own_path().ok_or("Failed to find the path of this program")?;

    let mut child = Command::new(exe)
        .args([SERVE_CLIPBOARD_FLAG, kind])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn clipboard helper: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(content)
            .map_err(|e| format!("Failed to write to the clipboard helper: {e}"))?;
    }

    let mut answer = [0; COPIED.len()];
    let mut stdout = child
        .stdout
        .take()
        .ok_or("No answer from clipboard helper")?;
    stdout
        .read_exact(&mut answer)
        .map_err(|_| "The clipboard helper could not copy".to_string())
}

pub fn read_text() -> Result<String, String> {
    let fail = |e: &dyn std::fmt::Display| format!("Failed to read the clipboard: {e}");
    let (mut pipe, _) = get_contents(ClipboardType::Regular, Seat::Unspecified, PasteType::Text)
        .map_err(|e| fail(&e))?;
    let mut text = String::new();
    pipe.read_to_string(&mut text).map_err(|e| fail(&e))?;
    Ok(text)
}

pub fn serve_clipboard_from_stdin(kind: &str) -> Result<(), String> {
    let mut content = Vec::new();
    std::io::stdin()
        .read_to_end(&mut content)
        .map_err(|e| format!("Failed to read the content from stdin: {e}"))?;

    let fail = |e| format!("Failed to serve the Wayland clipboard: {e}");
    let kind = match kind {
        TEXT => MimeType::Text,
        kind => MimeType::Specific(kind.to_string()),
    };
    let mut opts = Options::new();
    opts.foreground(true);
    let copy = opts
        .prepare_copy(Source::Bytes(content.into_boxed_slice()), kind)
        .map_err(fail)?;
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(COPIED).and_then(|()| stdout.flush());
    copy.serve().map_err(fail)
}
