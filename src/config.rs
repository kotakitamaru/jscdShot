use std::fs;
use std::path::{Path, PathBuf};

use crate::annotations::{MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub color: [u8; 4],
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
        format!(
            "# Updated automatically when changed in jscdShot.\n\
             color = \"{}\"\n\
             sketchy = {}\n\
             shadow = {}\n\
             filled = {}\n\
             stroke_width = {}\n\
             check_updates = {}\n",
            format_color(self.color),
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

fn format_color([r, g, b, a]: [u8; 4]) -> String {
    if a == 0xFF {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

fn parse_color(value: &str) -> Option<[u8; 4]> {
    let hex = value
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .strip_prefix('#')?;
    let byte = |i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    match hex.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 0xFF]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}
