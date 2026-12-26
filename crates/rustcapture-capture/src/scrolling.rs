/*
 * Scrolling capture stitcher inspired by ShareX's ScrollingCaptureManager
 * (Copyright (c) 2007-2026 ShareX Team, GPL-3.0).
 */

use image::RgbaImage;
use rustcapture_core::{CaptureError, Rect, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScrollMethod {
    MouseWheel,
    DownArrow,
    PageDown,
    ScrollMessage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrollingCaptureOptions {
    pub scroll_method: ScrollMethod,
    pub scroll_amount: i32,
    pub start_delay_ms: u64,
    pub scroll_delay_ms: u64,
    pub max_frames: usize,
    pub auto_scroll_top: bool,
    pub ignore_side_margin: u32,
    pub auto_ignore_bottom_edge: bool,
}

impl Default for ScrollingCaptureOptions {
    fn default() -> Self {
        Self {
            scroll_method: ScrollMethod::MouseWheel,
            scroll_amount: 3,
            start_delay_ms: 250,
            scroll_delay_ms: 320,
            max_frames: 24,
            auto_scroll_top: true,
            ignore_side_margin: 24,
            auto_ignore_bottom_edge: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrollingStitchReport {
    pub frames_captured: usize,
    pub frames_stitched: usize,
    pub final_width: u32,
    pub final_height: u32,
    pub partial: bool,
}

/// Checks whether two RGBA images are pixel-identical.
pub fn images_identical(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.dimensions() == b.dimensions() && a.as_raw() == b.as_raw()
}

/// Compares row `ay` of `a` and row `by` of `b`, skipping `side_margin` pixels on left and right
/// (to ignore scrollbars or window borders).
fn rows_match(a: &RgbaImage, ay: u32, b: &RgbaImage, by: u32, side_margin: u32) -> bool {
    let w = a.width().min(b.width());
    if w == 0 {
        return false;
    }
    let margin = if w > side_margin * 2 + 16 {
        side_margin
    } else {
        0
    };
    let x_start = margin as usize * 4;
    let x_end = (w - margin) as usize * 4;

    let a_stride = a.width() as usize * 4;
    let b_stride = b.width() as usize * 4;
    let a_row = &a.as_raw()[ay as usize * a_stride + x_start..ay as usize * a_stride + x_end];
    let b_row = &b.as_raw()[by as usize * b_stride + x_start..by as usize * b_stride + x_end];
    a_row == b_row
}

/// Detects how many bottom rows stay fixed (e.g. a status bar) between two scrolled frames.
fn detect_fixed_bottom_rows(prev: &RgbaImage, curr: &RgbaImage, side_margin: u32) -> u32 {
    let max_check = (prev.height().min(curr.height()) / 4).min(120);
    let mut fixed = 0;
    while fixed < max_check {
        let py = prev.height() - 1 - fixed;
        let cy = curr.height() - 1 - fixed;
        if rows_match(prev, py, curr, cy, side_margin) {
            fixed += 1;
        } else {
            break;
        }
    }
    fixed
}

/// Stitches a vertical sequence of overlapping screenshot frames into one tall image.
pub fn stitch_frames(
    frames: &[RgbaImage],
    options: &ScrollingCaptureOptions,
) -> Result<(RgbaImage, ScrollingStitchReport)> {
    if frames.is_empty() {
        return Err(CaptureError::CaptureFailed(
            "No frames captured for scrolling stitch".into(),
        ));
    }
    if frames.len() == 1 {
        let first = frames[0].clone();
        let report = ScrollingStitchReport {
            frames_captured: 1,
            frames_stitched: 1,
            final_width: first.width(),
            final_height: first.height(),
            partial: false,
        };
        return Ok((first, report));
    }

    let mut acc = frames[0].clone();
    let mut stitched_count = 1usize;
    let mut partial = false;

    for frame in &frames[1..] {
        if frame.width() != acc.width() {
            partial = true;
            break;
        }

        let ignore_bottom = if options.auto_ignore_bottom_edge {
            detect_fixed_bottom_rows(&acc, frame, options.ignore_side_margin)
        } else {
            0
        };

        let acc_compare_bottom = acc.height().saturating_sub(1 + ignore_bottom);
        let search_limit = frame.height().saturating_sub(ignore_bottom);

        // Find the largest overlap k (>= 6 rows) where the last k rows of `acc` (above fixed footer)
        // match `k` rows ending at row `match_end` in `frame`.
        let mut best_overlap = 0u32;
        let mut best_frame_end = 0u32;

        for candidate_end in (1..search_limit).rev() {
            if !rows_match(
                &acc,
                acc_compare_bottom,
                frame,
                candidate_end,
                options.ignore_side_margin,
            ) {
                continue;
            }
            let mut k = 1u32;
            let max_k = (acc_compare_bottom + 1)
                .min(candidate_end + 1)
                .min(frame.height() / 2 + 32);
            while k < max_k
                && rows_match(
                    &acc,
                    acc_compare_bottom - k,
                    frame,
                    candidate_end - k,
                    options.ignore_side_margin,
                )
            {
                k += 1;
            }
            if k > best_overlap {
                best_overlap = k;
                best_frame_end = candidate_end;
            }
            if best_overlap >= 24 {
                break;
            }
        }

        if best_overlap < 4 {
            partial = true;
            break;
        }

        let append_start = best_frame_end + 1;
        if append_start >= frame.height() {
            continue;
        }
        let append_rows = frame.height() - append_start;
        let keep_acc_rows = acc.height() - ignore_bottom;
        let new_height = keep_acc_rows + append_rows;

        let mut next = RgbaImage::new(acc.width(), new_height);
        let row_bytes = acc.width() as usize * 4;
        next.as_mut()[..keep_acc_rows as usize * row_bytes]
            .copy_from_slice(&acc.as_raw()[..keep_acc_rows as usize * row_bytes]);
        next.as_mut()[keep_acc_rows as usize * row_bytes..]
            .copy_from_slice(&frame.as_raw()[append_start as usize * row_bytes..]);

        acc = next;
        stitched_count += 1;
    }

    let report = ScrollingStitchReport {
        frames_captured: frames.len(),
        frames_stitched: stitched_count,
        final_width: acc.width(),
        final_height: acc.height(),
        partial,
    };

    Ok((acc, report))
}

#[cfg(windows)]
pub fn capture_scrolling_window(
    window_handle: Option<isize>,
    region: Option<Rect>,
    options: &ScrollingCaptureOptions,
) -> Result<(crate::CaptureFrame, ScrollingStitchReport)> {
    use crate::windows_backend::{send_scroll_step, WindowsCaptureBackend};
    use crate::CaptureBackend;
    use std::thread;
    use std::time::Duration;

    let backend = WindowsCaptureBackend::new();
    let target_rect = if let Some(r) = region {
        r
    } else if let Some(hwnd) = window_handle {
        backend.focus_and_bounds(hwnd)?
    } else {
        let win = backend.active_window()?;
        backend.focus_and_bounds(win.handle)?
    };

    if let Some(hwnd) = window_handle {
        let _ = backend.focus_and_bounds(hwnd);
    }

    thread::sleep(Duration::from_millis(options.start_delay_ms));

    if options.auto_scroll_top {
        send_scroll_step(window_handle, ScrollMethod::DownArrow, 0, true);
        thread::sleep(Duration::from_millis(120));
    }

    let mut frames: Vec<RgbaImage> = Vec::new();
    let max_frames = options.max_frames.clamp(2, 60);

    for _ in 0..max_frames {
        let frame = backend.capture_rect(target_rect, false)?;
        let img = frame.to_rgba_image()?;
        if let Some(prev) = frames.last() {
            if images_identical(prev, &img) {
                break;
            }
        }
        frames.push(img);

        send_scroll_step(
            window_handle,
            options.scroll_method,
            options.scroll_amount,
            false,
        );
        thread::sleep(Duration::from_millis(options.scroll_delay_ms));
    }

    let (stitched, report) = stitch_frames(&frames, options)?;
    let (w, h) = stitched.dimensions();
    let out = crate::CaptureFrame {
        width: w,
        height: h,
        rgba: stitched.into_raw(),
        bounds: Rect::new(target_rect.x, target_rect.y, w, h),
        window_title: None,
        process_name: None,
    };
    Ok((out, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn make_patterned_strip(width: u32, height: u32) -> RgbaImage {
        let mut img = RgbaImage::new(width, height);
        for y in 0..height {
            for x in 0..width {
                let r = ((y * 17 + x * 3) % 251) as u8;
                let g = ((y * 31 + x * 7) % 241) as u8;
                let b = ((y * 11 + x * 5) % 233) as u8;
                img.put_pixel(x, y, Rgba([r, g, b, 255]));
            }
        }
        img
    }

    #[test]
    fn stitches_overlapping_frames_into_exact_tall_image() {
        let full = make_patterned_strip(120, 260);
        let f1 = image::imageops::crop_imm(&full, 0, 0, 120, 100).to_image();
        let f2 = image::imageops::crop_imm(&full, 0, 70, 120, 100).to_image();
        let f3 = image::imageops::crop_imm(&full, 0, 140, 120, 120).to_image();

        let opts = ScrollingCaptureOptions {
            auto_ignore_bottom_edge: false,
            ..Default::default()
        };
        let (stitched, report) = stitch_frames(&[f1, f2, f3], &opts).unwrap();
        assert!(!report.partial);
        assert_eq!(report.frames_stitched, 3);
        assert_eq!(stitched.width(), 120);
        assert_eq!(stitched.height(), 260);
        assert_eq!(stitched.as_raw(), full.as_raw());
    }
}
