use image::RgbaImage;
use libwayshot::WayshotConnection;
use libwayshot::output::OutputInfo;

pub fn capture(connection: &WayshotConnection, output: &OutputInfo) -> Result<RgbaImage, String> {
    connection
        .screenshot_single_output(output, false)
        .map(|image| image.into_rgba8())
        .map_err(|e| e.to_string())
}
