use image::RgbImage;
use image::imageops::{self, FilterType};
use rten::Model;
use rten_tensor::NdTensor;
use rten_tensor::prelude::*;

use crate::ocr::{Area, to_tensor};

const MEAN: [f32; 3] = [0.485, 0.456, 0.406];
const DEVIATION: [f32; 3] = [0.229, 0.224, 0.225];
const MAX_SIDE: f32 = 960.0;
/// The model needs sides that are multiples of this.
const STEP: f32 = 32.0;

const IS_TEXT: f32 = 0.3;
const MIN_SCORE: f32 = 0.6;
const MIN_PIXELS: usize = 10;
/// The model marks only the middle of a line.
const GROWTH: f32 = 1.5;

/// Finds the lines of text in an image.
pub struct Finder(Model);

impl Finder {
    pub fn load() -> Result<Self, String> {
        Model::load_static_slice(include_bytes!("../../assets/ocr/finder.onnx"))
            .map(Self)
            .map_err(|e| format!("Failed to load the text finder: {e}"))
    }

    pub fn find(&self, image: &RgbImage) -> Result<Vec<Area>, String> {
        let (width, height) = (image.width() as f32, image.height() as f32);
        let scale = (MAX_SIDE / width.max(height)).min(1.0);
        let resized = |side: f32| ((side * scale / STEP).ceil().max(1.0) * STEP) as u32;
        let (map_width, map_height) = (resized(width), resized(height));
        let small = imageops::resize(image, map_width, map_height, FilterType::Triangle);

        let input = to_tensor(&small, MEAN, DEVIATION);
        let output = self.0.run_one(input.into(), None);
        let map: NdTensor<f32, 4> = output
            .map_err(|e| format!("Failed to find text: {e}"))?
            .try_into()
            .map_err(|e| format!("Unexpected text map: {e}"))?;

        let (scale_x, scale_y) = (width / map_width as f32, height / map_height as f32);
        let to_area = |spot: Spot| {
            let (w, h) = (spot.width(), spot.height());
            let growth = w * h * GROWTH / (2.0 * (w + h));
            let x = ((spot.left as f32 - growth) * scale_x).max(0.0);
            let y = ((spot.top as f32 - growth) * scale_y).max(0.0);
            let right = ((spot.right as f32 + growth) * scale_x).min(width);
            let bottom = ((spot.bottom as f32 + growth) * scale_y).min(height);
            Area {
                x: x as u32,
                y: y as u32,
                width: ((right - x) as u32).max(1),
                height: ((bottom - y) as u32).max(1),
            }
        };
        let spots = spots(&map.to_vec(), map_width as usize);
        Ok(spots.into_iter().map(to_area).collect())
    }
}

/// Connected pixels that are likely text. `right` and `bottom` are exclusive.
struct Spot {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

impl Spot {
    fn width(&self) -> f32 {
        (self.right - self.left) as f32
    }

    fn height(&self) -> f32 {
        (self.bottom - self.top) as f32
    }
}

fn spots(map: &[f32], width: usize) -> Vec<Spot> {
    let mut is_open: Vec<bool> = map.iter().map(|&score| score > IS_TEXT).collect();
    let mut spots = Vec::new();
    for start in 0..map.len() {
        if !is_open[start] {
            continue;
        }
        is_open[start] = false;
        let mut pixels = vec![start];
        let mut next = 0;
        while let Some(&pixel) = pixels.get(next) {
            next += 1;
            let x = pixel % width;
            let neighbors = [
                (x > 0).then(|| pixel - 1),
                (x + 1 < width).then(|| pixel + 1),
                pixel.checked_sub(width),
                Some(pixel + width).filter(|below| *below < map.len()),
            ];
            for neighbor in neighbors.into_iter().flatten() {
                if std::mem::take(&mut is_open[neighbor]) {
                    pixels.push(neighbor);
                }
            }
        }

        let score = pixels.iter().map(|&pixel| map[pixel]).sum::<f32>() / pixels.len() as f32;
        if pixels.len() < MIN_PIXELS || score < MIN_SCORE {
            continue;
        }
        let columns = || pixels.iter().map(|pixel| pixel % width);
        let rows = || pixels.iter().map(|pixel| pixel / width);
        spots.push(Spot {
            left: columns().min().unwrap_or_default(),
            top: rows().min().unwrap_or_default(),
            right: columns().max().unwrap_or_default() + 1,
            bottom: rows().max().unwrap_or_default() + 1,
        });
    }
    spots
}
