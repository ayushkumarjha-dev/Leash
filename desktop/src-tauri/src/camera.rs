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

        let mut camera = Camera::new(index, requested)
            .map_err(|e| format!("webcam unavailable or blocked (check lock screen / privacy settings): {e}"))?;
        camera
            .open_stream()
            .map_err(|e| format!("failed to start webcam stream (another app may be using it): {e}"))?;

        let mut last_frame = None;
        for _ in 0..3 {
            if let Ok(frame) = camera.frame() {
                last_frame = Some(frame);
            }
        }
        let _ = camera.stop_stream();

        let frame = last_frame.ok_or_else(|| "camera returned no frames".to_string())?;
        let res = frame.resolution();
        let rgb = frame
            .decode_image::<RgbFormat>()
            .map_err(|e| format!("failed to decode camera frame: {e}"))?;
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> =
            ImageBuffer::from_raw(res.width_x, res.height_y, rgb.into_raw())
                .ok_or_else(|| "invalid RGB frame dimensions".to_string())?;

        let mut jpeg = Vec::new();
        img.write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)
            .map_err(|e| format!("failed to encode JPEG: {e}"))?;
        Ok(jpeg)
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err("camera capture is only supported on Windows".to_string())
    }
}
