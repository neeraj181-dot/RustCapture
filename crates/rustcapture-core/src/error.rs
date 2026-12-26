use thiserror::Error;

#[derive(Debug, Error)]
pub enum CaptureError {
    #[error("Platform capture failed: {0}")]
    CaptureFailed(String),

    #[error("Unsupported on this platform: {0}")]
    Unsupported(String),

    #[error("Image processing error: {0}")]
    ImageError(String),

    #[error("OCR failed: {0}")]
    OcrError(String),

    #[error("Recording failed: {0}")]
    RecordingError(String),

    #[error("Storage error: {0}")]
    StorageError(String),

    #[error("Upload failed: {0}")]
    UploadError(String),

    #[error("Shortcut registration failed: {0}")]
    ShortcutError(String),

    #[error("Clipboard error: {0}")]
    ClipboardError(String),

    #[error("Invalid configuration: {0}")]
    ConfigError(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, CaptureError>;
