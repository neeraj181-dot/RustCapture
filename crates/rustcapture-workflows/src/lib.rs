use chrono::Utc;
use image::DynamicImage;
use rustcapture_capture::clipboard::{copy_image_to_clipboard, copy_text_to_clipboard};
use rustcapture_capture::CaptureFrame;
use rustcapture_core::{
    AfterCaptureStep, AppSettings, HistoryItem, NameParser, NameParserContext, Result,
};
use rustcapture_image::encode_image;
use rustcapture_ocr::recognize_image;
use rustcapture_storage::{HistoryStore, SettingsStore};
use rustcapture_uploaders::{upload_bytes, UploaderProfile};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowOutcome {
    pub history_item: HistoryItem,
    pub copied_image: bool,
    pub ocr_text: Option<String>,
    pub upload_url: Option<String>,
    pub open_in_editor: bool,
    pub warnings: Vec<String>,
}

pub async fn process_captured_frame(
    frame: CaptureFrame,
    capture_mode: &str,
    steps_override: Option<Vec<AfterCaptureStep>>,
    settings_store: &SettingsStore,
    history_store: &HistoryStore,
    uploaders: &[UploaderProfile],
) -> Result<WorkflowOutcome> {
    let settings = settings_store.get();
    let img = frame.to_dynamic_image()?;

    let steps = steps_override.unwrap_or_else(|| default_steps_from_settings(&settings));
    let open_in_editor = steps.contains(&AfterCaptureStep::Annotate);

    let mut warnings = Vec::new();
    let mut copied_image = false;
    let mut ocr_text: Option<String> = None;
    let mut upload_url: Option<String> = None;
    let mut host: Option<String> = None;
    let mut deletion_url: Option<String> = None;
    let mut thumbnail_url: Option<String> = None;

    let counter = settings_store
        .increment_counter()
        .unwrap_or(settings.auto_increment_counter);
    let ctx = NameParserContext {
        window_title: frame.window_title.clone(),
        process_name: frame.process_name.clone(),
        width: frame.width,
        height: frame.height,
        auto_increment: counter,
        timestamp: None,
        max_title_length: 48,
    };

    let ext = settings.image_format.extension();
    let base_name = NameParser::parse(&settings.file_name_pattern, &ctx, false);
    let file_name = format!("{base_name}.{ext}");

    let encoded_bytes = encode_image(&img, settings.image_format, settings.jpeg_quality)?;
    let file_size_bytes = encoded_bytes.len() as u64;

    // Always resolve a target path (save to file if enabled, or cache in screenshots/history dir so editor & history work)
    let target_path = if steps.contains(&AfterCaptureStep::SaveToFile) {
        let path = resolve_output_path(&settings, &ctx, &file_name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, &encoded_bytes)?;
        path
    } else {
        PathBuf::new()
    };

    if steps.contains(&AfterCaptureStep::CopyToClipboard) {
        if let Err(e) = copy_image_to_clipboard(&img) {
            warnings.push(format!("Clipboard copy failed: {e}"));
        } else {
            copied_image = true;
        }
    }

    if steps.contains(&AfterCaptureStep::RunOcr) {
        match recognize_image(&img, settings.ocr_language.as_deref()) {
            Ok(res) => {
                if !res.text.trim().is_empty() {
                    if !steps.contains(&AfterCaptureStep::CopyToClipboard) {
                        let _ = copy_text_to_clipboard(&res.text);
                    }
                    ocr_text = Some(res.text);
                } else {
                    warnings.push("OCR completed with no text detected".into());
                }
            }
            Err(e) => warnings.push(format!("OCR failed: {e}")),
        }
    }

    if steps.contains(&AfterCaptureStep::Upload) {
        if let Some(uploader_id) = settings.active_uploader_id.as_deref() {
            if let Some(profile) = uploaders.iter().find(|u| u.id == uploader_id) {
                match upload_bytes(profile, &file_name, &encoded_bytes).await {
                    Ok(out) => {
                        host = Some(out.host);
                        upload_url = Some(out.url.clone());
                        thumbnail_url = out.thumbnail_url;
                        deletion_url = out.deletion_url;
                        if settings.auto_copy_upload_url {
                            let _ = copy_text_to_clipboard(&out.url);
                        }
                    }
                    Err(e) => warnings.push(format!("Upload failed: {e}")),
                }
            } else {
                warnings.push("Configured uploader profile was not found".into());
            }
        } else {
            warnings.push("Upload requested but no active uploader is selected".into());
        }
    }

    let mut item = HistoryItem {
        id: 0,
        file_name,
        file_path: target_path.to_string_lossy().to_string(),
        created_at: Utc::now(),
        media_type: "image".into(),
        capture_mode: capture_mode.to_string(),
        width: frame.width,
        height: frame.height,
        file_size_bytes,
        window_title: frame.window_title,
        process_name: frame.process_name,
        ocr_text: ocr_text.clone(),
        host,
        url: upload_url.clone(),
        thumbnail_url,
        deletion_url,
        favorite: false,
        tags: Vec::new(),
    };

    item.id = history_store.insert(&item)?;

    Ok(WorkflowOutcome {
        history_item: item,
        copied_image,
        ocr_text,
        upload_url,
        open_in_editor,
        warnings,
    })
}

pub fn save_edited_image(
    img: &DynamicImage,
    dest_path: &Path,
    settings: &AppSettings,
) -> Result<u64> {
    let bytes = encode_image(img, settings.image_format, settings.jpeg_quality)?;
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(dest_path, &bytes)?;
    Ok(bytes.len() as u64)
}

fn default_steps_from_settings(settings: &AppSettings) -> Vec<AfterCaptureStep> {
    if let Some(wf) = settings
        .workflows
        .iter()
        .find(|w| w.id == settings.active_workflow_id)
    {
        return wf.steps.clone();
    }
    let mut steps = Vec::new();
    if settings.open_editor_after_capture {
        steps.push(AfterCaptureStep::Annotate);
    }
    if settings.auto_copy_to_clipboard {
        steps.push(AfterCaptureStep::CopyToClipboard);
    }
    if settings.auto_save_to_file {
        steps.push(AfterCaptureStep::SaveToFile);
    }
    if settings.auto_run_ocr_on_capture {
        steps.push(AfterCaptureStep::RunOcr);
    }
    if settings.auto_upload_after_capture {
        steps.push(AfterCaptureStep::Upload);
    }
    steps
}

fn resolve_output_path(
    settings: &AppSettings,
    ctx: &NameParserContext,
    file_name: &str,
) -> PathBuf {
    let mut dir = PathBuf::from(&settings.screenshots_dir);
    let sub = NameParser::parse(&settings.subfolder_pattern, ctx, true);
    if !sub.trim().is_empty() {
        for part in sub.split(['/', '\\']).filter(|p| !p.is_empty()) {
            dir.push(part);
        }
    }
    let mut candidate = dir.join(file_name);
    if candidate.exists() {
        let stem = candidate
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("capture")
            .to_string();
        let ext = candidate
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png")
            .to_string();
        for idx in 1..1000 {
            let alt = dir.join(format!("{stem}_{idx}.{ext}"));
            if !alt.exists() {
                candidate = alt;
                break;
            }
        }
    }
    candidate
}
