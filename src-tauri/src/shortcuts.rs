use crate::state::AppState;
use rustcapture_core::HotkeyAction;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tracing::warn;

pub fn register_configured_shortcuts(app: &AppHandle) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let state = app.state::<AppState>();
    let settings = state.settings_store.get();

    for binding in settings
        .hotkeys
        .into_iter()
        .filter(|h| h.enabled && !h.accelerator.trim().is_empty())
    {
        let action = binding.action;
        let accel = binding.accelerator.clone();
        let res = gs.on_shortcut(accel.as_str(), move |app_handle, _shortcut, event| {
            if event.state == ShortcutState::Pressed {
                let event_name = match action {
                    HotkeyAction::CaptureRegion => "capture_region",
                    HotkeyAction::CaptureFullscreen => "capture_fullscreen",
                    HotkeyAction::CaptureActiveWindow => "capture_active_window",
                    HotkeyAction::CaptureScrolling => "capture_scrolling",
                    HotkeyAction::CaptureOcr => "capture_ocr",
                    HotkeyAction::RecordScreen => "toggle_record_mp4",
                    HotkeyAction::RecordGif => "toggle_record_gif",
                    HotkeyAction::OpenMainWindow => {
                        if let Some(win) = app_handle.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                        return;
                    }
                };
                let _ = app_handle.emit("tray-action", event_name);
            }
        });
        if let Err(e) = res {
            warn!(
                "Failed to register global shortcut '{}': {}",
                binding.accelerator, e
            );
        }
    }
}
