#![allow(dead_code)]

use iced::mouse::Button;
use image::{Rgba, RgbaImage};
use jscd_shot::app::{AppEvent, AppState};
use jscd_shot::capture::MonitorCapture;
use jscd_shot::geometry::{Point, Rect};

pub fn monitor(logical_rect: Rect, scale: f32, color: [u8; 4]) -> MonitorCapture {
    let width = (logical_rect.width * scale).round() as u32;
    let height = (logical_rect.height * scale).round() as u32;
    let rgba = RgbaImage::from_pixel(width, height, Rgba(color));
    MonitorCapture::new("DP-1".to_string(), logical_rect, rgba)
}

pub fn press(state: &mut AppState, at: Point, button: Button) {
    state.handle_event(AppEvent::PointerDown {
        monitor_idx: 0,
        local: at,
        button,
    });
}

pub fn release(state: &mut AppState, at: Point, button: Button) {
    state.handle_event(AppEvent::PointerUp {
        monitor_idx: 0,
        local: Some(at),
        button,
    });
}

pub fn drag(state: &mut AppState, from: Point, to: Point, button: Button) {
    press(state, from, button);
    release(state, to, button);
}
