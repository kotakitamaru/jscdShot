use std::io::{Read, Write};
use std::process::{Command, Stdio};

use wl_clipboard_rs::copy::{MimeType, Options, Source};
use wl_clipboard_rs::paste::{ClipboardType, MimeType as PasteType, Seat, get_contents};

use crate::platform::own_path;

pub const SERVE_CLIPBOARD_FLAG: &str = "--serve-clipboard";
const COPIED: &[u8] = b"copied";

/// Returns once the helper has put the image on the clipboard.
pub fn copy_png(png_bytes: &[u8]) -> Result<(), String> {
    let exe = own_path().ok_or("Failed to find the path of this program")?;

    let mut child = Command::new(exe)
        .arg(SERVE_CLIPBOARD_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn clipboard helper: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(png_bytes)
            .map_err(|e| format!("Failed to write PNG bytes to clipboard helper: {e}"))?;
    }

    let mut answer = [0; COPIED.len()];
    let mut stdout = child
        .stdout
        .take()
        .ok_or("No answer from clipboard helper")?;
    stdout
        .read_exact(&mut answer)
        .map_err(|_| "The clipboard helper could not copy the image".to_string())
}

pub fn read_text() -> Result<String, String> {
    let fail = |e: &dyn std::fmt::Display| format!("Failed to read the clipboard: {e}");
    let (mut pipe, _) = get_contents(ClipboardType::Regular, Seat::Unspecified, PasteType::Text)
        .map_err(|e| fail(&e))?;
    let mut text = String::new();
    pipe.read_to_string(&mut text).map_err(|e| fail(&e))?;
    Ok(text)
}

pub fn serve_clipboard_from_stdin() -> Result<(), String> {
    let mut png_bytes = Vec::new();
    std::io::stdin()
        .read_to_end(&mut png_bytes)
        .map_err(|e| format!("Failed to read PNG bytes from stdin: {e}"))?;

    let fail = |e| format!("Failed to serve image/png on Wayland clipboard: {e}");
    let mut opts = Options::new();
    opts.foreground(true);
    let copy = opts
        .prepare_copy(
            Source::Bytes(png_bytes.into_boxed_slice()),
            MimeType::Specific("image/png".to_string()),
        )
        .map_err(fail)?;
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(COPIED).and_then(|()| stdout.flush());
    copy.serve().map_err(fail)
}
