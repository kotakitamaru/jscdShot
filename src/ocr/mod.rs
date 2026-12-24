pub mod alphabet;
mod finder;
pub mod layout;
pub mod pack;
mod recognizer;
pub mod reveal;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::ScopedJoinHandle;

use image::RgbImage;
use image::imageops;
use rten::ThreadPool;

use crate::ocr::alphabet::Alphabet;
use crate::ocr::finder::Finder;
use crate::ocr::layout::Layout;
use crate::ocr::pack::Pack;
use crate::ocr::recognizer::{Recognizer, Word};

/// Width of the part that tells the alphabet of a line, in line heights.
const ALPHABET_SAMPLE: u32 = 8;

/// Reads text with the installed language packs.
pub struct Reader {
    finder: Finder,
    cyrillic: Option<Recognizer>,
    latin: Option<Recognizer>,
}

/// Pixels in the image: left, top, width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// How much of a text is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    /// Only up to the first line that is not read yet.
    pub text: String,
    /// Also the ones after that line.
    pub lines_read: usize,
    pub lines: usize,
    /// All lines, with the empty ones between paragraphs.
    pub height: usize,
}

impl Area {
    fn bottom(&self) -> u32 {
        self.y + self.height
    }

    /// Enough of a line to tell its alphabet.
    fn middle(&self) -> Self {
        let width = self.width.min(self.height * ALPHABET_SAMPLE);
        Self {
            x: self.x + (self.width - width) / 2,
            width,
            ..*self
        }
    }

    fn crop(&self, image: &RgbImage) -> RgbImage {
        imageops::crop_imm(image, self.x, self.y, self.width, self.height).to_image()
    }
}

impl Reader {
    /// `path` tells where a pack is, if it is installed.
    pub fn load(path: impl Fn(Pack) -> Option<PathBuf>) -> Result<Self, String> {
        let load = |pack| path(pack).map(|path| Recognizer::load(&path, pack.alphabet()));
        Ok(Self {
            finder: Finder::load()?,
            cyrillic: load(Pack::Cyrillic).transpose()?,
            latin: load(Pack::Latin).transpose()?,
        })
    }

    /// Calls `on_progress` after every line, and stops early if it returns `false`.
    pub fn read(
        &self,
        image: &RgbImage,
        on_progress: impl Fn(Progress) -> bool + Sync,
    ) -> Result<String, String> {
        let areas = self.finder.find(image)?;
        let widest = (0..areas.len()).max_by_key(|&idx| areas[idx].width);
        let Some(widest) = widest else {
            return Ok(String::new());
        };
        let layout = Layout::new(&areas);
        let texts = Mutex::new(vec![None; areas.len()]);
        on_progress(layout.progress(&lock(&texts)));

        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let is_latin = match (&self.cyrillic, &self.latin) {
            (Some(_), Some(latin)) => {
                let part = areas[widest].middle().crop(image);
                latin.read(&part, &threads(workers))?.is_likely()
            }
            (_, latin) => latin.is_some(),
        };

        let order = layout.order();
        let next = AtomicUsize::new(0);
        // Several lines at once are much faster than several threads for one line.
        let read_lines = || {
            let threads = threads(1);
            while let Some(&idx) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
                let text = self.read_line(&areas[idx].crop(image), is_latin, &threads)?;
                let mut texts = lock(&texts);
                texts[idx] = Some(text);
                if !on_progress(layout.progress(&texts)) {
                    break;
                }
            }
            Ok(())
        };
        let result: Result<(), String> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..workers).map(|_| scope.spawn(read_lines)).collect();
            let join = |worker: ScopedJoinHandle<_>| worker.join().expect("reading does not panic");
            workers.into_iter().try_for_each(join)
        });
        result.map(|()| layout.progress(&lock(&texts)).text)
    }

    fn read_line(
        &self,
        line: &RgbImage,
        is_latin: bool,
        threads: &Arc<ThreadPool>,
    ) -> Result<String, String> {
        let latin = |line: &RgbImage| self.latin.as_ref().map(|pack| pack.read(line, threads));
        let first = is_latin.then(|| latin(line)).flatten().transpose()?;
        let Some(cyrillic) = &self.cyrillic else {
            return Ok(first.map_or_else(String::new, |read| read.text()));
        };
        if let Some(read) = &first
            && read.is_complete()
        {
            return Ok(read.text());
        }

        let words = cyrillic.read(line, threads)?.words;
        let alphabets = alphabet::of_words(&words);
        if !alphabets.contains(&Alphabet::Cyrillic)
            && let Some(read) = first.map(Ok).or_else(|| latin(line))
        {
            return Ok(read?.text());
        }
        let mut texts = Vec::new();
        let mut start = 0;
        for run in alphabets.chunk_by(|a, b| a == b) {
            let words = &words[start..start + run.len()];
            start += run.len();
            // The Cyrillic pack skips and mixes up Latin letters.
            let read = match run[0] {
                Alphabet::Latin => latin(&cut(line, words)).transpose()?,
                Alphabet::Cyrillic => None,
            };
            let read = read.map(|read| read.text()).filter(|text| !text.is_empty());
            texts.push(read.unwrap_or_else(|| {
                let words: Vec<_> = words.iter().map(|word| run[0].unify(&word.text)).collect();
                words.join(" ")
            }));
        }
        Ok(texts.join(" "))
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn threads(count: usize) -> Arc<ThreadPool> {
    Arc::new(ThreadPool::with_num_threads(count))
}

fn cut(line: &RgbImage, words: &[Word]) -> RgbImage {
    let width = line.width() as f32;
    let left = words.first().map_or(0.0, |word| word.left) * width;
    let right = words.last().map_or(1.0, |word| word.right) * width;
    let left = (left as u32).min(line.width() - 1);
    let right = (right.ceil() as u32).clamp(left + 1, line.width());
    let area = Area {
        x: left,
        y: 0,
        width: right - left,
        height: line.height(),
    };
    area.crop(line)
}

/// Blue, green and red planes, which is what the models expect.
fn to_tensor(
    image: &RgbImage,
    mean: [f32; 3],
    deviation: [f32; 3],
) -> rten_tensor::NdTensor<f32, 4> {
    let (width, height) = (image.width() as usize, image.height() as usize);
    let planes = (0..3).flat_map(|plane| {
        image
            .pixels()
            .map(move |pixel| (pixel[2 - plane] as f32 / 255.0 - mean[plane]) / deviation[plane])
    });
    rten_tensor::NdTensor::from_data([1, 3, height, width], planes.collect::<Vec<_>>())
}
