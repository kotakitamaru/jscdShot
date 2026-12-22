use std::fs;
use std::path::{Path, PathBuf};

use crate::annotations::{COLOR_PALETTE, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style};
use crate::color::{self, Rgba};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub color: Rgba,
    pub palette: [Rgba; COLOR_PALETTE.len()],
    pub sketchy: bool,
    pub shadow: bool,
    pub filled: bool,
    pub stroke_width: f32,
    pub check_updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self::from_style(&Style::default())
    }
}

impl Config {
    pub fn from_style(style: &Style) -> Self {
        Self {
            color: style.color,
            palette: COLOR_PALETTE,
            sketchy: style.sketchy,
            shadow: style.shadow,
            filled: style.filled,
            stroke_width: style.stroke_width,
            check_updates: true,
        }
    }

    pub fn apply_to(&self, style: &mut Style) {
        style.color = self.color;
        style.sketchy = self.sketchy;
        style.shadow = self.shadow;
        style.filled = self.filled;
        style.stroke_width = self.stroke_width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
    }

    pub fn parse(content: &str) -> Self {
        let mut config = Self::default();
        for line in content.lines() {
            let line = strip_comment(line).trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "color" => {
                    if let Some(v) = parse_color(value) {
                        config.color = v;
                    }
                }
                "palette" => config.palette = parse_palette(value),
                "sketchy" => {
                    if let Ok(v) = value.parse::<bool>() {
                        config.sketchy = v;
                    }
                }
                "shadow" => {
                    if let Ok(v) = value.parse::<bool>() {
                        config.shadow = v;
                    }
                }
                "filled" => {
                    if let Ok(v) = value.parse::<bool>() {
                        config.filled = v;
                    }
                }
                "check_updates" => {
                    if let Ok(v) = value.parse::<bool>() {
                        config.check_updates = v;
                    }
                }
                "stroke_width" => {
                    if let Ok(v) = value.parse::<f32>()
                        && v.is_finite()
                    {
                        config.stroke_width = v.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
                    }
                }
                _ => {}
            }
        }
        config
    }

    pub fn to_toml(&self) -> String {
        let palette = self
            .palette
            .map(|color| format!("\"{}\"", color::format(color)));
        format!(
            "# Updated automatically when changed in jscdShot.\n\
             color = \"{}\"\n\
             palette = [{}]\n\
             sketchy = {}\n\
             shadow = {}\n\
             filled = {}\n\
             stroke_width = {}\n\
             check_updates = {}\n",
            color::format(self.color),
            palette.join(", "),
            self.sketchy,
            self.shadow,
            self.filled,
            self.stroke_width,
            self.check_updates,
        )
    }

    pub fn load_from(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => Self::parse(&content),
            Err(_) => Self::default(),
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Failed to save config to {}: {e}", path.display());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        fs::write(path, self.to_toml()).map_err(fail)
    }

    pub fn load() -> Self {
        default_path()
            .map(|path| Self::load_from(&path))
            .unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = default_path().ok_or("Failed to find config directory")?;
        self.save_to(&path)
    }
}

pub fn default_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("jscdShot").join("config.toml"))
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, c) in line.char_indices() {
        match c {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn parse_color(value: &str) -> Option<Rgba> {
    color::parse(value.trim().trim_matches(['"', '\'']))
}

/// Entries that are missing or broken keep their original color.
fn parse_palette(value: &str) -> [Rgba; COLOR_PALETTE.len()] {
    let mut palette = COLOR_PALETTE;
    let entries = value.trim_matches(['[', ']']).split(',');
    for (color, entry) in palette.iter_mut().zip(entries) {
        *color = parse_color(entry).unwrap_or(*color);
    }
    palette
}
