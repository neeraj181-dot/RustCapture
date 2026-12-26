pub mod clipboard;
pub mod scrolling;

#[cfg(windows)]
pub mod windows_backend;

use image::{DynamicImage, RgbaImage};
use rustcapture_core::{CaptureError, MonitorInfo, Rect, Result, WindowInfo};

#[derive(Debug, Clone)]
pub struct CaptureFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub bounds: Rect,
    pub window_title: Option<String>,
    pub process_name: Option<String>,
}

impl CaptureFrame {
    pub fn to_rgba_image(&self) -> Result<RgbaImage> {
        RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
            .ok_or_else(|| CaptureError::ImageError("Invalid capture buffer dimensions".into()))
    }

    pub fn to_dynamic_image(&self) -> Result<DynamicImage> {
        Ok(DynamicImage::ImageRgba8(self.to_rgba_image()?))
    }
}

pub trait CaptureBackend: Send + Sync {
    fn monitors(&self) -> Result<Vec<MonitorInfo>>;
    fn virtual_screen_bounds(&self) -> Result<Rect>;
    fn active_window(&self) -> Result<WindowInfo>;
    fn list_windows(&self) -> Result<Vec<WindowInfo>>;
    fn capture_rect(&self, rect: Rect, include_cursor: bool) -> Result<CaptureFrame>;
    fn capture_fullscreen(&self, include_cursor: bool) -> Result<CaptureFrame>;
    fn capture_active_monitor(&self, include_cursor: bool) -> Result<CaptureFrame>;
    fn capture_window(&self, handle: isize, include_cursor: bool) -> Result<CaptureFrame>;
}

pub fn default_backend() -> Result<Box<dyn CaptureBackend>> {
    #[cfg(windows)]
    {
        Ok(Box::new(windows_backend::WindowsCaptureBackend::new()))
    }
    #[cfg(not(windows))]
    {
        Err(CaptureError::Unsupported(
            "Screen capture backend is currently implemented for Windows; Linux/macOS backends are planned.".into(),
        ))
    }
}
