use jscd_shot::annotations::shapes::PathSegment;
use jscd_shot::annotations::{
    AnnotationStore, MAX_STROKE_WIDTH, MIN_STROKE_WIDTH, Style, ToolKind, freehand, rough, shapes,
};
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::geometry::{Point, Rect};

#[test]
fn arrow_geometry_points_along_direction() {
    let g = shapes::arrow_geometry(Point::new(0.0, 0.0), Point::new(100.0, 0.0), 4.0).unwrap();
    assert_eq!(g.head[0], Point::new(100.0, 0.0));
    assert!(g.shaft_end.x > 0.0 && g.shaft_end.x < 100.0);
    assert!((g.head[1].y + g.head[2].y).abs() < 1e-4);
}

#[test]
fn snap_angle_45_snaps_near_horizontal() {
    let p = shapes::snap_angle_45(Point::new(10.0, 10.0), Point::new(110.0, 15.0));
    assert!((p.y - 10.0).abs() < 1e-3);
    assert!(p.x > 100.0);
}

#[test]
fn constrain_square_preserves_quadrant() {
    let r = shapes::constrain_square(Point::new(100.0, 100.0), Point::new(60.0, 80.0));
    assert_eq!(r, Rect::new(60.0, 60.0, 40.0, 40.0));
}

#[test]
fn draw_commit_undo_redo_cycle() {
    let mut store = AnnotationStore::default();
    let style = Style::default();

    store.begin_draw(ToolKind::Arrow, Point::new(10.0, 10.0), style);
    store.update_draw(Point::new(100.0, 50.0), false);
    assert!(store.is_drawing());
    store.finish_draw();

    assert!(!store.is_drawing());
    assert_eq!(store.committed().len(), 1);
    assert!(store.can_undo());
    assert!(!store.can_redo());

    store.undo();
    assert_eq!(store.committed().len(), 0);
    assert!(store.can_redo());

    store.redo();
    assert_eq!(store.committed().len(), 1);
    assert!(!store.can_redo());
}

#[test]
fn new_stroke_clears_redo_stack() {
    let mut store = AnnotationStore::default();
    let style = Style::default();

    store.begin_draw(ToolKind::Line, Point::new(0.0, 0.0), style);
    store.update_draw(Point::new(50.0, 50.0), false);
    store.finish_draw();
    store.undo();
    assert!(store.can_redo());

    store.begin_draw(ToolKind::Rect, Point::new(0.0, 0.0), style);
    store.update_draw(Point::new(30.0, 40.0), false);
    store.finish_draw();
    assert!(!store.can_redo());
    assert_eq!(store.committed().len(), 1);
}

#[test]
fn adjusting_stroke_width_updates_active_draft() {
    let mut store = AnnotationStore::default();
    store.begin_draw(ToolKind::Rect, Point::new(0.0, 0.0), Style::default());
    store.update_draw(Point::new(40.0, 40.0), false);
    store.active_mut().unwrap().style_mut().stroke_width = 12.0;
    store.finish_draw();

    match &store.committed()[0] {
        jscd_shot::annotations::Annotation::Rect { style, .. } => {
            assert_eq!(style.stroke_width, 12.0);
        }
        other => panic!("expected Rect, got {other:?}"),
    }
}

#[test]
fn rough_shapes_are_deterministic_per_seed_and_vary_across_seeds() {
    let rect = Rect::new(20.0, 20.0, 160.0, 100.0);
    let r1 = rough::rough_rect(rect, 4.0, 7);
    let r2 = rough::rough_rect(rect, 4.0, 7);
    let r3 = rough::rough_rect(rect, 4.0, 8);

    assert_eq!(r1.len(), 8);
    assert_eq!(r1, r2);
    assert_ne!(r1, r3);

    let arrow = rough::rough_arrow(Point::new(0.0, 0.0), Point::new(120.0, 40.0), 4.0, 11);
    assert_eq!(arrow.len(), 6);

    let ellipse = rough::rough_ellipse(rect, 4.0, 13);
    assert_eq!(ellipse.len(), 2);
    assert!(ellipse[0].len() >= 10);

    let outline = freehand::ink_outline(
        &[
            Point::new(0.0, 0.0),
            Point::new(20.0, 0.0),
            Point::new(40.0, 0.0),
            Point::new(60.0, 0.0),
        ],
        &[0.0, 40.0, 80.0, 120.0],
        8.0,
    )
    .unwrap();
    assert!(outline.len() >= 10);
}

#[test]
fn slow_medium_and_fast_freehand_strokes_have_distinct_widths() {
    // 125Hz mouse (8ms per sample): slow=60px/s (0.48px/8ms), medium=375px/s (3px/8ms), fast=1500px/s (12px/8ms)
    let make = |px_per_step: f32, n: usize| {
        let pts: Vec<Point> = (0..n)
            .map(|i| Point::new(i as f32 * px_per_step, 50.0))
            .collect();
        let ts: Vec<f32> = (0..n).map(|i| i as f32 * 8.0).collect();
        (pts, ts)
    };

    let (slow_p, slow_t) = make(0.6, 50);
    let (med_p, med_t) = make(3.0, 50);
    let (fast_p, fast_t) = make(12.0, 30);

    let span_y = |path: &[PathSegment]| {
        let ys = path.iter().filter_map(|segment| match segment {
            PathSegment::Quad(_, to) => Some(to.y),
            _ => None,
        });
        let (min, max) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), y| {
            (min.min(y), max.max(y))
        });
        max - min
    };

    let slow_h = span_y(&freehand::ink_outline(&slow_p, &slow_t, 10.0).unwrap());
    let med_h = span_y(&freehand::ink_outline(&med_p, &med_t, 10.0).unwrap());
    let fast_h = span_y(&freehand::ink_outline(&fast_p, &fast_t, 10.0).unwrap());

    assert!(slow_h > 13.5, "slow={slow_h}");
    assert!(med_h > 7.5 && med_h < 11.5, "med={med_h}");
    assert!(fast_h < 6.0, "fast={fast_h}");
    assert!(slow_h > med_h + 2.5, "slow={slow_h} med={med_h}");
    assert!(med_h > fast_h + 2.0, "med={med_h} fast={fast_h}");
}

#[test]
fn stroke_width_clamps_within_bounds() {
    let mut state = AppState::new(vec![]);
    state.handle_event(AppEvent::AdjustStrokeWidth(200.0));
    assert_eq!(state.style.stroke_width, MAX_STROKE_WIDTH);
    assert!(state.style.stroke_width >= 72.0);

    state.handle_event(AppEvent::AdjustStrokeWidth(-500.0));
    assert_eq!(state.style.stroke_width, MIN_STROKE_WIDTH);
}

#[test]
fn fast_freehand_start_is_not_wide_after_initial_click_delay() {
    let mut pts = vec![Point::new(0.0, 50.0)];
    let mut ts = vec![0.0];
    for i in 1..=25 {
        pts.push(Point::new(i as f32 * 12.0, 50.0));
        ts.push(150.0 + (i - 1) as f32 * 8.0);
    }

    let outline = freehand::ink_outline(&pts, &ts, 10.0).unwrap();
    let span_in_x = |min_x: f32, max_x: f32| {
        let ys = outline.iter().filter_map(|segment| match segment {
            PathSegment::Quad(_, to) if to.x >= min_x && to.x <= max_x => Some(to.y),
            _ => None,
        });
        let (min, max) = ys.fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), y| {
            (min.min(y), max.max(y))
        });
        max - min
    };

    let start_h = span_in_x(-20.0, 40.0);
    let mid_h = span_in_x(100.0, 220.0);
    assert!(start_h < 5.0, "start={start_h} mid={mid_h}");
    assert!((start_h - mid_h).abs() < 1.0, "start={start_h} mid={mid_h}");
}
