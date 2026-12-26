use rustcapture_core::{CaptureError, Result};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub settings_file: PathBuf,
    pub history_db: PathBuf,
    pub uploaders_file: PathBuf,
    pub logs_dir: PathBuf,
}

impl AppPaths {
    pub fn discover() -> Result<Self> {
        let base_config = dirs::config_dir()
            .ok_or_else(|| CaptureError::StorageError("Cannot resolve config directory".into()))?
            .join("RustCapture");
        let base_data = dirs::data_local_dir()
            .ok_or_else(|| {
                CaptureError::StorageError("Cannot resolve local data directory".into())
            })?
            .join("RustCapture");

        Self::from_roots(&base_config, &base_data)
    }

    pub fn from_roots(config_dir: &Path, data_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(config_dir)?;
        std::fs::create_dir_all(data_dir)?;
        let logs_dir = data_dir.join("logs");
        std::fs::create_dir_all(&logs_dir)?;

        Ok(Self {
            config_dir: config_dir.to_path_buf(),
            data_dir: data_dir.to_path_buf(),
            settings_file: config_dir.join("settings.json"),
            history_db: data_dir.join("history.db"),
            uploaders_file: config_dir.join("uploaders.json"),
            logs_dir,
        })
    }
}
