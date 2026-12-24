pub mod alphabet;
mod finder;
pub mod layout;
pub mod pack;
mod recognizer;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::ScopedJoinHandle;

use image::RgbImage;
use image::imageops;
use rten::ThreadPool;

use crate::ocr::alphabet::Alphabet;
use crate::ocr::finder::Finder;
use crate::ocr::recognizer::{Recognizer, Word};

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

impl Area {
    fn bottom(&self) -> u32 {
        self.y + self.height
    }

    fn crop(&self, image: &RgbImage) -> RgbImage {
        imageops::crop_imm(image, self.x, self.y, self.width, self.height).to_image()
    }
}

impl Reader {
    /// `None` for packs that are not installed.
    pub fn load(
        finder: &Path,
        cyrillic: Option<&Path>,
        latin: Option<&Path>,
    ) -> Result<Self, String> {
        Ok(Self {
            finder: Finder::load(finder)?,
            cyrillic: cyrillic.map(Recognizer::load).transpose()?,
            latin: latin.map(Recognizer::load).transpose()?,
        })
    }

    pub fn read(&self, image: &RgbImage) -> Result<String, String> {
        let areas = self.finder.find(image)?;
        let Some(widest) = areas.iter().max_by_key(|area| area.width) else {
            return Ok(String::new());
        };
        let is_latin = match (&self.cyrillic, &self.latin) {
            (Some(_), Some(latin)) => latin
                .read(&widest.crop(image), &one_thread())?
                .is_complete(),
            (_, latin) => latin.is_some(),
        };

        let next = AtomicUsize::new(0);
        // Several lines at once are much faster than several threads for one line.
        let read_lines = || {
            let threads = one_thread();
            let next = || areas.get(next.fetch_add(1, Ordering::Relaxed));
            let read = |area: &Area| {
                let text = self.read_line(&area.crop(image), is_latin, &threads)?;
                Ok((*area, text))
            };
            std::iter::from_fn(next).map(read).collect::<Vec<_>>()
        };
        let workers = std::thread::available_parallelism().map_or(1, usize::from);
        let pieces: Result<Vec<(Area, String)>, String> = std::thread::scope(|scope| {
            let workers: Vec<_> = (0..workers).map(|_| scope.spawn(read_lines)).collect();
            let join = |worker: ScopedJoinHandle<_>| worker.join().expect("reading does not panic");
            workers.into_iter().flat_map(join).collect()
        });
        let pieces = pieces?.into_iter().filter(|(_, text)| !text.is_empty());
        Ok(layout::arrange(pieces.collect()))
    }

    fn read_line(
        &self,
        line: &RgbImage,
        is_latin: bool,
        threads: &Arc<ThreadPool>,
    ) -> Result<String, String> {
        let latin = |line: &RgbImage| self.latin.as_ref().map(|pack| pack.read(line, threads));
        if is_latin
            && let Some(read) = latin(line).transpose()?
            && (self.cyrillic.is_none() || read.is_complete())
        {
            return Ok(read.text());
        }
        let Some(cyrillic) = &self.cyrillic else {
            return Ok(String::new());
        };

        let words = cyrillic.read(line, threads)?.words;
        let alphabets = alphabet::of_words(&words);
        if !alphabets.contains(&Alphabet::Cyrillic)
            && let Some(read) = latin(line)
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

fn one_thread() -> Arc<ThreadPool> {
    Arc::new(ThreadPool::with_num_threads(1))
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

fn load_model(path: &Path) -> Result<rten::Model, String> {
    rten::Model::load_file(path).map_err(|e| format!("Failed to load {}: {e}", path.display()))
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
