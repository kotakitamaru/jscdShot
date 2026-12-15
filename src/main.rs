mod geometry;
mod platform;

fn main() {
    if std::env::args().any(|a| a == platform::clipboard_wl::SERVE_CLIPBOARD_FLAG) {
        if let Err(err) = platform::serve_clipboard_from_stdin() {
            eprintln!("jscdShot clipboard server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    let t0 = std::time::Instant::now();
    let monitors = match platform::capture_all_monitors() {
        Ok(monitors) => monitors,
        Err(err) => {
            eprintln!("jscdShot capture error: {err}");
            std::process::exit(1);
        }
    };

    eprintln!(
        "Captured {} monitor(s) in {:.1}ms:",
        monitors.len(),
        t0.elapsed().as_secs_f64() * 1000.0
    );
    for m in &monitors {
        eprintln!(
            "  {} logical=({:.0},{:.0} {:.0}x{:.0}) physical={}x{} scale={:.2}",
            m.name,
            m.logical_rect.x,
            m.logical_rect.y,
            m.logical_rect.width,
            m.logical_rect.height,
            m.physical_size.0,
            m.physical_size.1,
            m.scale
        );
    }

    if let Err(err) = platform::run_overlay(monitors) {
        eprintln!("jscdShot error: {err}");
        std::process::exit(1);
    }
}
