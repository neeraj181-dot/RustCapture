use rustcapture_core::{AppSettings, CaptureError, Result};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

pub struct SettingsStore {
    path: PathBuf,
    inner: RwLock<AppSettings>,
}

impl SettingsStore {
    pub fn load_or_default(path: &Path) -> Result<Self> {
        let settings = if path.exists() {
            let raw = std::fs::read_to_string(path)?;
            serde_json::from_str::<AppSettings>(&raw).unwrap_or_default()
        } else {
            let def = AppSettings::default();
            let json = serde_json::to_string_pretty(&def)
                .map_err(|e| CaptureError::StorageError(e.to_string()))?;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(path, json)?;
            def
        };

        Ok(Self {
            path: path.to_path_buf(),
            inner: RwLock::new(settings),
        })
    }

    pub fn get(&self) -> AppSettings {
        self.inner.read().map(|g| g.clone()).unwrap_or_default()
    }

    pub fn save(&self, settings: AppSettings) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(&settings)
            .map_err(|e| CaptureError::StorageError(e.to_string()))?;
        let tmp_path = self.path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json)?;
        std::fs::rename(&tmp_path, &self.path)?;

        let mut guard = self
            .inner
            .write()
            .map_err(|_| CaptureError::StorageError("Settings lock poisoned".into()))?;
        *guard = settings;
        Ok(())
    }

    pub fn increment_counter(&self) -> Result<u64> {
        let mut current = self.get();
        let val = current.auto_increment_counter;
        current.auto_increment_counter = current.auto_increment_counter.saturating_add(1);
        self.save(current)?;
        Ok(val)
    }
}
