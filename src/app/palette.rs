use crate::annotations::COLOR_PALETTE;
use crate::color::{self, Hsv, Rgba};

const CODE_DIGITS: usize = 6;

/// The colors to choose from, and the editor of the chosen one.
pub struct Palette {
    colors: [Rgba; COLOR_PALETTE.len()],
    /// `None` if the current color is only in the config file.
    selected: Option<usize>,
    /// Kept apart from the color, because shades of gray have no hue to go back to.
    hsv: Hsv,
    /// The color code as typed, which can be incomplete.
    code: String,
}

impl Palette {
    pub fn new(colors: [Rgba; COLOR_PALETTE.len()], current: Rgba) -> Self {
        Self {
            colors,
            selected: colors.iter().position(|&color| color == current),
            hsv: Hsv::from_rgba(current),
            code: color::format(current),
        }
    }

    pub fn colors(&self) -> [Rgba; COLOR_PALETTE.len()] {
        self.colors
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    pub fn hsv(&self) -> Hsv {
        self.hsv
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// The original of the selected color, if it was changed.
    pub fn original(&self) -> Option<Rgba> {
        let idx = self.selected?;
        (self.colors[idx] != COLOR_PALETTE[idx]).then_some(COLOR_PALETTE[idx])
    }

    pub fn select(&mut self, idx: usize) -> Rgba {
        let color = self.colors[idx];
        self.selected = Some(idx);
        self.hsv = Hsv::from_rgba(color);
        self.code = color::format(color);
        color
    }

    pub fn pick(&mut self, hsv: Hsv) -> Rgba {
        let color = hsv.to_rgba();
        self.hsv = hsv;
        self.code = color::format(color);
        self.change_selected(color);
        color
    }

    /// Returns the color once the code is complete. Never adds a missing `#`, which would move the
    /// text cursor to the wrong place.
    pub fn edit_code(&mut self, typed: &str) -> Option<Rgba> {
        let digits = typed.chars().filter(char::is_ascii_hexdigit);
        let digits: String = digits.take(CODE_DIGITS).collect();
        let digits = digits.to_ascii_uppercase();
        let prefix = if typed.trim_start().starts_with('#') {
            "#"
        } else {
            ""
        };
        self.code = format!("{prefix}{digits}");

        let color = color::parse(&format!("#{digits}"))?;
        self.hsv = Hsv::from_rgba(color);
        self.change_selected(color);
        Some(color)
    }

    pub fn reset(&mut self) -> Option<Rgba> {
        let original = self.original()?;
        self.change_selected(original);
        self.hsv = Hsv::from_rgba(original);
        self.code = color::format(original);
        Some(original)
    }

    fn change_selected(&mut self, color: Rgba) {
        if let Some(idx) = self.selected {
            self.colors[idx] = color;
        }
    }
}
