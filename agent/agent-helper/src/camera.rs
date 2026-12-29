//! Desktop webcam capture in the signed-in user session via `nokhwa` (MSMF on Windows).
//! Always returns a clear, plain-language error if the camera is unavailable, busy,
//! or blocked by the lock screen, and zeroizes raw pixel buffers after encoding.

use crate::platform;
use image::{ImageBuffer, ImageFormat, Rgb};
use std::io::Cursor;

pub fn capture_single_jpeg() -> Result<Vec<u8>, String> {
    #[cfg(target_os = "windows")]
    {
        use nokhwa::pixel_format::RgbFormat;
        use nokhwa::utils::{CameraIndex, RequestedFormat, RequestedFormatType};
        use nokhwa::Camera;

        let index = CameraIndex::Index(0);
        let requested =
            RequestedFormat::new::<RgbFormat>(RequestedFormatType::AbsoluteHighestFrameRate);

        let mut camera = Camera::new(index, requested).map_err(|e| {
            map_camera_error(
                &e.to_string(),
                "Webcam is unavailable or blocked. Check Windows camera privacy settings or unlock the screen.",
            )
        })?;
        camera.open_stream().map_err(|e| {
            map_camera_error(
                &e.to_string(),
                "Could not start the webcam. Close any other app using the camera and try again.",
            )
        })?;

        // Grab a couple of warm-up frames so auto-exposure settles.
        let mut last_frame = None;
        for _ in 0..3 {
            if let Ok(frame) = camera.frame() {
                last_frame = Some(frame);
            }
        }
        let _ = camera.stop_stream();

        let frame = last_frame.ok_or_else(|| {
            "The camera did not return an image. Make sure it is connected and uncovered."
                .to_string()
        })?;
        let res = frame.resolution();
        let rgb = frame.decode_image::<RgbFormat>().map_err(|_| {
            "Could not process the camera image. Please try again.".to_string()
        })?;
        let mut raw_rgb = rgb.into_raw();
        let img_res: Option<ImageBuffer<Rgb<u8>, Vec<u8>>> =
            ImageBuffer::from_raw(res.width_x, res.height_y, raw_rgb.clone());
        platform::zeroize_bytes(&mut raw_rgb);

        let mut img =
            img_res.ok_or_else(|| "The camera returned an unsupported image size.".to_string())?;
        let mut jpeg = Vec::new();
        let encode_res = img.write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg);
        platform::zeroize_bytes(img.as_mut());
        if encode_res.is_err() {
            platform::zeroize_bytes(&mut jpeg);
            return Err("Could not save the camera image.".to_string());
        }
        Ok(jpeg)
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("Camera capture is only supported on Windows.".to_string())
    }
}

#[cfg(target_os = "windows")]
fn map_camera_error(raw: &str, default_msg: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("access") || lower.contains("denied") || lower.contains("permission") {
        "Camera permission is blocked in Windows Privacy & security settings.".to_string()
    } else if lower.contains("in use") || lower.contains("busy") || lower.contains("exclusive") {
        "The webcam is currently in use by another application.".to_string()
    } else {
        default_msg.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn test_live_webcam_capture() {
        let res = capture_single_jpeg();
        println!(
            "capture_single_jpeg result: {:?}",
            res.as_ref().map(|v| v.len())
        );
        assert!(res.is_ok(), "capture failed: {:?}", res.err());
    }
}
