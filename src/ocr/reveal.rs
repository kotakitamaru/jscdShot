use std::sync::mpsc::Receiver;
use std::thread::sleep;
use std::time::Duration;

use crate::ocr::Progress;

const PAUSE: Duration = Duration::from_millis(45);
const LONGEST: Duration = Duration::from_millis(450);

/// Shows lines that were read at the same time one after another, until `show` returns `false`.
pub fn line_by_line(updates: &Receiver<Progress>, show: impl Fn(Progress) -> bool) {
    let mut shown = 0;
    while let Ok(mut latest) = updates.recv() {
        loop {
            latest = updates.try_iter().last().unwrap_or(latest);
            let ready = latest.text.lines().count();
            let is_new = shown < ready;
            shown = ready.min(shown + 1);
            let lines: Vec<&str> = latest.text.lines().take(shown).collect();
            let text = lines.join("\n");
            if !show(Progress {
                text,
                ..latest.clone()
            }) {
                return;
            }
            if !is_new {
                break;
            }
            let waiting = (ready - shown).max(1);
            sleep(PAUSE.min(LONGEST / waiting as u32));
        }
    }
}
