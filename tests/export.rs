use image::{Rgba, RgbaImage};
use jscd_shot::annotations::{Annotation, Style};
use jscd_shot::export::{composite_selection, export_selection_png, rasterize_annotations};
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::platform::MonitorCapture;

fn solid_monitor(name: &str, logical: Rect, scale: f32, color: [u8; 4]) -> MonitorCapture {
    let pw = (logical.width * scale).round() as u32;
    let ph = (logical.height * scale).round() as u32;
    let rgba = RgbaImage::from_pixel(pw, ph, Rgba(color));
    MonitorCapture {
        name: name.to_string(),
        logical_rect: logical,
        physical_size: (pw, ph),
        scale,
        rgba,
    }
}

#[test]
fn stitches_two_monitors_with_different_sizes_and_scales() {
    let left = solid_monitor("DP-1", Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, [255, 0, 0, 255]);
    let right = solid_monitor("DP-2", Rect::new(100.0, 20.0, 100.0, 80.0), 2.0, [0, 0, 255, 255]);

    let sel = Rect::new(80.0, 0.0, 40.0, 60.0);
    let (stitched, scale) = composite_selection(&[left, right], sel).unwrap();
    assert_eq!(scale, 2.0);
    assert_eq!(stitched.dimensions(), (80, 120));
    assert_eq!(stitched.get_pixel(10, 10).0, [255, 0, 0, 255]);
    assert_eq!(stitched.get_pixel(60, 10).0, [0, 0, 0, 0]);
    assert_eq!(stitched.get_pixel(60, 80).0, [0, 0, 255, 255]);
}

#[test]
fn rasterizes_line_annotation_onto_exported_image() {
    let mon = solid_monitor("DP-1", Rect::new(0.0, 0.0, 100.0, 100.0), 1.0, [0, 0, 0, 255]);
    let sel = Rect::new(10.0, 10.0, 80.0, 80.0);
    let line = Annotation::Line {
        start: Point::new(20.0, 50.0),
        end: Point::new(80.0, 50.0),
        style: Style {
            color: [255, 0, 0, 255],
            stroke_width: 6.0,
            ..Style::default()
        },
    };

    let (mut img, scale) = composite_selection(&[mon.clone()], sel).unwrap();
    rasterize_annotations(&mut img, sel, scale, &[line.clone()]).unwrap();

    assert_eq!(img.get_pixel(40, 40).0, [255, 0, 0, 255]);
    assert_eq!(img.get_pixel(5, 5).0, [0, 0, 0, 255]);

    let png = export_selection_png(&[mon], sel, &[line]).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
}

#[test]
fn rasterizes_sketchy_rect_and_arrow_without_error() {
    let mon = solid_monitor("DP-1", Rect::new(0.0, 0.0, 200.0, 200.0), 1.0, [0, 0, 0, 255]);
    let sel = Rect::new(0.0, 0.0, 200.0, 200.0);
    let style = Style {
        color: [0, 255, 0, 255],
        stroke_width: 4.0,
        sketchy: true,
        seed: 42,
    };
    let annotations = vec![
        Annotation::Rect {
            rect: Rect::new(30.0, 30.0, 100.0, 80.0),
            style,
        },
        Annotation::Arrow {
            start: Point::new(20.0, 150.0),
            end: Point::new(160.0, 150.0),
            style: Style { seed: 43, ..style },
        },
        Annotation::Freehand {
            points: vec![
                Point::new(20.0, 170.0),
                Point::new(60.0, 172.0),
                Point::new(100.0, 168.0),
                Point::new(150.0, 175.0),
            ],
            times_ms: vec![0.0, 40.0, 80.0, 120.0],
            style: Style { seed: 44, ..style },
        },
    ];

    let (mut img, scale) = composite_selection(&[mon], sel).unwrap();
    rasterize_annotations(&mut img, sel, scale, &annotations).unwrap();

    let painted_green = img.pixels().any(|p| p.0[1] > 180 && p.0[0] < 50);
    assert!(painted_green);
}
