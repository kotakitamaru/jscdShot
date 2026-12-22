use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The folder the user entered, or the default one if they entered nothing.
pub fn folder(entered: &str) -> Result<PathBuf, String> {
    let entered = entered.trim();
    if entered.is_empty() {
        return default_folder();
    }
    let relative = entered.strip_prefix('~').unwrap_or(entered);
    let home = dirs::home_dir().ok_or("Failed to find the home directory")?;
    if relative.len() == entered.len() && entered.starts_with('/') {
        return Ok(PathBuf::from(entered));
    }
    Ok(home.join(relative.trim_start_matches('/')))
}

/// Shortens the home directory to `~`.
pub fn display_folder(path: &Path) -> String {
    let in_home = dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(PathBuf::from));
    match in_home {
        Some(rest) => Path::new("~").join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

pub fn default_folder() -> Result<PathBuf, String> {
    dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Pictures")))
        .map(|pictures| pictures.join("Screenshots"))
        .ok_or_else(|| "Failed to find the home directory".to_string())
}

pub fn save_png(dir: &Path, png_bytes: &[u8]) -> Result<PathBuf, String> {
    let fail = |e: std::io::Error| format!("Failed to save screenshot to {}: {e}", dir.display());
    fs::create_dir_all(dir).map_err(fail)?;

    let name = chrono::Local::now().format("jscdShot_%Y-%m-%d_%H-%M-%S");
    let mut path = dir.join(format!("{name}.png"));
    let mut attempt = 1;
    let mut file = loop {
        match File::create_new(&path) {
            Ok(file) => break file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                path = dir.join(format!("{name}_{attempt}.png"));
                attempt += 1;
            }
            Err(e) => return Err(fail(e)),
        }
    };

    file.write_all(png_bytes).map_err(fail)?;
    Ok(path)
}
