use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::config::Config;
use crate::platform::{notify, own_path, spawn_helper};

pub const CHECK_UPDATE_FLAG: &str = "--check-update";
pub const INSTALL_UPDATE_FLAG: &str = "--install-update";

const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
const NOTIFY_TIMEOUT: Duration = Duration::from_secs(2);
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

/// Remembers the newest release found, when it was looked up, and the version the user skipped.
pub struct UpdateState {
    dir: PathBuf,
}

impl UpdateState {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn open_default() -> Option<Self> {
        dirs::state_dir().map(|dir| Self::new(dir.join("jscdShot")))
    }

    pub fn is_check_due(&self) -> bool {
        let checked_at = fs::metadata(self.latest_path()).and_then(|meta| meta.modified());
        !checked_at.is_ok_and(|at| at.elapsed().is_ok_and(|age| age < CHECK_INTERVAL))
    }

    pub fn record_check(&self, latest: Version) -> Result<(), String> {
        self.write(&self.latest_path(), latest)
    }

    pub fn skip(&self, version: Version) -> Result<(), String> {
        self.write(&self.skipped_path(), version)
    }

    /// The newest release found so far, unless it is already running or was skipped.
    pub fn available(&self) -> Option<Version> {
        let latest = read_version(&self.latest_path())?;
        let is_skipped = read_version(&self.skipped_path()) == Some(latest);
        (latest > Version::current() && !is_skipped).then_some(latest)
    }

    fn latest_path(&self) -> PathBuf {
        self.dir.join("latest-version")
    }

    fn skipped_path(&self) -> PathBuf {
        self.dir.join("skipped-update")
    }

    fn write(&self, path: &Path, version: Version) -> Result<(), String> {
        fs::create_dir_all(&self.dir)
            .and_then(|()| fs::write(path, version.to_string()))
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))
    }
}

fn read_version(path: &Path) -> Option<Version> {
    Version::parse(&fs::read_to_string(path).ok()?)
}

/// Runs in a separate process so that closing the app never waits for the network.
pub fn check_in_background() {
    if Config::load().check_updates
        && UpdateState::open_default().is_some_and(|state| state.is_check_due())
        && can_install()
    {
        spawn_helper([CHECK_UPDATE_FLAG]);
    }
}

pub fn check() -> Result<(), String> {
    let state = open_state()?;
    if !can_install() {
        return Err("This copy was not installed by install.sh".to_string());
    }
    state.record_check(latest_version()?)?;
    let Some(version) = state.available() else {
        return Ok(());
    };

    match notify::offer_update(&version.to_string())? {
        notify::UpdateAnswer::Install => install_and_notify(version),
        notify::UpdateAnswer::Skip => state.skip(version),
        notify::UpdateAnswer::Later => Ok(()),
    }
}

/// The newer version, even if it was skipped before.
pub fn check_now() -> Result<Option<Version>, String> {
    let latest = latest_version()?;
    open_state()?.record_check(latest)?;
    Ok((latest > Version::current()).then_some(latest))
}

pub fn known_update() -> Option<Version> {
    UpdateState::open_default()?.available()
}

pub fn skip(version: Version) -> Result<(), String> {
    open_state()?.skip(version)
}

pub fn can_install() -> bool {
    install_dir().is_some()
}

/// Installs in a separate process, which finishes even if the app is closed meanwhile.
pub fn install_in_background(version: Version) -> bool {
    spawn_helper([INSTALL_UPDATE_FLAG, &version.to_string()])
        .and_then(|mut helper| helper.wait().ok())
        .is_some_and(|status| status.success())
}

pub fn install_and_notify(version: Version) -> Result<(), String> {
    let dir = install_dir().ok_or("This copy was not installed by install.sh")?;
    let result = install(version, &dir);
    notify_result(version, result.clone());
    result
}

/// Without a notification service, asking for one can block for a minute.
fn notify_result(version: Version, result: Result<(), String>) {
    let (done, wait) = mpsc::channel();
    thread::spawn(move || {
        if let Err(err) = notify::show_update_result(&version.to_string(), &result) {
            eprintln!("jscdShot: {err}");
        }
        let _ = done.send(());
    });
    let _ = wait.recv_timeout(NOTIFY_TIMEOUT);
}

fn open_state() -> Result<UpdateState, String> {
    UpdateState::open_default().ok_or_else(|| "Failed to find the state directory".to_string())
}

/// Where `install.sh` put this binary, or `None` for development builds and distribution packages.
fn install_dir() -> Option<PathBuf> {
    let exe = own_path()?;
    let entry = dirs::data_dir()?.join("applications/jscdShot.desktop");
    let entry = fs::read_to_string(entry).ok()?;
    launches(&entry, exe).then(|| exe.parent().map(Path::to_path_buf))?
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
