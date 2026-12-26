use rustcapture_capture::CaptureFrame;
use rustcapture_core::{AfterCaptureStep, Rect, WindowInfo};
use rustcapture_recording::RecordingSession;
use rustcapture_storage::{AppPaths, HistoryStore, SettingsStore};
use rustcapture_uploaders::UploaderStore;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverlayPurpose {
    CaptureRegion,
    CaptureOcr,
    RecordMp4Region,
    RecordGifRegion,
}

pub struct PendingOverlay {
    pub frame: CaptureFrame,
    pub png_base64: String,
    pub windows: Vec<WindowInfo>,
    pub purpose: OverlayPurpose,
    pub steps_override: Option<Vec<AfterCaptureStep>>,
}

pub struct AppState {
    pub paths: AppPaths,
    pub settings_store: Arc<SettingsStore>,
    pub history_store: Arc<HistoryStore>,
    pub uploader_store: Arc<UploaderStore>,
    pub pending_overlay: Mutex<Option<PendingOverlay>>,
    pub active_recording: Mutex<Option<RecordingSession>>,
    pub started_at: Instant,
}

impl AppState {
    pub fn new(
        paths: AppPaths,
        settings_store: Arc<SettingsStore>,
        history_store: Arc<HistoryStore>,
        uploader_store: Arc<UploaderStore>,
    ) -> Self {
        Self {
            paths,
            settings_store,
            history_store,
            uploader_store,
            pending_overlay: Mutex::new(None),
            active_recording: Mutex::new(None),
            started_at: Instant::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverlaySnapshotDto {
    pub bounds: Rect,
    pub image_data_url: String,
    pub windows: Vec<WindowInfo>,
    pub purpose: OverlayPurpose,
}
