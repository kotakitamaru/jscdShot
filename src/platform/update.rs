use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::config::Config;
use crate::platform::{notify, spawn_helper};

pub const CHECK_UPDATE_FLAG: &str = "--check-update";

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

impl Version {
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("package version is major.minor.patch")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
        let mut next = || parts.next()?.parse().ok();
        let version = [next()?, next()?, next()?];
        parts.next().is_none().then_some(Self(version))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// Holds the version the user skipped. Its modification time is the time of the last check.
pub struct UpdateState {
    path: PathBuf,
}

impl UpdateState {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn open_default() -> Option<Self> {
        dirs::state_dir().map(|dir| Self::new(dir.join("jscdShot").join("skipped-update")))
    }

    pub fn is_check_due(&self) -> bool {
        let checked_at = fs::metadata(&self.path).and_then(|meta| meta.modified());
        !checked_at.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < CHECK_INTERVAL))
    }

    pub fn skipped(&self) -> Option<Version> {
        Version::parse(&fs::read_to_string(&self.path).ok()?)
    }

    pub fn record_check(&self, skipped: Option<Version>) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("Failed to write {}: {e}", self.path.display());
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(fail)?;
        }
        let content = skipped.map(|version| version.to_string());
        fs::write(&self.path, content.unwrap_or_default()).map_err(fail)
    }
}

/// Runs in a separate process so that closing the app never waits for the network.
pub fn check_in_background() {
    if Config::load().check_updates
        && UpdateState::open_default().is_some_and(|state| state.is_check_due())
        && install_dir().is_some()
    {
        spawn_helper([CHECK_UPDATE_FLAG]);
    }
}

pub fn check() -> Result<(), String> {
    let state = UpdateState::open_default().ok_or("Failed to find the state directory")?;
    let dir = install_dir().ok_or("This copy was not installed by install.sh")?;

    let latest = latest_version()?;
    let skipped = state.skipped();
    state.record_check(skipped)?;
    if latest <= Version::current() || skipped == Some(latest) {
        return Ok(());
    }

    match notify::offer_update(&latest.to_string())? {
        notify::UpdateAnswer::Install => {
            let result = install(latest, &dir);
            notify::show_update_result(&latest.to_string(), &result)?;
            result
        }
        notify::UpdateAnswer::Skip => state.record_check(Some(latest)),
        notify::UpdateAnswer::Later => Ok(()),
    }
}

/// Where `install.sh` put this binary, or `None` for development builds and distribution packages.
fn install_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let entry = dirs::data_dir()?.join("applications/jscdShot.desktop");
    let entry = fs::read_to_string(entry).ok()?;
    launches(&entry, &exe).then(|| exe.parent().map(Path::to_path_buf))?
}

pub fn launches(desktop_entry: &str, exe: &Path) -> bool {
    desktop_entry
        .lines()
        .any(|line| line.strip_prefix("Exec=").map(Path::new) == Some(exe))
}

fn latest_version() -> Result<Version, String> {
    let url = format!("{REPOSITORY}/releases/latest");
    // GitHub redirects to the page of the newest release, whose address ends with its tag.
    let page = curl(&["-I", "-o", "/dev/null", "-w", "%{url_effective}", &url])?;
    page.rsplit('/')
        .next()
        .and_then(Version::parse)
        .ok_or_else(|| format!("No release version in {page}"))
}

fn install(version: Version, dir: &Path) -> Result<(), String> {
    let script = curl(&[&format!("{REPOSITORY}/raw/v{version}/install.sh")])?;
    let fail = |e: std::io::Error| format!("Failed to run the installer: {e}");
    let mut installer = Command::new("sh")
        .arg("-s")
        .env("INSTALL_DIR", dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    if let Some(mut stdin) = installer.stdin.take() {
        stdin.write_all(script.as_bytes()).map_err(fail)?;
    }
    succeeded(installer.wait_with_output().map_err(fail)?).map(|_| ())
}

fn curl(args: &[&str]) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-fsSL", "--proto", "=https", "--max-time", "30"])
        .args(args)
        .output()
        .map_err(|e| format!("Failed to run curl: {e}"))?;
    succeeded(output)
}

fn succeeded(output: std::process::Output) -> Result<String, String> {
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
