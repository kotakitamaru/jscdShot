use jscd_shot::platform::capture_kwin::decode_pixels;
use jscd_shot::platform::names_kde;

const RGB32: u32 = 4;
const ARGB32_PREMULTIPLIED: u32 = 6;
const RGBX8888: u32 = 16;

#[test]
fn decodes_rgbx_and_forces_opaque_alpha() {
    let img = decode_pixels(&[10, 20, 30, 0], 1, 1, 4, RGBX8888).unwrap();
    assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 255]);
}

#[test]
fn decodes_bgra_formats_to_rgba() {
    for format in [RGB32, ARGB32_PREMULTIPLIED] {
        let img = decode_pixels(&[30, 20, 10, 255], 1, 1, 4, format).unwrap();
        assert_eq!(img.get_pixel(0, 0).0, [10, 20, 30, 255]);
    }
}

#[test]
fn skips_row_padding() {
    let data = [1, 2, 3, 255, 99, 99, 99, 99, 4, 5, 6, 255, 99, 99, 99, 99];
    let img = decode_pixels(&data, 1, 2, 8, RGBX8888).unwrap();
    assert_eq!(img.get_pixel(0, 0).0, [1, 2, 3, 255]);
    assert_eq!(img.get_pixel(0, 1).0, [4, 5, 6, 255]);
}

#[test]
fn rejects_incomplete_or_malformed_images() {
    assert!(decode_pixels(&[0; 7], 1, 2, 4, RGBX8888).is_err());
    assert!(decode_pixels(&[0; 8], 2, 1, 4, RGBX8888).is_err());
    assert!(decode_pixels(&[], 0, 0, 0, RGBX8888).is_err());
}

#[test]
fn rejects_unknown_pixel_format() {
    let err = decode_pixels(&[0; 4], 1, 1, 4, 999).unwrap_err();
    assert!(err.contains("999"));
}

#[test]
fn detects_kde_in_desktop_list() {
    assert!(names_kde("KDE"));
    assert!(names_kde("custom:KDE"));
    assert!(!names_kde("Hyprland"));
    assert!(!names_kde(""));
}
