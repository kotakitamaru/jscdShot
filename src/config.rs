use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::annotations::{COLOR_PALETTE, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style};
use crate::app::keymap::{Action, Keymap, Shortcut};
use crate::color::{self, Rgba};

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub color: Rgba,
    pub palette: [Rgba; COLOR_PALETTE.len()],
    pub sketchy: bool,
    pub shadow: bool,
    pub filled: bool,
    pub stroke_width: f32,
    pub check_updates: bool,
    pub animations: bool,
    /// As entered. Empty for the default folder.
    pub save_folder: String,
    pub keymap: Keymap,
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
            animations: true,
            save_folder: String::new(),
            keymap: Keymap::default(),
        }
    }

    pub fn apply_to(&self, style: &mut Style) {
        style.color = self.color;
        style.sketchy = self.sketchy;
        style.shadow = self.shadow;
        style.filled = self.filled;
        style.stroke_width = self.stroke_width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH);
    }

    /// Values that are missing or make no sense keep their default.
    pub fn parse(content: &str) -> Result<Self, String> {
        let table: Table = content.parse().map_err(|e| format!("{e}"))?;
        let default = Self::default();
        let flag = |key: &str, default| table.get(key).and_then(Value::as_bool).unwrap_or(default);
        let stroke_width = table
            .get("stroke_width")
            .and_then(|v| v.as_float().or(v.as_integer().map(|v| v as f64)))
            .filter(|width| width.is_finite())
            .map_or(default.stroke_width, |width| width as f32);
        Ok(Self {
            color: table
                .get("color")
                .and_then(parse_color)
                .unwrap_or(default.color),
            palette: parse_palette(table.get("palette")),
            sketchy: flag("sketchy", default.sketchy),
            shadow: flag("shadow", default.shadow),
            filled: flag("filled", default.filled),
            stroke_width: stroke_width.clamp(MIN_STROKE_WIDTH, MAX_STROKE_WIDTH),
            check_updates: flag("check_updates", default.check_updates),
            animations: flag("animations", default.animations),
            save_folder: table
                .get("save_folder")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            keymap: parse_keymap(table.get("shortcuts")),
        })
    }

    pub fn to_toml(&self) -> String {
        let palette = self.palette.map(|color| color::format(color).into());
        let shortcuts: Table = self
            .keymap
            .changed()
            .map(|(action, shortcut)| (action.id(), shortcut.to_string().into()))
            .collect();
        let table = Table::from_iter([
            ("color".to_string(), color::format(self.color).into()),
            ("palette".to_string(), Value::Array(palette.to_vec())),
            ("sketchy".to_string(), self.sketchy.into()),
            ("shadow".to_string(), self.shadow.into()),
            ("filled".to_string(), self.filled.into()),
            ("stroke_width".to_string(), self.stroke_width.into()),
            ("check_updates".to_string(), self.check_updates.into()),
            ("animations".to_string(), self.animations.into()),
            ("save_folder".to_string(), self.save_folder.as_str().into()),
            ("shortcuts".to_string(), shortcuts.into()),
        ]);
        format!("# Updated automatically when changed in jscdShot.\n{table}")
    }

    pub fn load_from(path: &Path) -> Self {
        let Ok(content) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::parse(&content).unwrap_or_else(|err| {
            eprintln!("jscdShot: ignoring {}: {err}", path.display());
            Self::default()
        })
    }

    /// Keeps a backup of a file that could not be read, since it was probably edited by hand.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Failed to save config to {}: {e}", path.display());
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        if fs::read_to_string(path).is_ok_and(|content| Self::parse(&content).is_err()) {
            fs::rename(path, path.with_extension("toml.bak")).map_err(fail)?;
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

fn parse_color(value: &Value) -> Option<Rgba> {
    color::parse(value.as_str()?)
}

fn parse_palette(value: Option<&Value>) -> [Rgba; COLOR_PALETTE.len()] {
    let mut palette = COLOR_PALETTE;
    let entries = value.and_then(Value::as_array).into_iter().flatten();
    for (color, entry) in palette.iter_mut().zip(entries) {
        *color = parse_color(entry).unwrap_or(*color);
    }
    palette
}

fn parse_keymap(value: Option<&Value>) -> Keymap {
    let mut keymap = Keymap::default();
    for action in Action::ALL {
        let shortcut = value
            .and_then(|shortcuts| shortcuts.get(action.id())?.as_str())
            .and_then(Shortcut::parse);
        if let Some(shortcut) = shortcut {
            keymap.assign(action, shortcut);
        }
    }
    keymap
}
