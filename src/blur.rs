use iced::widget::image::Handle;
use image::RgbaImage;
use image::imageops::{self, FilterType};

use crate::annotations::{MAX_STROKE_WIDTH, MIN_STROKE_WIDTH};
use crate::export::composite_selection;
use crate::geometry::Rect;
use crate::platform::MonitorCapture;

const MIN_CELL_SIZE: f32 = 12.0;
const MAX_CELL_SIZE: f32 = 24.0;

/// The covered area averaged into coarse cells. The output is built only from these cells, at any
/// strength, so fine detail such as normal-sized text is lost.
pub struct Mosaic {
    blocks: RgbaImage,
    smooth: RgbaImage,
    smoothness: f32,
}

impl Mosaic {
    /// `strength` is a stroke width: the thinnest gives hard pixels, the thickest a smooth blur.
    pub fn new(monitors: &[MonitorCapture], rect: Rect, strength: f32) -> Option<Self> {
        let (pixels, _) = composite_selection(monitors, rect).ok()?;
        let smoothness = ((strength - MIN_STROKE_WIDTH) / (MAX_STROKE_WIDTH - MIN_STROKE_WIDTH))
            .clamp(0.0, 1.0);
        let cell = MIN_CELL_SIZE + (MAX_CELL_SIZE - MIN_CELL_SIZE) * smoothness;
        let cols = (rect.width / cell).round().max(1.0) as u32;
        let rows = (rect.height / cell).round().max(1.0) as u32;

        let blocks = imageops::thumbnail(&pixels, cols, rows);
        let smooth = imageops::resize(&blocks, cols * 2, rows * 2, FilterType::Gaussian);
        Some(Self {
            blocks,
            smooth,
            smoothness,
        })
    }

    /// Paints the mosaic over `target`, given in pixels of `image`.
    pub fn paint(&self, image: &mut RgbaImage, target: Rect) {
        let (cols, rows) = self.blocks.dimensions();
        let x_range = pixel_range(target.x, target.right(), image.width());
        let y_range = pixel_range(target.y, target.bottom(), image.height());

        for y in y_range {
            let v = ((y as f32 + 0.5 - target.y) / target.height).clamp(0.0, 1.0);
            let row = ((v * rows as f32) as u32).min(rows - 1);
            for x in x_range.clone() {
                let u = ((x as f32 + 0.5 - target.x) / target.width).clamp(0.0, 1.0);
                let col = ((u * cols as f32) as u32).min(cols - 1);

                let block = self.blocks.get_pixel(col, row);
                let smooth = imageops::sample_bilinear(&self.smooth, u, v).unwrap_or(*block);
                let pixel = image.get_pixel_mut(x, y);
                for channel in 0..3 {
                    let from = block[channel] as f32;
                    let to = smooth[channel] as f32;
                    pixel[channel] = (from + (to - from) * self.smoothness).round() as u8;
                }
            }
        }
    }
}

fn pixel_range(start: f32, end: f32, limit: u32) -> std::ops::Range<u32> {
    let start = start.round().clamp(0.0, limit as f32) as u32;
    let end = end.round().clamp(0.0, limit as f32) as u32;
    start..end
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlurPreview {
    pub blocks: Handle,
    pub smooth: Handle,
    pub smoothness: f32,
}

impl From<Mosaic> for BlurPreview {
    fn from(mosaic: Mosaic) -> Self {
        Self {
            blocks: to_handle(mosaic.blocks),
            smooth: to_handle(mosaic.smooth),
            smoothness: mosaic.smoothness,
        }
    }
}

fn to_handle(image: RgbaImage) -> Handle {
    let (width, height) = image.dimensions();
    Handle::from_rgba(width, height, image.into_raw())
}
