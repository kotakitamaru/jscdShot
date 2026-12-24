use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use jscd_shot::ocr::pack::Pack;
use jscd_shot::platform::{capture, clipboard_wl, gpu, notify, packs, shell_wl, update, windows};

/// Extra time after the screenshots are ready. The list normally arrives before them.
const WINDOWS_TIMEOUT: Duration = Duration::from_millis(50);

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
            // Versions before 0.7.0 only copy images, and can still be open after an update.
            let kind = args.next().unwrap_or(clipboard_wl::PNG.into());
            clipboard_wl::serve_clipboard_from_stdin(&kind.to_string_lossy())
        }
        Some(flag) if flag == notify::NOTIFY_SAVED_FLAG => {
            let path = args.next().ok_or("Missing screenshot path")?;
            notify::show_saved_notification(Path::new(&path))
        }
        Some(flag) if flag == update::CHECK_UPDATE_FLAG => update::check(),
        Some(flag) if flag == update::INSTALL_UPDATE_FLAG => {
            let version = args.next().ok_or("Missing version")?;
            let version = version.to_str().and_then(update::Version::parse);
            update::install_and_notify(version.ok_or("Invalid version")?)
        }
        Some(flag) if flag == packs::INSTALL_PACK_FLAG => {
            let name = args.next().ok_or("Missing language")?;
            let pack = name.to_str().and_then(Pack::from_name);
            packs::install(pack.ok_or("Unknown language")?)
        }
        _ => {
            // SAFETY: no thread has been started yet.
            unsafe { gpu::select_drivers() };
            let warm_up = gpu::warm_up();
            let windows = windows::list_in_background();
            let monitors = capture::all_monitors()?;
            let windows = windows.recv_timeout(WINDOWS_TIMEOUT).unwrap_or_default();
            // Kept alive so the driver stays loaded until the overlay uses it.
            let _instance = warm_up.join();
            shell_wl::run_overlay(monitors, windows)?;
            update::check_in_background();
            Ok(())
        }
    }
}
