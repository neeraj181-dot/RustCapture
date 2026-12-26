use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureMode {
    Fullscreen,
    ActiveMonitor,
    Region,
    ActiveWindow,
    Scrolling,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub bounds: Rect,
    pub work_area: Rect,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub handle: isize,
    pub title: String,
    pub class_name: String,
    pub process_name: String,
    pub bounds: Rect,
    pub client_bounds: Rect,
    pub is_minimized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputImageFormat {
    Png,
    Jpeg,
    Webp,
    Bmp,
}

impl OutputImageFormat {
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterCaptureStep {
    Annotate,
    CopyToClipboard,
    SaveToFile,
    RunOcr,
    Upload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowConfig {
    pub id: String,
    pub name: String,
    pub capture_mode: CaptureMode,
    pub steps: Vec<AfterCaptureStep>,
    pub uploader_id: Option<String>,
    pub auto_copy_url: bool,
}

impl Default for WorkflowConfig {
    fn default() -> Self {
        Self {
            id: "default".to_string(),
            name: "Standard Capture".to_string(),
            capture_mode: CaptureMode::Region,
            steps: vec![
                AfterCaptureStep::CopyToClipboard,
                AfterCaptureStep::SaveToFile,
            ],
            uploader_id: None,
            auto_copy_url: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub id: i64,
    pub file_name: String,
    pub file_path: String,
    pub created_at: DateTime<Utc>,
    pub media_type: String,
    pub capture_mode: String,
    pub width: u32,
    pub height: u32,
    pub file_size_bytes: u64,
    pub window_title: Option<String>,
    pub process_name: Option<String>,
    pub ocr_text: Option<String>,
    pub host: Option<String>,
    pub url: Option<String>,
    pub thumbnail_url: Option<String>,
    pub deletion_url: Option<String>,
    pub favorite: bool,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyBinding {
    pub id: String,
    pub label: String,
    pub action: HotkeyAction,
    pub accelerator: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    CaptureRegion,
    CaptureFullscreen,
    CaptureActiveWindow,
    CaptureScrolling,
    CaptureOcr,
    RecordScreen,
    RecordGif,
    OpenMainWindow,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub screenshots_dir: String,
    pub recordings_dir: String,
    pub file_name_pattern: String,
    pub subfolder_pattern: String,
    pub image_format: OutputImageFormat,
    pub jpeg_quality: u8,
    pub include_cursor: bool,
    pub auto_copy_to_clipboard: bool,
    pub auto_save_to_file: bool,
    pub open_editor_after_capture: bool,
    pub auto_run_ocr_on_capture: bool,
    pub auto_upload_after_capture: bool,
    pub active_uploader_id: Option<String>,
    pub auto_copy_upload_url: bool,
    pub minimize_to_tray: bool,
    pub start_with_windows: bool,
    pub show_notifications: bool,
    pub auto_increment_counter: u64,
    pub recording_fps: u32,
    pub gif_fps: u32,
    pub recording_codec: String,
    pub recording_audio_device: Option<String>,
    pub recording_system_audio: bool,
    pub ffmpeg_path: Option<String>,
    pub ocr_language: Option<String>,
    pub hotkeys: Vec<HotkeyBinding>,
    pub workflows: Vec<WorkflowConfig>,
    pub active_workflow_id: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        let pictures = dirs::picture_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("RustCapture")
            .to_string_lossy()
            .to_string();

        let videos = dirs::video_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("RustCapture")
            .to_string_lossy()
            .to_string();

        Self {
            theme: ThemeMode::Dark,
            screenshots_dir: pictures,
            recordings_dir: videos,
            file_name_pattern: "RustCapture_%y-%mo-%d_%h-%mi-%s_%i".to_string(),
            subfolder_pattern: "%y-%mo".to_string(),
            image_format: OutputImageFormat::Png,
            jpeg_quality: 92,
            include_cursor: false,
            auto_copy_to_clipboard: true,
            auto_save_to_file: true,
            open_editor_after_capture: false,
            auto_run_ocr_on_capture: false,
            auto_upload_after_capture: false,
            active_uploader_id: None,
            auto_copy_upload_url: true,
            minimize_to_tray: true,
            start_with_windows: false,
            show_notifications: true,
            auto_increment_counter: 1,
            recording_fps: 60,
            gif_fps: 15,
            recording_codec: "libx264".to_string(),
            recording_audio_device: None,
            recording_system_audio: false,
            ffmpeg_path: None,
            ocr_language: None,
            hotkeys: vec![
                HotkeyBinding {
                    id: "region".to_string(),
                    label: "Capture Region".to_string(),
                    action: HotkeyAction::CaptureRegion,
                    accelerator: "Ctrl+Shift+S".to_string(),
                    enabled: true,
                },
                HotkeyBinding {
                    id: "fullscreen".to_string(),
                    label: "Capture Fullscreen".to_string(),
                    action: HotkeyAction::CaptureFullscreen,
                    accelerator: "Ctrl+Shift+F".to_string(),
                    enabled: true,
                },
                HotkeyBinding {
                    id: "window".to_string(),
                    label: "Capture Active Window".to_string(),
                    action: HotkeyAction::CaptureActiveWindow,
                    accelerator: "Ctrl+Shift+W".to_string(),
                    enabled: true,
                },
                HotkeyBinding {
                    id: "ocr".to_string(),
                    label: "Capture Region OCR".to_string(),
                    action: HotkeyAction::CaptureOcr,
                    accelerator: "Ctrl+Shift+O".to_string(),
                    enabled: true,
                },
                HotkeyBinding {
                    id: "record".to_string(),
                    label: "Toggle Screen Recording".to_string(),
                    action: HotkeyAction::RecordScreen,
                    accelerator: "Ctrl+Shift+R".to_string(),
                    enabled: true,
                },
            ],
            workflows: vec![
                WorkflowConfig::default(),
                WorkflowConfig {
                    id: "annotate_copy".to_string(),
                    name: "Annotate & Copy".to_string(),
                    capture_mode: CaptureMode::Region,
                    steps: vec![
                        AfterCaptureStep::Annotate,
                        AfterCaptureStep::CopyToClipboard,
                        AfterCaptureStep::SaveToFile,
                    ],
                    uploader_id: None,
                    auto_copy_url: true,
                },
                WorkflowConfig {
                    id: "ocr_clipboard".to_string(),
                    name: "Quick OCR".to_string(),
                    capture_mode: CaptureMode::Region,
                    steps: vec![AfterCaptureStep::RunOcr],
                    uploader_id: None,
                    auto_copy_url: false,
                },
            ],
            active_workflow_id: "default".to_string(),
        }
    }
}
