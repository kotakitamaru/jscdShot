mod app;
mod export;
mod geometry;
mod platform;
mod selection;
mod ui;

fn main() {
    if std::env::args().any(|a| a == platform::clipboard_wl::SERVE_CLIPBOARD_FLAG) {
        if let Err(err) = platform::serve_clipboard_from_stdin() {
            eprintln!("jscdShot clipboard server error: {err}");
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
