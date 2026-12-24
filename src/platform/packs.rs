use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use image::{DynamicImage, RgbaImage};

use crate::app::PackStatus;
use crate::ocr::pack::Pack;
use crate::ocr::reveal::line_by_line;
use crate::ocr::{Progress, Reader};
use crate::platform::{spawn_helper, succeeded};

pub const INSTALL_PACK_FLAG: &str = "--install-language";

const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// An unfinished file that has not grown for this long was left by a crash.
const ABANDONED_AFTER: Duration = Duration::from_secs(30);

/// Where language packs are kept. A file that is still downloading has a different name.
pub struct PackStore {
    dir: PathBuf,
}

impl PackStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn open_default() -> Result<Self, String> {
        let dir = dirs::data_dir().ok_or("Failed to find the data directory")?;
        Ok(Self::new(dir.join("jscdShot/languages")))
    }

    pub fn path(&self, pack: Pack) -> PathBuf {
        self.dir.join(format!("{}.onnx", pack.name()))
    }

    pub fn unfinished_path(&self, pack: Pack) -> PathBuf {
        self.path(pack).with_extension("part")
    }

    /// Also notices a download that was started before the app was reopened.
    pub fn status(&self, pack: Pack) -> PackStatus {
        if self.path(pack).exists() {
            return PackStatus::Installed;
        }
        let Ok(unfinished) = fs::metadata(self.unfinished_path(pack)) else {
            return PackStatus::Missing;
        };
        let changed = unfinished.modified().ok().and_then(|at| at.elapsed().ok());
        if changed.is_some_and(|age| age > ABANDONED_AFTER) {
            PackStatus::Missing
        } else {
            PackStatus::Downloading(unfinished.len() as f32 / pack.size() as f32)
        }
    }

    pub fn remove(&self, pack: Pack) -> Result<(), String> {
        let path = self.path(pack);
        fs::remove_file(&path).map_err(|e| format!("Failed to remove {}: {e}", path.display()))
    }

    /// The download stops when it notices that its file is gone.
    pub fn cancel(&self, pack: Pack) {
        let _ = fs::remove_file(self.unfinished_path(pack));
    }

    fn install(&self, pack: Pack) -> Result<(), String> {
        let unfinished = self.unfinished_path(pack);
        let fail = |e: std::io::Error| format!("Failed to save {}: {e}", unfinished.display());
        fs::create_dir_all(&self.dir).map_err(fail)?;
        File::create(&unfinished).map_err(fail)?;
        let result = self.download(pack).and_then(|()| {
            self.verify(pack)?;
            fs::rename(&unfinished, self.path(pack)).map_err(fail)
        });
        if result.is_err() {
            self.cancel(pack);
        }
        result
    }

    fn download(&self, pack: Pack) -> Result<(), String> {
        let unfinished = self.unfinished_path(pack);
        let mut curl = Command::new("curl")
            .args(["-fsSL", "--proto", "=https", "--connect-timeout", "15"])
            .args(["--speed-limit", "1", "--speed-time", "20", "-o"])
            .arg(&unfinished)
            .arg(pack.url())
            .stdin(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to run curl: {e}"))?;
        while let Ok(None) = curl.try_wait() {
            if !unfinished.exists() {
                let _ = curl.kill();
                let _ = curl.wait();
                return Err("The download was canceled".to_string());
            }
            thread::sleep(POLL_INTERVAL);
        }
        let output = curl.wait_with_output();
        succeeded(output.map_err(|e| format!("Failed to run curl: {e}"))?).map(|_| ())
    }

    fn verify(&self, pack: Pack) -> Result<(), String> {
        let output = Command::new("sha256sum")
            .arg(self.unfinished_path(pack))
            .output()
            .map_err(|e| format!("Failed to run sha256sum: {e}"))?;
        // An unusual file name would put a backslash before the checksum.
        let sum = succeeded(output)?;
        if sum.trim_start_matches('\\').starts_with(pack.sha256()) {
            Ok(())
        } else {
            Err("The download is damaged".to_string())
        }
    }
}

/// Reads the text in a screenshot with every installed language.
pub fn read_text(
    image: RgbaImage,
    is_animated: bool,
    on_progress: impl Fn(Progress) -> bool + Sync,
) -> Result<String, String> {
    let store = PackStore::open_default()?;
    let path = |pack| Some(store.path(pack)).filter(|path| path.exists());
    let reader = Reader::load(path)?;
    let image = DynamicImage::from(image).to_rgb8();
    if !is_animated {
        return reader.read(&image, on_progress);
    }
    std::thread::scope(|scope| {
        let (sender, updates) = channel();
        let reading =
            scope.spawn(move || reader.read(&image, |progress| sender.send(progress).is_ok()));
        line_by_line(&updates, on_progress);
        // Stops the reading if the panel was closed.
        drop(updates);
        reading.join().expect("reading does not panic")
    })
}

pub fn install(pack: Pack) -> Result<(), String> {
    PackStore::open_default()?.install(pack)
}

/// Downloads in a separate process, which finishes even if the app is closed meanwhile.
pub fn install_in_background(pack: Pack) -> PackStatus {
    let is_installed = spawn_helper([INSTALL_PACK_FLAG, pack.name()])
        .and_then(|mut helper| helper.wait().ok())
        .is_some_and(|status| status.success());
    if is_installed {
        PackStatus::Installed
    } else {
        PackStatus::Failed
    }
}

/// Waits for a download that another copy of the app started.
pub fn wait(pack: Pack) -> PackStatus {
    loop {
        match status(pack) {
            PackStatus::Downloading(_) => thread::sleep(POLL_INTERVAL),
            status => return status,
        }
    }
}

pub fn status(pack: Pack) -> PackStatus {
    PackStore::open_default().map_or(PackStatus::Missing, |store| store.status(pack))
}

pub fn cancel(pack: Pack) {
    if let Ok(store) = PackStore::open_default() {
        store.cancel(pack);
    }
}

pub fn remove(pack: Pack) -> PackStatus {
    if let Err(err) = PackStore::open_default().and_then(|store| store.remove(pack)) {
        eprintln!("jscdShot: {err}");
    }
    status(pack)
}
