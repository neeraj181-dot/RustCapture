use arboard::{Clipboard, ImageData};
use image::DynamicImage;
use rustcapture_core::{CaptureError, Result};
use std::borrow::Cow;

pub fn copy_image_to_clipboard(img: &DynamicImage) -> Result<()> {
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut clipboard = Clipboard::new()
        .map_err(|e| CaptureError::ClipboardError(format!("Clipboard open failed: {e}")))?;
    clipboard
        .set_image(ImageData {
            width: width as usize,
            height: height as usize,
            bytes: Cow::Borrowed(rgba.as_raw()),
        })
        .map_err(|e| CaptureError::ClipboardError(format!("Clipboard write image failed: {e}")))?;
    Ok(())
}

pub fn copy_text_to_clipboard(text: &str) -> Result<()> {
    let mut clipboard = Clipboard::new()
        .map_err(|e| CaptureError::ClipboardError(format!("Clipboard open failed: {e}")))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| CaptureError::ClipboardError(format!("Clipboard write text failed: {e}")))?;
    Ok(())
}
