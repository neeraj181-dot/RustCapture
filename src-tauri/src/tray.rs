use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let capture_region =
        MenuItem::with_id(app, "capture_region", "Capture Region", true, None::<&str>)?;
    let capture_fullscreen = MenuItem::with_id(
        app,
        "capture_fullscreen",
        "Capture Fullscreen",
        true,
        None::<&str>,
    )?;
    let capture_window = MenuItem::with_id(
        app,
        "capture_window",
        "Capture Active Window",
        true,
        None::<&str>,
    )?;
    let capture_ocr = MenuItem::with_id(app, "capture_ocr", "OCR Capture", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let show_app = MenuItem::with_id(app, "show_app", "Open RustCapture", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &capture_region,
            &capture_fullscreen,
            &capture_window,
            &capture_ocr,
            &sep,
            &show_app,
            &quit,
        ],
    )?;

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    TrayIconBuilder::with_id("rustcapture-tray")
        .icon(icon)
        .tooltip("RustCapture — Precision Screen Capture")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "capture_region" => {
                let _ = app.emit("tray-action", "capture_region");
            }
            "capture_fullscreen" => {
                let _ = app.emit("tray-action", "capture_fullscreen");
            }
            "capture_window" => {
                let _ = app.emit("tray-action", "capture_active_window");
            }
            "capture_ocr" => {
                let _ = app.emit("tray-action", "capture_ocr");
            }
            "show_app" => show_main_window(app),
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}
