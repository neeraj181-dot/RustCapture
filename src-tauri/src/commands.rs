use crate::shortcuts::register_configured_shortcuts;
use crate::state::{AppState, OverlayPurpose, OverlaySnapshotDto, PendingOverlay};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::DynamicImage;
use rustcapture_capture::clipboard::{copy_image_to_clipboard, copy_text_to_clipboard};
use rustcapture_capture::scrolling::{
    capture_scrolling_window, ScrollMethod, ScrollingCaptureOptions,
};
use rustcapture_capture::{default_backend, CaptureFrame};
use rustcapture_core::{
    AfterCaptureStep, AppSettings, HistoryItem, NameParser, NameParserContext, OutputImageFormat,
    Rect, WindowInfo,
};
use rustcapture_image::{apply_annotations, crop_image, encode_image, resize_image, AnnotationOp};
use rustcapture_ocr::{available_languages, recognize_image, OcrResult};
use rustcapture_recording::{
    find_ffmpeg, list_audio_devices as rec_list_audio, AudioDevice, RecordingFormat,
    RecordingOptions, RecordingSession, RecordingStatus,
};
use rustcapture_uploaders::{
    upload_bytes, CustomUploaderItem, UploadOutput, UploaderKind, UploaderProfile,
};
use rustcapture_workflows::{process_captured_frame, save_edited_image, WorkflowOutcome};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindowBuilder,
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfmpegStatusDto {
    pub available: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeMetricsDto {
    pub working_set_mb: f64,
    pub private_bytes_mb: f64,
    pub uptime_secs: u64,
    pub config_dir: String,
    pub data_dir: String,
    pub history_db_bytes: u64,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings_store.get()
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .settings_store
        .save(settings.clone())
        .map_err(|e| e.to_string())?;
    register_configured_shortcuts(&app);
    Ok(settings)
}

#[tauri::command]
pub fn preview_name_pattern(state: State<'_, AppState>, pattern: String) -> String {
    let settings = state.settings_store.get();
    let ctx = NameParserContext {
        window_title: Some("Visual Studio Code".into()),
        process_name: Some("Code.exe".into()),
        width: 1920,
        height: 1080,
        auto_increment: settings.auto_increment_counter,
        timestamp: None,
        max_title_length: 48,
    };
    let name = NameParser::parse(&pattern, &ctx, false);
    format!("{name}.{}", settings.image_format.extension())
}

#[tauri::command]
pub fn get_history(
    state: State<'_, AppState>,
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<HistoryItem>, String> {
    state
        .history_store
        .list(search.as_deref(), limit.unwrap_or(100), offset.unwrap_or(0))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_history_favorite(state: State<'_, AppState>, id: i64) -> Result<bool, String> {
    state
        .history_store
        .toggle_favorite(id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_history_item(
    state: State<'_, AppState>,
    id: i64,
    delete_file: Option<bool>,
) -> Result<(), String> {
    if delete_file.unwrap_or(false) {
        if let Ok(items) = state.history_store.list(None, 500, 0) {
            if let Some(item) = items.into_iter().find(|i| i.id == id) {
                if !item.file_path.is_empty() {
                    let _ = std::fs::remove_file(&item.file_path);
                }
            }
        }
    }
    state.history_store.delete(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn read_image_data_url(path: String) -> Result<String, String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("Cannot read '{path}': {e}"))?;
    let mime = match PathBuf::from(&path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("bmp") => "image/bmp",
        _ => "image/png",
    };
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command]
pub fn copy_history_image(path: String) -> Result<(), String> {
    let img = image::open(&path).map_err(|e| format!("Cannot open image: {e}"))?;
    copy_image_to_clipboard(&img).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn copy_text(text: String) -> Result<(), String> {
    copy_text_to_clipboard(&text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        let p = PathBuf::from(&path);
        if p.exists() {
            std::process::Command::new("explorer.exe")
                .args(["/select,", &path])
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if let Some(parent) = p.parent() {
            std::process::Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
    Ok(())
}

async fn hide_main_temporarily(app: &AppHandle, hide: bool) -> bool {
    if !hide {
        return false;
    }
    if let Some(win) = app.get_webview_window("main") {
        let was_visible = win.is_visible().unwrap_or(false);
        if was_visible {
            let _ = win.hide();
            tokio::time::sleep(Duration::from_millis(180)).await;
            return true;
        }
    }
    false
}

fn restore_main_if_needed(app: &AppHandle, was_visible: bool) {
    if was_visible {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

async fn finalize_frame(
    app: &AppHandle,
    state: &AppState,
    frame: CaptureFrame,
    mode_label: &str,
    steps_override: Option<Vec<AfterCaptureStep>>,
) -> Result<WorkflowOutcome, String> {
    let uploaders = state.uploader_store.load().unwrap_or_default();
    let outcome = process_captured_frame(
        frame,
        mode_label,
        steps_override,
        &state.settings_store,
        &state.history_store,
        &uploaders,
    )
    .await
    .map_err(|e| e.to_string())?;

    let _ = app.emit("capture-completed", &outcome);
    Ok(outcome)
}

#[tauri::command]
pub async fn capture_fullscreen(
    app: AppHandle,
    state: State<'_, AppState>,
    hide_window: Option<bool>,
    steps_override: Option<Vec<AfterCaptureStep>>,
) -> Result<WorkflowOutcome, String> {
    let was_visible = hide_main_temporarily(&app, hide_window.unwrap_or(true)).await;
    let include_cursor = state.settings_store.get().include_cursor;
    let frame_res = tokio::task::spawn_blocking(move || {
        let backend = default_backend()?;
        backend.capture_fullscreen(include_cursor)
    })
    .await
    .map_err(|e| e.to_string())?;

    restore_main_if_needed(&app, was_visible);
    let frame = frame_res.map_err(|e| e.to_string())?;
    finalize_frame(&app, &state, frame, "fullscreen", steps_override).await
}

#[tauri::command]
pub async fn capture_active_monitor(
    app: AppHandle,
    state: State<'_, AppState>,
    hide_window: Option<bool>,
    steps_override: Option<Vec<AfterCaptureStep>>,
) -> Result<WorkflowOutcome, String> {
    let was_visible = hide_main_temporarily(&app, hide_window.unwrap_or(true)).await;
    let include_cursor = state.settings_store.get().include_cursor;
    let frame_res = tokio::task::spawn_blocking(move || {
        let backend = default_backend()?;
        backend.capture_active_monitor(include_cursor)
    })
    .await
    .map_err(|e| e.to_string())?;

    restore_main_if_needed(&app, was_visible);
    let frame = frame_res.map_err(|e| e.to_string())?;
    finalize_frame(&app, &state, frame, "active_monitor", steps_override).await
}

#[tauri::command]
pub async fn capture_active_window(
    app: AppHandle,
    state: State<'_, AppState>,
    hide_window: Option<bool>,
    steps_override: Option<Vec<AfterCaptureStep>>,
) -> Result<WorkflowOutcome, String> {
    let was_visible = hide_main_temporarily(&app, hide_window.unwrap_or(true)).await;
    let include_cursor = state.settings_store.get().include_cursor;
    let frame_res = tokio::task::spawn_blocking(move || {
        let backend = default_backend()?;
        let win = backend.active_window()?;
        backend.capture_window(win.handle, include_cursor)
    })
    .await
    .map_err(|e| e.to_string())?;

    restore_main_if_needed(&app, was_visible);
    let frame = frame_res.map_err(|e| e.to_string())?;
    finalize_frame(&app, &state, frame, "active_window", steps_override).await
}

#[tauri::command]
pub fn list_open_windows() -> Result<Vec<WindowInfo>, String> {
    let backend = default_backend().map_err(|e| e.to_string())?;
    backend.list_windows().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn capture_specific_window(
    app: AppHandle,
    state: State<'_, AppState>,
    handle: isize,
) -> Result<WorkflowOutcome, String> {
    let was_visible = hide_main_temporarily(&app, true).await;
    let include_cursor = state.settings_store.get().include_cursor;
    let frame_res = tokio::task::spawn_blocking(move || {
        let backend = default_backend()?;
        backend.capture_window(handle, include_cursor)
    })
    .await
    .map_err(|e| e.to_string())?;

    restore_main_if_needed(&app, was_visible);
    let frame = frame_res.map_err(|e| e.to_string())?;
    finalize_frame(&app, &state, frame, "window", None).await
}

#[tauri::command]
pub async fn start_region_overlay(
    app: AppHandle,
    state: State<'_, AppState>,
    purpose: Option<OverlayPurpose>,
    steps_override: Option<Vec<AfterCaptureStep>>,
) -> Result<(), String> {
    let purpose = purpose.unwrap_or(OverlayPurpose::CaptureRegion);
    let _ = hide_main_temporarily(&app, true).await;

    let include_cursor = state.settings_store.get().include_cursor;
    let (frame, windows, png_b64) = tokio::task::spawn_blocking(
        move || -> Result<(CaptureFrame, Vec<WindowInfo>, String), String> {
            let backend = default_backend().map_err(|e| e.to_string())?;
            let frame = backend
                .capture_fullscreen(include_cursor)
                .map_err(|e| e.to_string())?;
            let windows = backend.list_windows().unwrap_or_default();
            let dyn_img = frame.to_dynamic_image().map_err(|e| e.to_string())?;
            let png_bytes =
                encode_image(&dyn_img, OutputImageFormat::Png, 90).map_err(|e| e.to_string())?;
            let b64 = format!("data:image/png;base64,{}", STANDARD.encode(png_bytes));
            Ok((frame, windows, b64))
        },
    )
    .await
    .map_err(|e| e.to_string())??;

    let bounds = frame.bounds;

    {
        let mut guard = state
            .pending_overlay
            .lock()
            .map_err(|_| "Overlay lock poisoned".to_string())?;
        *guard = Some(PendingOverlay {
            frame,
            png_base64: png_b64,
            windows,
            purpose,
            steps_override,
        });
    }

    if let Some(existing) = app.get_webview_window("overlay") {
        let _ = existing.set_position(PhysicalPosition::new(bounds.x, bounds.y));
        let _ = existing.set_size(PhysicalSize::new(bounds.width, bounds.height));
        let _ = existing.emit("overlay-refresh", ());
        let _ = existing.show();
        let _ = existing.set_focus();
    } else {
        let win = WebviewWindowBuilder::new(
            &app,
            "overlay",
            WebviewUrl::App("index.html?window=overlay".into()),
        )
        .title("RustCapture Region Selector")
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .visible(false)
        .build()
        .map_err(|e| format!("Failed to create overlay window: {e}"))?;

        let _ = win.set_position(PhysicalPosition::new(bounds.x, bounds.y));
        let _ = win.set_size(PhysicalSize::new(bounds.width, bounds.height));
        let _ = win.show();
        let _ = win.set_focus();
    }

    Ok(())
}

#[tauri::command]
pub fn get_overlay_snapshot(state: State<'_, AppState>) -> Result<OverlaySnapshotDto, String> {
    let guard = state
        .pending_overlay
        .lock()
        .map_err(|_| "Overlay lock poisoned".to_string())?;
    let pending = guard
        .as_ref()
        .ok_or_else(|| "No active overlay snapshot".to_string())?;

    Ok(OverlaySnapshotDto {
        bounds: pending.frame.bounds,
        image_data_url: pending.png_base64.clone(),
        windows: pending.windows.clone(),
        purpose: pending.purpose,
    })
}

#[tauri::command]
pub async fn complete_region_overlay(
    app: AppHandle,
    state: State<'_, AppState>,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> Result<Option<WorkflowOutcome>, String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }

    let pending = {
        let mut guard = state
            .pending_overlay
            .lock()
            .map_err(|_| "Overlay lock poisoned".to_string())?;
        guard.take()
    }
    .ok_or_else(|| "No active overlay session".to_string())?;

    let screen_rect = Rect::new(
        pending.frame.bounds.x + x.max(0),
        pending.frame.bounds.y + y.max(0),
        width,
        height,
    );

    match pending.purpose {
        OverlayPurpose::RecordMp4Region | OverlayPurpose::RecordGifRegion => {
            let format = if pending.purpose == OverlayPurpose::RecordGifRegion {
                RecordingFormat::Gif
            } else {
                RecordingFormat::Mp4
            };
            start_recording_internal(&app, &state, format, Some(screen_rect))?;
            restore_main_if_needed(&app, true);
            Ok(None)
        }
        OverlayPurpose::CaptureRegion | OverlayPurpose::CaptureOcr => {
            let full_img = pending
                .frame
                .to_dynamic_image()
                .map_err(|e| e.to_string())?;
            let cropped =
                crop_image(&full_img, Rect::new(x, y, width, height)).map_err(|e| e.to_string())?;
            let rgba = cropped.to_rgba8();
            let (cw, ch) = rgba.dimensions();
            let cropped_frame = CaptureFrame {
                width: cw,
                height: ch,
                rgba: rgba.into_raw(),
                bounds: screen_rect,
                window_title: None,
                process_name: None,
            };

            let steps = if pending.purpose == OverlayPurpose::CaptureOcr {
                Some(vec![AfterCaptureStep::RunOcr])
            } else {
                pending.steps_override
            };
            let mode = if pending.purpose == OverlayPurpose::CaptureOcr {
                "ocr_region"
            } else {
                "region"
            };

            restore_main_if_needed(&app, true);
            let outcome = finalize_frame(&app, &state, cropped_frame, mode, steps).await?;
            Ok(Some(outcome))
        }
    }
}

#[tauri::command]
pub fn cancel_region_overlay(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    if let Ok(mut guard) = state.pending_overlay.lock() {
        *guard = None;
    }
    restore_main_if_needed(&app, true);
    Ok(())
}

#[tauri::command]
pub async fn capture_scrolling(
    app: AppHandle,
    state: State<'_, AppState>,
    window_handle: Option<isize>,
    scroll_method: Option<ScrollMethod>,
    max_frames: Option<usize>,
) -> Result<WorkflowOutcome, String> {
    let was_visible = hide_main_temporarily(&app, true).await;
    let opts = ScrollingCaptureOptions {
        scroll_method: scroll_method.unwrap_or(ScrollMethod::MouseWheel),
        max_frames: max_frames.unwrap_or(16),
        ..Default::default()
    };

    #[cfg(windows)]
    let res =
        tokio::task::spawn_blocking(move || capture_scrolling_window(window_handle, None, &opts))
            .await
            .map_err(|e| e.to_string())?;

    #[cfg(not(windows))]
    let res: rustcapture_core::Result<(
        CaptureFrame,
        rustcapture_capture::scrolling::ScrollingStitchReport,
    )> = Err(rustcapture_core::CaptureError::Unsupported(
        "Scrolling capture is Windows-only for now".into(),
    ));

    restore_main_if_needed(&app, was_visible);
    let (frame, _report) = res.map_err(|e| e.to_string())?;
    finalize_frame(&app, &state, frame, "scrolling", None).await
}

#[tauri::command]
pub fn run_ocr_on_history(
    state: State<'_, AppState>,
    history_id: i64,
    file_path: String,
    language: Option<String>,
) -> Result<OcrResult, String> {
    let img = image::open(&file_path).map_err(|e| format!("Failed to open image: {e}"))?;
    let lang = language.or_else(|| state.settings_store.get().ocr_language);
    let res = recognize_image(&img, lang.as_deref()).map_err(|e| e.to_string())?;
    let _ = state.history_store.update_ocr_text(history_id, &res.text);
    Ok(res)
}

#[tauri::command]
pub fn list_ocr_languages() -> Vec<String> {
    available_languages()
}

#[derive(Debug, Clone, Deserialize)]
pub struct EditorSaveRequest {
    pub source_path: String,
    pub output_path: Option<String>,
    pub crop: Option<Rect>,
    pub resize: Option<(u32, u32, bool)>,
    pub operations: Vec<AnnotationOp>,
    pub copy_to_clipboard: bool,
}

#[tauri::command]
pub fn apply_editor_operations(
    state: State<'_, AppState>,
    req: EditorSaveRequest,
) -> Result<String, String> {
    let mut img = image::open(&req.source_path).map_err(|e| format!("Open failed: {e}"))?;
    if !req.operations.is_empty() {
        img = apply_annotations(&img, &req.operations);
    }
    if let Some(crop) = req.crop {
        img = crop_image(&img, crop).map_err(|e| e.to_string())?;
    }
    if let Some((w, h, keep_aspect)) = req.resize {
        img = resize_image(&img, w, h, keep_aspect).map_err(|e| e.to_string())?;
    }
    if req.copy_to_clipboard {
        copy_image_to_clipboard(&img).map_err(|e| e.to_string())?;
    }
    let settings = state.settings_store.get();
    let dest = req
        .output_path
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&req.source_path));
    save_edited_image(&img, &dest, &settings).map_err(|e| e.to_string())?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub fn save_edited_canvas_png(
    state: State<'_, AppState>,
    dest_path: String,
    png_data_url: String,
    copy_to_clipboard: bool,
) -> Result<String, String> {
    let b64 = png_data_url
        .split_once(',')
        .map(|(_, right)| right)
        .unwrap_or(&png_data_url);
    let raw = STANDARD
        .decode(b64)
        .map_err(|e| format!("Invalid PNG data URL: {e}"))?;
    let img: DynamicImage =
        image::load_from_memory(&raw).map_err(|e| format!("Failed decoding PNG: {e}"))?;

    if copy_to_clipboard {
        copy_image_to_clipboard(&img).map_err(|e| e.to_string())?;
    }

    let settings = state.settings_store.get();
    let dest = PathBuf::from(&dest_path);
    save_edited_image(&img, &dest, &settings).map_err(|e| e.to_string())?;
    Ok(dest_path)
}

#[tauri::command]
pub fn list_uploaders(state: State<'_, AppState>) -> Result<Vec<UploaderProfile>, String> {
    state.uploader_store.load().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn save_uploaders(
    state: State<'_, AppState>,
    profiles: Vec<UploaderProfile>,
) -> Result<(), String> {
    state
        .uploader_store
        .save(&profiles)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_sxcu_json(
    state: State<'_, AppState>,
    raw_json: String,
) -> Result<UploaderProfile, String> {
    let item = CustomUploaderItem::from_json_str(&raw_json).map_err(|e| e.to_string())?;
    let profile = UploaderProfile {
        id: format!("sxcu-{}", Uuid::new_v4().simple()),
        name: item.name.clone(),
        kind: UploaderKind::CustomSxcu,
        imgur: None,
        gist: None,
        pastebin: None,
        s3: None,
        sxcu: Some(item),
    };
    let mut existing = state.uploader_store.load().unwrap_or_default();
    existing.push(profile.clone());
    state
        .uploader_store
        .save(&existing)
        .map_err(|e| e.to_string())?;
    Ok(profile)
}

#[tauri::command]
pub async fn upload_history_item(
    state: State<'_, AppState>,
    history_id: i64,
    file_path: String,
    uploader_id: String,
) -> Result<UploadOutput, String> {
    let profiles = state.uploader_store.load().map_err(|e| e.to_string())?;
    let profile = profiles
        .into_iter()
        .find(|p| p.id == uploader_id)
        .ok_or_else(|| "Selected uploader profile not found".to_string())?;

    let bytes = std::fs::read(&file_path).map_err(|e| format!("Cannot read file: {e}"))?;
    let file_name = PathBuf::from(&file_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("capture.png")
        .to_string();

    let output = upload_bytes(&profile, &file_name, &bytes)
        .await
        .map_err(|e| e.to_string())?;

    let _ = state.history_store.update_upload_result(
        history_id,
        &output.host,
        &output.url,
        output.thumbnail_url.as_deref(),
        output.deletion_url.as_deref(),
    );

    if state.settings_store.get().auto_copy_upload_url {
        let _ = copy_text_to_clipboard(&output.url);
    }

    Ok(output)
}

#[tauri::command]
pub fn find_ffmpeg_status(state: State<'_, AppState>) -> FfmpegStatusDto {
    let custom = state.settings_store.get().ffmpeg_path;
    let found = find_ffmpeg(custom.as_deref());
    FfmpegStatusDto {
        available: found.is_some(),
        path: found.map(|p| p.to_string_lossy().to_string()),
    }
}

#[tauri::command]
pub fn list_audio_devices(state: State<'_, AppState>) -> Result<Vec<AudioDevice>, String> {
    let custom = state.settings_store.get().ffmpeg_path;
    let Some(ffmpeg) = find_ffmpeg(custom.as_deref()) else {
        return Ok(Vec::new());
    };
    rec_list_audio(&ffmpeg).map_err(|e| e.to_string())
}

fn start_recording_internal(
    app: &AppHandle,
    state: &AppState,
    format: RecordingFormat,
    region: Option<Rect>,
) -> Result<RecordingStatus, String> {
    let mut guard = state
        .active_recording
        .lock()
        .map_err(|_| "Recording lock poisoned".to_string())?;
    if guard.is_some() {
        return Err("A recording session is already active".into());
    }

    let settings = state.settings_store.get();
    let ffmpeg = find_ffmpeg(settings.ffmpeg_path.as_deref())
        .ok_or_else(|| "FFmpeg binary was not found on PATH or in WinGet packages".to_string())?;

    let counter = state
        .settings_store
        .increment_counter()
        .unwrap_or(settings.auto_increment_counter);
    let ctx = NameParserContext {
        auto_increment: counter,
        width: region.map(|r| r.width).unwrap_or(0),
        height: region.map(|r| r.height).unwrap_or(0),
        ..Default::default()
    };
    let ext = match format {
        RecordingFormat::Mp4 => "mp4",
        RecordingFormat::Webm => "webm",
        RecordingFormat::Gif => "gif",
    };
    let base = NameParser::parse(&settings.file_name_pattern, &ctx, false);
    let out_path = PathBuf::from(&settings.recordings_dir).join(format!("{base}.{ext}"));

    let fps = if format == RecordingFormat::Gif {
        settings.gif_fps
    } else {
        settings.recording_fps
    };

    let opts = RecordingOptions {
        format,
        region,
        fps,
        codec: settings.recording_codec.clone(),
        audio_device: settings.recording_audio_device.clone(),
        include_cursor: true,
        output_path: out_path.clone(),
    };

    let session = RecordingSession::start(ffmpeg, opts).map_err(|e| e.to_string())?;
    let status = RecordingStatus {
        is_recording: true,
        elapsed_ms: 0,
        format: Some(format),
        output_path: Some(out_path.to_string_lossy().to_string()),
    };
    *guard = Some(session);
    let _ = app.emit("recording-status", &status);
    Ok(status)
}

#[tauri::command]
pub fn start_recording(
    app: AppHandle,
    state: State<'_, AppState>,
    format: RecordingFormat,
    region: Option<Rect>,
) -> Result<RecordingStatus, String> {
    start_recording_internal(&app, &state, format, region)
}

#[tauri::command]
pub async fn stop_recording(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<HistoryItem, String> {
    let session = {
        let mut guard = state
            .active_recording
            .lock()
            .map_err(|_| "Recording lock poisoned".to_string())?;
        guard.take()
    }
    .ok_or_else(|| "No active recording session".to_string())?;

    let format = session.format();
    let out_path = tokio::task::spawn_blocking(move || session.stop())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    let size = std::fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    let file_name = out_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("recording")
        .to_string();

    let mut item = HistoryItem {
        id: 0,
        file_name,
        file_path: out_path.to_string_lossy().to_string(),
        created_at: chrono::Utc::now(),
        media_type: if format == RecordingFormat::Gif {
            "gif".into()
        } else {
            "video".into()
        },
        capture_mode: match format {
            RecordingFormat::Gif => "record_gif".into(),
            RecordingFormat::Webm => "record_webm".into(),
            RecordingFormat::Mp4 => "record_mp4".into(),
        },
        width: 0,
        height: 0,
        file_size_bytes: size,
        window_title: None,
        process_name: None,
        ocr_text: None,
        host: None,
        url: None,
        thumbnail_url: None,
        deletion_url: None,
        favorite: false,
        tags: Vec::new(),
    };
    item.id = state
        .history_store
        .insert(&item)
        .map_err(|e| e.to_string())?;

    let status = RecordingStatus {
        is_recording: false,
        elapsed_ms: 0,
        format: None,
        output_path: None,
    };
    let _ = app.emit("recording-status", &status);
    let _ = app.emit("recording-completed", &item);
    Ok(item)
}

#[tauri::command]
pub fn get_recording_status(state: State<'_, AppState>) -> RecordingStatus {
    let Ok(guard) = state.active_recording.lock() else {
        return RecordingStatus {
            is_recording: false,
            elapsed_ms: 0,
            format: None,
            output_path: None,
        };
    };
    match guard.as_ref() {
        Some(session) => RecordingStatus {
            is_recording: true,
            elapsed_ms: session.elapsed_ms(),
            format: Some(session.format()),
            output_path: Some(session.output_path().to_string_lossy().to_string()),
        },
        None => RecordingStatus {
            is_recording: false,
            elapsed_ms: 0,
            format: None,
            output_path: None,
        },
    }
}

#[tauri::command]
pub fn reload_shortcuts(app: AppHandle) {
    register_configured_shortcuts(&app);
}

#[tauri::command]
pub fn get_runtime_metrics(state: State<'_, AppState>) -> RuntimeMetricsDto {
    let (working_set_mb, private_bytes_mb) = measure_process_memory_mb();
    let history_db_bytes = std::fs::metadata(&state.paths.history_db)
        .map(|m| m.len())
        .unwrap_or(0);
    RuntimeMetricsDto {
        working_set_mb,
        private_bytes_mb,
        uptime_secs: state.started_at.elapsed().as_secs(),
        config_dir: state.paths.config_dir.to_string_lossy().to_string(),
        data_dir: state.paths.data_dir.to_string_lossy().to_string(),
        history_db_bytes,
    }
}

#[cfg(windows)]
fn measure_process_memory_mb() -> (f64, f64) {
    use std::mem::{size_of, zeroed};
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        pmc.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        if GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut pmc as *mut PROCESS_MEMORY_COUNTERS_EX as *mut _,
            pmc.cb,
        )
        .is_ok()
        {
            let ws = pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
            let priv_b = pmc.PrivateUsage as f64 / (1024.0 * 1024.0);
            return ((ws * 10.0).round() / 10.0, (priv_b * 10.0).round() / 10.0);
        }
    }
    (0.0, 0.0)
}

#[cfg(not(windows))]
fn measure_process_memory_mb() -> (f64, f64) {
    (0.0, 0.0)
}
