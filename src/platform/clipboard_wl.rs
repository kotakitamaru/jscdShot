use std::io::{Read, Write};
use std::process::{Command, Stdio};

use wl_clipboard_rs::copy::{MimeType, Options, Source};

pub const SERVE_CLIPBOARD_FLAG: &str = "--serve-clipboard";

/// Spawns a detached helper process (`jscdShot --serve-clipboard`) that serves
/// `image/png` on the Wayland clipboard until another app replaces it.
pub fn copy_png(png_bytes: &[u8]) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable: {e}"))?;

    let mut child = Command::new(exe)
        .arg(SERVE_CLIPBOARD_FLAG)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to spawn clipboard helper: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(png_bytes)
            .map_err(|e| format!("Failed to write PNG bytes to clipboard helper: {e}"))?;
    }

    Ok(())
}

/// Reads PNG bytes from stdin and blocks serving them on the Wayland clipboard
/// until another client takes ownership.
pub fn serve_clipboard_from_stdin() -> Result<(), String> {
    let mut png_bytes = Vec::new();
    std::io::stdin()
        .read_to_end(&mut png_bytes)
        .map_err(|e| format!("Failed to read PNG bytes from stdin: {e}"))?;

    let mut opts = Options::new();
    opts.foreground(true);
    opts.copy(
        Source::Bytes(png_bytes.into_boxed_slice()),
        MimeType::Specific("image/png".to_string()),
    )
    .map_err(|e| format!("Failed to serve image/png on Wayland clipboard: {e}"))
}
