use std::path::Path;

use jscd_shot::platform;

fn main() {
    if std::env::args().any(|a| a == platform::clipboard_wl::SERVE_CLIPBOARD_FLAG) {
        if let Err(err) = platform::serve_clipboard_from_stdin() {
            eprintln!("jscdShot clipboard server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == platform::notify::NOTIFY_SAVED_FLAG) {
        if let Some(path) = args.next()
            && let Err(err) = platform::notify::show_saved_notification(Path::new(&path))
        {
            eprintln!("jscdShot notification error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let monitors = match platform::capture_all_monitors() {
        Ok(monitors) => monitors,
        Err(err) => {
            eprintln!("jscdShot capture error: {err}");
            std::process::exit(1);
        }
    };

    if let Err(err) = platform::run_overlay(monitors) {
        eprintln!("jscdShot error: {err}");
        std::process::exit(1);
    }
}
