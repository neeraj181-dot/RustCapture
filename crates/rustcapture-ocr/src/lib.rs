use image::DynamicImage;
use rustcapture_core::{CaptureError, Rect, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrLine {
    pub text: String,
    pub bounds: Option<Rect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrResult {
    pub text: String,
    pub language: String,
    pub lines: Vec<OcrLine>,
}

pub fn available_languages() -> Vec<String> {
    #[cfg(windows)]
    {
        windows_ocr::available_languages()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn recognize_image(img: &DynamicImage, language_tag: Option<&str>) -> Result<OcrResult> {
    #[cfg(windows)]
    {
        windows_ocr::recognize(img, language_tag)
    }
    #[cfg(not(windows))]
    {
        let _ = (img, language_tag);
        Err(CaptureError::Unsupported(
            "Offline OCR currently uses Windows.Media.Ocr; cross-platform OCR backends are planned.".into(),
        ))
    }
}

#[cfg(windows)]
mod windows_ocr {
    use super::*;
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;

    pub fn available_languages() -> Vec<String> {
        let Ok(langs) = OcrEngine::AvailableRecognizerLanguages() else {
            return Vec::new();
        };
        let count = langs.Size().unwrap_or(0);
        let mut out = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(lang) = langs.GetAt(i) {
                if let Ok(tag) = lang.LanguageTag() {
                    out.push(tag.to_string());
                }
            }
        }
        out
    }

    pub fn recognize(img: &DynamicImage, language_tag: Option<&str>) -> Result<OcrResult> {
        // Pad small images slightly like ShareX's OCRHelper (improves accuracy on tight crops)
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return Err(CaptureError::OcrError(
                "Cannot run OCR on empty image".into(),
            ));
        }

        let engine = if let Some(tag) = language_tag.filter(|t| !t.trim().is_empty()) {
            let htag = HSTRING::from(tag);
            let lang = Language::CreateLanguage(&htag).map_err(|e| {
                CaptureError::OcrError(format!("Invalid OCR language '{tag}': {e}"))
            })?;
            OcrEngine::TryCreateFromLanguage(&lang).map_err(|e| {
                CaptureError::OcrError(format!("OCR language '{tag}' is not installed: {e}"))
            })?
        } else {
            OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
                CaptureError::OcrError(format!(
                    "Windows OCR unavailable (no profile OCR language installed): {e}"
                ))
            })?
        };

        let detected_lang = engine
            .RecognizerLanguage()
            .and_then(|l| l.LanguageTag())
            .map(|t| t.to_string())
            .unwrap_or_else(|_| "auto".to_string());

        let writer = DataWriter::new()
            .map_err(|e| CaptureError::OcrError(format!("DataWriter init failed: {e}")))?;
        writer
            .WriteBytes(rgba.as_raw())
            .map_err(|e| CaptureError::OcrError(format!("DataWriter write failed: {e}")))?;
        let buffer = writer
            .DetachBuffer()
            .map_err(|e| CaptureError::OcrError(format!("DataWriter detach failed: {e}")))?;

        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Rgba8,
            w as i32,
            h as i32,
        )
        .map_err(|e| CaptureError::OcrError(format!("SoftwareBitmap creation failed: {e}")))?;

        let async_op = engine
            .RecognizeAsync(&bitmap)
            .map_err(|e| CaptureError::OcrError(format!("RecognizeAsync failed: {e}")))?;
        let ocr_result = async_op
            .get()
            .map_err(|e| CaptureError::OcrError(format!("OCR execution failed: {e}")))?;

        let full_text = ocr_result.Text().map(|s| s.to_string()).unwrap_or_default();

        let mut lines = Vec::new();
        if let Ok(line_list) = ocr_result.Lines() {
            let count = line_list.Size().unwrap_or(0);
            for i in 0..count {
                if let Ok(line) = line_list.GetAt(i) {
                    let line_text = line.Text().map(|s| s.to_string()).unwrap_or_default();
                    let bounds = compute_line_bounds(&line);
                    lines.push(OcrLine {
                        text: line_text,
                        bounds,
                    });
                }
            }
        }

        let normalized = if lines.is_empty() {
            full_text
        } else {
            lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        };

        Ok(OcrResult {
            text: normalized,
            language: detected_lang,
            lines,
        })
    }

    fn compute_line_bounds(line: &windows::Media::Ocr::OcrLine) -> Option<Rect> {
        let words = line.Words().ok()?;
        let count = words.Size().ok()?;
        if count == 0 {
            return None;
        }
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        for i in 0..count {
            if let Ok(w) = words.GetAt(i) {
                if let Ok(r) = w.BoundingRect() {
                    min_x = min_x.min(r.X);
                    min_y = min_y.min(r.Y);
                    max_x = max_x.max(r.X + r.Width);
                    max_y = max_y.max(r.Y + r.Height);
                }
            }
        }
        if min_x < max_x && min_y < max_y {
            Some(Rect::new(
                min_x.floor() as i32,
                min_y.floor() as i32,
                (max_x - min_x).ceil() as u32,
                (max_y - min_y).ceil() as u32,
            ))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_available_languages_without_panic() {
        let langs = available_languages();
        // Should return a valid Vec (possibly empty on headless Server Core without language packs)
        let _ = langs.len();
    }
}
