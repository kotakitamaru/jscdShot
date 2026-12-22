use image::{Rgba, RgbaImage};
use tiny_skia::{Pixmap, Transform};

use crate::annotations::Annotation;
use crate::annotations::paint::{Paint, Shape, shapes_of};
use crate::annotations::shapes;
use crate::geometry::Rect;
use crate::render::raster::draw_shape;

const OPACITY: f32 = 0.6;
/// Blurred images need little detail. This keeps the preview fast while drawing.
const MAX_PIXELS: f32 = 100_000.0;
const MAX_BLUR: f32 = 1.0;

/// A soft shadow as a black image, shared by the preview and the export.
pub struct Shadow {
    /// Where the image goes, in global logical coordinates.
    pub area: Rect,
    /// Image pixels per logical pixel.
    pub scale: f32,
    pub image: RgbaImage,
}

impl Shadow {
    /// `None` if the shadow is off or outside `visible`.
    pub fn of(annotation: &Annotation, visible: Rect) -> Option<Self> {
        let style = annotation.style();
        if !style.shadow {
            return None;
        }
        let shapes = shapes_of(annotation);
        let softness = 1.5 + style.stroke_width * 0.2;
        let offset = 1.5 + style.stroke_width * 0.25;

        let bounds = bounds_of(&shapes)?;
        let scale = (MAX_PIXELS / (bounds.width * bounds.height).max(1.0))
            .sqrt()
            .min(MAX_BLUR / softness)
            .min(1.0);
        let blur = Blur::new(softness * scale);
        let margin = (blur.radius() + 2) as f32 / scale;

        let x = bounds.x + offset * 0.5 - margin;
        let y = bounds.y + offset - margin;
        let width = ((bounds.width + margin * 2.0) * scale).ceil() as u32;
        let height = ((bounds.height + margin * 2.0) * scale).ceil() as u32;

        let area = Rect::new(x, y, width as f32 / scale, height as f32 / scale);
        area.intersect(&visible)?;

        let mut pixmap = Pixmap::new(width, height)?;
        let transform =
            Transform::from_translate(offset * 0.5 - x, offset - y).post_scale(scale, scale);
        for shape in shapes {
            let color = [0, 0, 0, 0xFF];
            draw_shape(&mut pixmap, &Shape { color, ..shape }, transform);
        }

        let sharp: Vec<f32> = pixmap.pixels().iter().map(|p| p.alpha() as f32).collect();
        let columns = blur.rows_transposed(&sharp, width as usize);
        let soft = blur.rows_transposed(&columns, height as usize);
        let mut image = RgbaImage::new(width, height);
        for (pixel, alpha) in image.pixels_mut().zip(soft) {
            *pixel = Rgba([0, 0, 0, (alpha * OPACITY).round() as u8]);
        }

        Some(Self { area, scale, image })
    }
}

/// One half of a Gaussian curve, starting at its center.
struct Blur(Vec<f32>);

impl Blur {
    fn new(sigma: f32) -> Self {
        let radius = (sigma * 3.0).ceil() as i32;
        let weight = |distance: i32| (-0.5 * (distance as f32 / sigma).powi(2)).exp();
        let total: f32 = (-radius..=radius).map(weight).sum();
        Self((0..=radius).map(|d| weight(d) / total).collect())
    }

    fn radius(&self) -> usize {
        self.0.len() - 1
    }

    /// Blurs each row and turns it into a column, so calling this twice blurs both directions.
    fn rows_transposed(&self, pixels: &[f32], width: usize) -> Vec<f32> {
        let height = pixels.len() / width;
        let mut output = vec![0.0; pixels.len()];
        for (y, row) in pixels.chunks_exact(width).enumerate() {
            for (x, &pixel) in row.iter().enumerate() {
                // Most of the image is empty.
                if pixel == 0.0 {
                    continue;
                }
                // The margin around the shapes is wider than the blur, so this stays inside.
                output[x * height + y] += pixel * self.0[0];
                for (distance, weight) in self.0.iter().enumerate().skip(1) {
                    output[(x - distance) * height + y] += pixel * weight;
                    output[(x + distance) * height + y] += pixel * weight;
                }
            }
        }
        output
    }
}

fn bounds_of(shapes: &[Shape]) -> Option<Rect> {
    let bounds: Vec<Rect> = shapes
        .iter()
        .filter_map(|shape| {
            let reach = match shape.paint {
                Paint::Fill => 0.0,
                Paint::Stroke(width) => width * 0.5,
            };
            let path = shapes::bounds(&shape.path)?;
            Some(Rect::new(
                path.x - reach,
                path.y - reach,
                path.width + reach * 2.0,
                path.height + reach * 2.0,
            ))
        })
        .collect();
    Rect::union_all(&bounds)
}
