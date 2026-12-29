use rustcapture_capture::CaptureFrame;
use rustcapture_core::{AfterCaptureStep, AppSettings, OutputImageFormat, Rect};
use rustcapture_image::{apply_annotations, crop_image, resize_image, AnnotationOp};
use rustcapture_storage::{AppPaths, HistoryStore, SettingsStore};
use rustcapture_workflows::{process_captured_frame, save_edited_image};
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::test]
async fn end_to_end_capture_workflow_image_edit_and_history() {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("rustcapture_e2e_{nanos}"));
    let paths = AppPaths::from_roots(&root.join("cfg"), &root.join("data")).unwrap();
    let settings_store = SettingsStore::load_or_default(&paths.settings_file).unwrap();

    let cfg = AppSettings {
        screenshots_dir: root.join("shots").to_string_lossy().to_string(),
        file_name_pattern: "Test_%widthx%height_%i".to_string(),
        subfolder_pattern: "batch".to_string(),
        image_format: OutputImageFormat::Png,
        ..Default::default()
    };
    settings_store.save(cfg.clone()).unwrap();

    let history_store = HistoryStore::open(&paths.history_db).unwrap();

    // Synthetic 64x48 RGBA capture frame
    let mut rgba = vec![0u8; 64 * 48 * 4];
    for px in rgba.as_chunks_mut::<4>().0 {
        px.copy_from_slice(&[30, 120, 210, 255]);
    }
    let frame = CaptureFrame {
        width: 64,
        height: 48,
        rgba,
        bounds: Rect::new(0, 0, 64, 48),
        window_title: Some("IntegrationTest".into()),
        process_name: Some("test.exe".into()),
    };

    let outcome = process_captured_frame(
        frame,
        "region",
        Some(vec![AfterCaptureStep::SaveToFile]),
        &settings_store,
        &history_store,
        &[],
    )
    .await
    .unwrap();

    assert!(std::path::Path::new(&outcome.history_item.file_path).exists());
    assert_eq!(outcome.history_item.width, 64);
    assert_eq!(outcome.history_item.height, 48);

    // Apply annotations + crop + resize + save
    let opened = image::open(&outcome.history_item.file_path).unwrap();
    let annotated = apply_annotations(
        &opened,
        &[
            AnnotationOp::Pixelate {
                rect: Rect::new(4, 4, 16, 16),
                block_size: 4,
            },
            AnnotationOp::Arrow {
                x1: 5.0,
                y1: 5.0,
                x2: 50.0,
                y2: 40.0,
                color: [232, 106, 51, 255],
                stroke_width: 3.0,
            },
        ],
    );
    let cropped = crop_image(&annotated, Rect::new(0, 0, 40, 30)).unwrap();
    let resized = resize_image(&cropped, 20, 15, false).unwrap();
    let edited_path = root.join("edited.png");
    let written = save_edited_image(&resized, &edited_path, &cfg).unwrap();
    assert!(written > 0);

    let reloaded = image::open(&edited_path).unwrap();
    assert_eq!(reloaded.width(), 20);
    assert_eq!(reloaded.height(), 15);

    let listed = history_store.list(Some("IntegrationTest"), 10, 0).unwrap();
    assert_eq!(listed.len(), 1);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "Requires an interactive desktop session; run with --ignored --nocapture"]
fn live_windows_capture_encode_ocr_benchmark() {
    use rustcapture_capture::{default_backend, CaptureBackend};
    use rustcapture_image::encode_image;
    use rustcapture_ocr::recognize_image;
    use std::time::Instant;

    let backend: Box<dyn CaptureBackend> = default_backend().expect("capture backend");
    let monitors = backend.monitors().expect("monitors");
    println!("Monitors detected: {}", monitors.len());

    let t0 = Instant::now();
    let frame = backend
        .capture_fullscreen(false)
        .expect("fullscreen capture");
    let capture_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Fullscreen capture: {}x{} ({:.2} ms)",
        frame.width, frame.height, capture_ms
    );

    let dyn_img = frame.to_dynamic_image().expect("dynamic image");
    let t1 = Instant::now();
    let png = encode_image(&dyn_img, OutputImageFormat::Png, 92).expect("png encode");
    let png_ms = t1.elapsed().as_secs_f64() * 1000.0;
    println!("PNG encode: {} bytes ({:.2} ms)", png.len(), png_ms);

    let t2 = Instant::now();
    let jpg = encode_image(&dyn_img, OutputImageFormat::Jpeg, 92).expect("jpeg encode");
    let jpg_ms = t2.elapsed().as_secs_f64() * 1000.0;
    println!("JPEG encode: {} bytes ({:.2} ms)", jpg.len(), jpg_ms);

    let t3 = Instant::now();
    match recognize_image(&dyn_img, None) {
        Ok(ocr) => {
            let ocr_ms = t3.elapsed().as_secs_f64() * 1000.0;
            println!(
                "Windows OCR [{}]: {} lines, {} chars ({:.2} ms)",
                ocr.language,
                ocr.lines.len(),
                ocr.text.len(),
                ocr_ms
            );
        }
        Err(e) => println!("Windows OCR skipped/unavailable: {e}"),
    }
}
