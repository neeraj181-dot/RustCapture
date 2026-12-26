pub mod commands;
pub mod shortcuts;
pub mod state;
pub mod tray;

use rustcapture_storage::{AppPaths, HistoryStore, SettingsStore};
use rustcapture_uploaders::UploaderStore;
use state::AppState;
use std::sync::Arc;
use tauri::Manager;
use tracing_appender::rolling;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

pub fn run() {
    let paths = AppPaths::discover().expect("Failed to initialize RustCapture paths");
    init_logging(&paths.logs_dir);

    let settings_store = Arc::new(
        SettingsStore::load_or_default(&paths.settings_file)
            .expect("Failed to load RustCapture settings"),
    );
    let history_store =
        Arc::new(HistoryStore::open(&paths.history_db).expect("Failed to open history database"));
    let uploader_store = Arc::new(UploaderStore::new(paths.uploaders_file.clone()));

    let app_state = AppState::new(paths, settings_store, history_store, uploader_store);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(|app| {
            tray::setup_tray(app.handle())?;
            shortcuts::register_configured_shortcuts(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let state = window.state::<AppState>();
                    if state.settings_store.get().minimize_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::preview_name_pattern,
            commands::get_history,
            commands::toggle_history_favorite,
            commands::delete_history_item,
            commands::read_image_data_url,
            commands::copy_history_image,
            commands::copy_text,
            commands::reveal_in_explorer,
            commands::capture_fullscreen,
            commands::capture_active_monitor,
            commands::capture_active_window,
            commands::list_open_windows,
            commands::capture_specific_window,
            commands::start_region_overlay,
            commands::get_overlay_snapshot,
            commands::complete_region_overlay,
            commands::cancel_region_overlay,
            commands::capture_scrolling,
            commands::run_ocr_on_history,
            commands::list_ocr_languages,
            commands::apply_editor_operations,
            commands::save_edited_canvas_png,
            commands::list_uploaders,
            commands::save_uploaders,
            commands::import_sxcu_json,
            commands::upload_history_item,
            commands::find_ffmpeg_status,
            commands::list_audio_devices,
            commands::start_recording,
            commands::stop_recording,
            commands::get_recording_status,
            commands::reload_shortcuts,
            commands::get_runtime_metrics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running RustCapture");
}

fn init_logging(logs_dir: &std::path::Path) {
    let file_appender = rolling::daily(logs_dir, "rustcapture.log");
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(file_appender)
                .with_ansi(false),
        )
        .try_init();
}
