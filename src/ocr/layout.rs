use crate::ocr::Area;

/// Compared to the usual distance between lines.
const PARAGRAPH_STEP: f32 = 1.4;

/// Puts pieces of text that are on one line next to each other, from top to bottom.
pub fn arrange(mut pieces: Vec<(Area, String)>) -> String {
    pieces.sort_by_key(|(area, _)| area.y + area.height / 2);
    let mut lines: Vec<Vec<(Area, String)>> = Vec::new();
    for piece in pieces {
        match lines.last_mut() {
            Some(line) if is_same_line(&line[0].0, &piece.0) => line.push(piece),
            _ => lines.push(vec![piece]),
        }
    }

    let middle = |line: &[(Area, String)]| line[0].0.y + line[0].0.height / 2;
    let steps: Vec<u32> = lines
        .windows(2)
        .map(|pair| middle(&pair[1]) - middle(&pair[0]))
        .collect();
    let mut sorted = steps.clone();
    sorted.sort_unstable();
    let usual_step = sorted.get(sorted.len() / 2).copied().unwrap_or_default();

    let mut text = String::new();
    for (idx, line) in lines.iter_mut().enumerate() {
        if idx > 0 {
            let is_paragraph = steps[idx - 1] as f32 > usual_step as f32 * PARAGRAPH_STEP;
            text.push_str(if is_paragraph { "\n\n" } else { "\n" });
        }
        line.sort_by_key(|(area, _)| area.x);
        let pieces: Vec<&str> = line.iter().map(|(_, piece)| piece.as_str()).collect();
        text.push_str(&pieces.join(" "));
    }
    text
}

fn is_same_line(a: &Area, b: &Area) -> bool {
    let shared = a.bottom().min(b.bottom()).saturating_sub(a.y.max(b.y));
    shared * 2 > a.height.min(b.height)
}
