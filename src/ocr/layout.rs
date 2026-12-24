use crate::ocr::{Area, Progress};

/// Compared to the usual distance between lines.
const PARAGRAPH_STEP: f32 = 1.4;

/// The lines of a text, from top to bottom.
pub struct Layout(Vec<Line>);

struct Line {
    /// Indices of the areas in this line, from left to right.
    pieces: Vec<usize>,
    middle: u32,
    starts_paragraph: bool,
}

impl Layout {
    pub fn new(areas: &[Area]) -> Self {
        let middle = |idx: usize| areas[idx].y + areas[idx].height / 2;
        let mut order: Vec<usize> = (0..areas.len()).collect();
        order.sort_by_key(|&idx| middle(idx));

        let mut lines: Vec<Line> = Vec::new();
        for idx in order {
            match lines.last_mut() {
                Some(line) if is_same_line(&areas[line.pieces[0]], &areas[idx]) => {
                    line.pieces.push(idx);
                }
                _ => lines.push(Line {
                    pieces: vec![idx],
                    middle: middle(idx),
                    starts_paragraph: false,
                }),
            }
        }

        let steps = lines.windows(2).map(|pair| pair[1].middle - pair[0].middle);
        let steps: Vec<u32> = steps.collect();
        let mut sorted = steps.clone();
        sorted.sort_unstable();
        let usual_step = sorted.get(sorted.len() / 2).copied().unwrap_or_default();
        for (line, step) in lines.iter_mut().skip(1).zip(steps) {
            line.starts_paragraph = step as f32 > usual_step as f32 * PARAGRAPH_STEP;
        }
        for line in &mut lines {
            line.pieces.sort_by_key(|&idx| areas[idx].x);
        }
        Self(lines)
    }

    /// Indices of the areas in the order of the text.
    pub fn order(&self) -> Vec<usize> {
        self.0.iter().flat_map(|line| line.pieces.clone()).collect()
    }

    /// The text up to the first line that is not read yet. `texts` are in the order of the areas.
    pub fn progress(&self, texts: &[Option<String>]) -> Progress {
        let is_read = |line: &&Line| line.pieces.iter().all(|&idx| texts[idx].is_some());
        let mut text = String::new();
        let mut starts_paragraph = false;
        for line in self.0.iter().take_while(is_read) {
            starts_paragraph |= line.starts_paragraph;
            let pieces = line.pieces.iter().filter_map(|&idx| texts[idx].as_deref());
            let pieces: Vec<&str> = pieces.filter(|piece| !piece.is_empty()).collect();
            if pieces.is_empty() {
                continue;
            }
            if !text.is_empty() {
                text.push_str(if starts_paragraph { "\n\n" } else { "\n" });
            }
            starts_paragraph = false;
            text.push_str(&pieces.join(" "));
        }
        let paragraphs = self.0.iter().filter(|line| line.starts_paragraph).count();
        Progress {
            text,
            lines_read: self.0.iter().filter(is_read).count(),
            lines: self.0.len(),
            height: self.0.len() + paragraphs,
        }
    }
}

fn is_same_line(a: &Area, b: &Area) -> bool {
    let shared = a.bottom().min(b.bottom()).saturating_sub(a.y.max(b.y));
    shared * 2 > a.height.min(b.height)
}
