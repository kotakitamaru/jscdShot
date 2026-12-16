use std::path::Path;
use std::process::ExitCode;

use jscd_shot::platform::{self, clipboard_wl, notify, shell_wl};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("jscdShot: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(flag) if flag == clipboard_wl::SERVE_CLIPBOARD_FLAG => {
            clipboard_wl::serve_clipboard_from_stdin()
        }
        Some(flag) if flag == notify::NOTIFY_SAVED_FLAG => {
            let path = args.next().ok_or("Missing screenshot path")?;
            notify::show_saved_notification(Path::new(&path))
        }
        _ => shell_wl::run_overlay(platform::capture_all_monitors()?),
    }
}
