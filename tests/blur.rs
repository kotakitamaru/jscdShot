use iced::mouse::Button;
use image::{Rgba, RgbaImage};
use jscd_shot::annotations::{Annotation, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style, ToolKind};
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::capture::MonitorCapture;
use jscd_shot::geometry::{Point, Rect};
use jscd_shot::render::export::export_selection_png;

const SCREEN: Rect = Rect::new(0.0, 0.0, 200.0, 200.0);
const BLURRED: Rect = Rect::new(50.0, 50.0, 100.0, 100.0);

fn striped_monitor(stripe: u32) -> MonitorCapture {
    let rgba = RgbaImage::from_fn(200, 200, |x, _| {
        let v = if (x / stripe).is_multiple_of(2) {
            0
        } else {
            255
        };
        Rgba([v, v, v, 255])
    });
    MonitorCapture::new("DP-1".to_string(), SCREEN, rgba)
}

fn blur(stroke_width: f32) -> Annotation {
    Annotation::Blur {
        rect: BLURRED,
        style: Style {
            stroke_width,
            ..Style::default()
        },
        preview: None,
    }
}

fn export(stripe: u32, annotations: &[Annotation]) -> RgbaImage {
    let png = export_selection_png(&[striped_monitor(stripe)], SCREEN, annotations).unwrap();
    image::load_from_memory(&png).unwrap().into_rgba8()
}

#[test]
fn blur_hides_detail_at_every_strength_and_only_inside_its_rect() {
    for width in [MIN_STROKE_WIDTH, 16.0, MAX_STROKE_WIDTH] {
        let img = export(1, &[blur(width)]);
        for x in 50..150 {
            let value = img.get_pixel(x, 100)[0];
            assert!((90..=165).contains(&value), "width {width}, x {x}: {value}");
        }
        assert_eq!(img.get_pixel(48, 100)[0], 0);
        assert_eq!(img.get_pixel(49, 100)[0], 255);
        assert_eq!(img.get_pixel(150, 100)[0], 0);
    }
}

#[test]
fn thicker_blur_hides_larger_detail() {
    let contrast = |width| {
        let img = export(10, &[blur(width)]);
        let row = (50..150).map(|x| img.get_pixel(x, 100)[0]);
        row.clone().max().unwrap() - row.min().unwrap()
    };
    assert!(contrast(MIN_STROKE_WIDTH) > 150);
    assert!(contrast(MAX_STROKE_WIDTH) < 60);
}

#[test]
fn other_annotations_stay_sharp_above_later_blur() {
    let line = Annotation::Line {
        start: Point::new(20.0, 100.0),
        end: Point::new(180.0, 100.0),
        style: Style {
            color: [255, 0, 0, 255],
            stroke_width: 6.0,
            sketchy: false,
            seed: 1,
            ..Style::default()
        },
    };
    let img = export(1, &[line, blur(16.0)]);
    assert_eq!(img.get_pixel(100, 100).0, [255, 0, 0, 255]);
}

#[test]
fn drawing_with_blur_tool_commits_rect_with_preview() {
    let mut state = AppState::new(vec![striped_monitor(1)]);
    let mut drag = |from: Point, to: Point, tool: ToolKind| {
        state.handle_event(AppEvent::SelectTool(tool));
        state.handle_event(AppEvent::PointerDown {
            monitor_idx: 0,
            local: from,
            button: Button::Left,
        });
        state.handle_event(AppEvent::PointerUp {
            monitor_idx: 0,
            local: Some(to),
            button: Button::Left,
        });
    };
    drag(
        Point::new(0.0, 0.0),
        Point::new(200.0, 200.0),
        ToolKind::Select,
    );
    drag(
        Point::new(50.0, 50.0),
        Point::new(150.0, 150.0),
        ToolKind::Blur,
    );

    assert!(matches!(
        state.annotations.committed(),
        [Annotation::Blur { rect, preview: Some(_), .. }] if *rect == BLURRED
    ));
}
