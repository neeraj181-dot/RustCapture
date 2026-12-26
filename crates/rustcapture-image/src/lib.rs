use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use rustcapture_core::{CaptureError, OutputImageFormat, Rect, Result};
use serde::{Deserialize, Serialize};
use std::io::Cursor;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AnnotationOp {
    Rect {
        rect: Rect,
        color: [u8; 4],
        stroke_width: f32,
        fill: Option<[u8; 4]>,
    },
    Ellipse {
        rect: Rect,
        color: [u8; 4],
        stroke_width: f32,
        fill: Option<[u8; 4]>,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        stroke_width: f32,
    },
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        stroke_width: f32,
    },
    Freehand {
        points: Vec<(f32, f32)>,
        color: [u8; 4],
        stroke_width: f32,
    },
    Highlight {
        rect: Rect,
        color: [u8; 4],
    },
    Blur {
        rect: Rect,
        sigma: f32,
    },
    Pixelate {
        rect: Rect,
        block_size: u32,
    },
    Spotlight {
        rect: Rect,
        dim_alpha: u8,
    },
}

pub fn crop_image(img: &DynamicImage, rect: Rect) -> Result<DynamicImage> {
    if !rect.is_valid() {
        return Err(CaptureError::ImageError(
            "Crop rectangle must have positive width and height".into(),
        ));
    }
    let img_w = img.width();
    let img_h = img.height();
    let x = rect.x.max(0) as u32;
    let y = rect.y.max(0) as u32;
    if x >= img_w || y >= img_h {
        return Err(CaptureError::ImageError(
            "Crop origin is outside image bounds".into(),
        ));
    }
    let w = rect.width.min(img_w - x);
    let h = rect.height.min(img_h - y);
    if w == 0 || h == 0 {
        return Err(CaptureError::ImageError("Empty crop area".into()));
    }
    Ok(img.crop_imm(x, y, w, h))
}

pub fn resize_image(
    img: &DynamicImage,
    target_width: u32,
    target_height: u32,
    preserve_aspect: bool,
) -> Result<DynamicImage> {
    if target_width == 0 || target_height == 0 {
        return Err(CaptureError::ImageError(
            "Target dimensions must be > 0".into(),
        ));
    }
    if preserve_aspect {
        Ok(img.resize(target_width, target_height, FilterType::Lanczos3))
    } else {
        Ok(img.resize_exact(target_width, target_height, FilterType::Lanczos3))
    }
}

pub fn create_thumbnail(img: &DynamicImage, max_width: u32, max_height: u32) -> DynamicImage {
    img.thumbnail(max_width.max(1), max_height.max(1))
}

pub fn encode_image(
    img: &DynamicImage,
    format: OutputImageFormat,
    jpeg_quality: u8,
) -> Result<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    match format {
        OutputImageFormat::Png => img
            .write_to(&mut buf, ImageFormat::Png)
            .map_err(|e| CaptureError::ImageError(e.to_string()))?,
        OutputImageFormat::Jpeg => {
            let rgb = img.to_rgb8();
            let mut enc = JpegEncoder::new_with_quality(&mut buf, jpeg_quality.clamp(10, 100));
            enc.encode_image(&rgb)
                .map_err(|e| CaptureError::ImageError(e.to_string()))?;
        }
        OutputImageFormat::Webp => img
            .write_to(&mut buf, ImageFormat::WebP)
            .map_err(|e| CaptureError::ImageError(e.to_string()))?,
        OutputImageFormat::Bmp => img
            .write_to(&mut buf, ImageFormat::Bmp)
            .map_err(|e| CaptureError::ImageError(e.to_string()))?,
    }
    Ok(buf.into_inner())
}

fn clamp_rect(img_w: u32, img_h: u32, rect: Rect) -> Option<(u32, u32, u32, u32)> {
    let x0 = rect.x.max(0) as u32;
    let y0 = rect.y.max(0) as u32;
    if x0 >= img_w || y0 >= img_h {
        return None;
    }
    let w = rect.width.min(img_w - x0);
    let h = rect.height.min(img_h - y0);
    if w == 0 || h == 0 {
        return None;
    }
    Some((x0, y0, w, h))
}

/// Applies Gaussian blur to `rect` with edge padding to avoid dark border artifacts.
pub fn blur_region(img: &mut RgbaImage, rect: Rect, sigma: f32) {
    let (w, h) = img.dimensions();
    let Some((rx, ry, rw, rh)) = clamp_rect(w, h, rect) else {
        return;
    };
    let sigma = sigma.clamp(0.5, 40.0);
    let pad = (sigma * 2.5).ceil() as u32;

    let sx = rx.saturating_sub(pad);
    let sy = ry.saturating_sub(pad);
    let ex = (rx + rw + pad).min(w);
    let ey = (ry + rh + pad).min(h);
    let sub = imageops::crop_imm(img, sx, sy, ex - sx, ey - sy).to_image();
    let blurred = imageops::blur(&sub, sigma);

    let ox = rx - sx;
    let oy = ry - sy;
    for dy in 0..rh {
        for dx in 0..rw {
            let p = *blurred.get_pixel(ox + dx, oy + dy);
            img.put_pixel(rx + dx, ry + dy, p);
        }
    }
}

/// Applies block-averaged pixelation to `rect`.
pub fn pixelate_region(img: &mut RgbaImage, rect: Rect, block_size: u32) {
    let (w, h) = img.dimensions();
    let Some((rx, ry, rw, rh)) = clamp_rect(w, h, rect) else {
        return;
    };
    let bs = block_size.clamp(2, 128);

    for by in (0..rh).step_by(bs as usize) {
        for bx in (0..rw).step_by(bs as usize) {
            let bw = bs.min(rw - bx);
            let bh = bs.min(rh - by);
            let mut sum = [0u64; 4];
            let count = (bw * bh) as u64;
            for py in 0..bh {
                for px in 0..bw {
                    let Rgba(c) = *img.get_pixel(rx + bx + px, ry + by + py);
                    sum[0] += c[0] as u64;
                    sum[1] += c[1] as u64;
                    sum[2] += c[2] as u64;
                    sum[3] += c[3] as u64;
                }
            }
            let avg = Rgba([
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                (sum[3] / count) as u8,
            ]);
            for py in 0..bh {
                for px in 0..bw {
                    img.put_pixel(rx + bx + px, ry + by + py, avg);
                }
            }
        }
    }
}

pub fn highlight_region(img: &mut RgbaImage, rect: Rect, color: [u8; 4]) {
    let (w, h) = img.dimensions();
    let Some((rx, ry, rw, rh)) = clamp_rect(w, h, rect) else {
        return;
    };
    for y in ry..ry + rh {
        for x in rx..rx + rw {
            blend_pixel(img, x, y, color);
        }
    }
}

pub fn apply_spotlight(img: &mut RgbaImage, rect: Rect, dim_alpha: u8) {
    let (w, h) = img.dimensions();
    let keep = clamp_rect(w, h, rect);
    let overlay = [0, 0, 0, dim_alpha];
    for y in 0..h {
        for x in 0..w {
            if let Some((rx, ry, rw, rh)) = keep {
                if x >= rx && x < rx + rw && y >= ry && y < ry + rh {
                    continue;
                }
            }
            blend_pixel(img, x, y, overlay);
        }
    }
}

pub fn apply_annotations(img: &DynamicImage, ops: &[AnnotationOp]) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    for op in ops {
        match op {
            AnnotationOp::Blur { rect, sigma } => blur_region(&mut rgba, *rect, *sigma),
            AnnotationOp::Pixelate { rect, block_size } => {
                pixelate_region(&mut rgba, *rect, *block_size)
            }
            AnnotationOp::Highlight { rect, color } => highlight_region(&mut rgba, *rect, *color),
            AnnotationOp::Spotlight { rect, dim_alpha } => {
                apply_spotlight(&mut rgba, *rect, *dim_alpha)
            }
            AnnotationOp::Rect {
                rect,
                color,
                stroke_width,
                fill,
            } => {
                if let Some(fill_c) = fill {
                    highlight_region(&mut rgba, *rect, *fill_c);
                }
                draw_rect_outline(&mut rgba, *rect, *color, *stroke_width);
            }
            AnnotationOp::Ellipse {
                rect,
                color,
                stroke_width,
                fill,
            } => draw_ellipse(&mut rgba, *rect, *color, *stroke_width, *fill),
            AnnotationOp::Line {
                x1,
                y1,
                x2,
                y2,
                color,
                stroke_width,
            } => draw_thick_line(&mut rgba, *x1, *y1, *x2, *y2, *color, *stroke_width),
            AnnotationOp::Arrow {
                x1,
                y1,
                x2,
                y2,
                color,
                stroke_width,
            } => draw_arrow(&mut rgba, *x1, *y1, *x2, *y2, *color, *stroke_width),
            AnnotationOp::Freehand {
                points,
                color,
                stroke_width,
            } => {
                for pair in points.windows(2) {
                    draw_thick_line(
                        &mut rgba,
                        pair[0].0,
                        pair[0].1,
                        pair[1].0,
                        pair[1].1,
                        *color,
                        *stroke_width,
                    );
                }
            }
        }
    }
    DynamicImage::ImageRgba8(rgba)
}

fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, src: [u8; 4]) {
    let (w, h) = img.dimensions();
    if x >= w || y >= h || src[3] == 0 {
        return;
    }
    let dst = img.get_pixel(x, y).0;
    let sa = src[3] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return;
    }
    let blend = |s: u8, d: u8| -> u8 {
        let v = (s as f32 * sa + d as f32 * da * (1.0 - sa)) / out_a;
        v.round().clamp(0.0, 255.0) as u8
    };
    img.put_pixel(
        x,
        y,
        Rgba([
            blend(src[0], dst[0]),
            blend(src[1], dst[1]),
            blend(src[2], dst[2]),
            (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
        ]),
    );
}

fn draw_disc(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 4]) {
    let r = radius.max(0.5);
    let r_ceil = r.ceil() as i32;
    let (w, h) = img.dimensions();
    let icx = cx.round() as i32;
    let icy = cy.round() as i32;
    for dy in -r_ceil..=r_ceil {
        for dx in -r_ceil..=r_ceil {
            if (dx * dx + dy * dy) as f32 <= r * r {
                let px = icx + dx;
                let py = icy + dy;
                if px >= 0 && py >= 0 && (px as u32) < w && (py as u32) < h {
                    blend_pixel(img, px as u32, py as u32, color);
                }
            }
        }
    }
}

fn draw_thick_line(
    img: &mut RgbaImage,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: [u8; 4],
    stroke_width: f32,
) {
    let dx = x2 - x1;
    let dy = y2 - y1;
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0) as usize;
    let radius = (stroke_width / 2.0).max(0.5);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        draw_disc(img, x1 + dx * t, y1 + dy * t, radius, color);
    }
}

fn draw_arrow(
    img: &mut RgbaImage,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: [u8; 4],
    stroke_width: f32,
) {
    draw_thick_line(img, x1, y1, x2, y2, color, stroke_width);
    let angle = (y2 - y1).atan2(x2 - x1);
    let head_len = (stroke_width * 4.0).clamp(10.0, 32.0);
    let spread = std::f32::consts::FRAC_PI_6;
    let hx1 = x2 - head_len * (angle - spread).cos();
    let hy1 = y2 - head_len * (angle - spread).sin();
    let hx2 = x2 - head_len * (angle + spread).cos();
    let hy2 = y2 - head_len * (angle + spread).sin();
    draw_thick_line(img, x2, y2, hx1, hy1, color, stroke_width);
    draw_thick_line(img, x2, y2, hx2, hy2, color, stroke_width);
}

fn draw_rect_outline(img: &mut RgbaImage, rect: Rect, color: [u8; 4], stroke_width: f32) {
    let x1 = rect.x as f32;
    let y1 = rect.y as f32;
    let x2 = (rect.x + rect.width as i32) as f32;
    let y2 = (rect.y + rect.height as i32) as f32;
    draw_thick_line(img, x1, y1, x2, y1, color, stroke_width);
    draw_thick_line(img, x2, y1, x2, y2, color, stroke_width);
    draw_thick_line(img, x2, y2, x1, y2, color, stroke_width);
    draw_thick_line(img, x1, y2, x1, y1, color, stroke_width);
}

fn draw_ellipse(
    img: &mut RgbaImage,
    rect: Rect,
    color: [u8; 4],
    stroke_width: f32,
    fill: Option<[u8; 4]>,
) {
    let rx = (rect.width as f32) / 2.0;
    let ry = (rect.height as f32) / 2.0;
    if rx <= 0.0 || ry <= 0.0 {
        return;
    }
    let cx = rect.x as f32 + rx;
    let cy = rect.y as f32 + ry;

    if let Some(fill_c) = fill {
        let (w, h) = img.dimensions();
        for py in rect.y.max(0)..(rect.y + rect.height as i32).min(h as i32) {
            for px in rect.x.max(0)..(rect.x + rect.width as i32).min(w as i32) {
                let nx = (px as f32 - cx) / rx;
                let ny = (py as f32 - cy) / ry;
                if nx * nx + ny * ny <= 1.0 {
                    blend_pixel(img, px as u32, py as u32, fill_c);
                }
            }
        }
    }

    let steps = ((rx + ry) * 4.0).ceil().max(32.0) as usize;
    let radius = (stroke_width / 2.0).max(0.5);
    for i in 0..steps {
        let theta = 2.0 * std::f32::consts::PI * (i as f32 / steps as f32);
        let px = cx + rx * theta.cos();
        let py = cy + ry * theta.sin();
        draw_disc(img, px, py, radius, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_and_resize_preserve_bounds() {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(100, 80, Rgba([10, 20, 30, 255])));
        let cropped = crop_image(&img, Rect::new(10, 10, 50, 40)).unwrap();
        assert_eq!(cropped.width(), 50);
        assert_eq!(cropped.height(), 40);

        let resized = resize_image(&cropped, 25, 20, false).unwrap();
        assert_eq!(resized.width(), 25);
        assert_eq!(resized.height(), 20);
    }

    #[test]
    fn pixelate_averages_blocks_and_leaves_outside_untouched() {
        let mut rgba = RgbaImage::new(16, 16);
        for y in 0..16 {
            for x in 0..16 {
                let c = if (x + y) % 2 == 0 { 0 } else { 200 };
                rgba.put_pixel(x, y, Rgba([c, c, c, 255]));
            }
        }
        pixelate_region(&mut rgba, Rect::new(0, 0, 8, 8), 4);
        assert_eq!(rgba.get_pixel(0, 0).0, [100, 100, 100, 255]);
        // Pixel outside region remains unchanged
        assert_eq!(rgba.get_pixel(15, 15).0, [0, 0, 0, 255]);
    }

    #[test]
    fn blur_smooths_sharp_step() {
        let mut rgba = RgbaImage::new(20, 20);
        for y in 0..20 {
            for x in 0..20 {
                let val = if x < 10 { 0 } else { 255 };
                rgba.put_pixel(x, y, Rgba([val, val, val, 255]));
            }
        }
        blur_region(&mut rgba, Rect::new(6, 4, 8, 12), 2.5);
        let p = rgba.get_pixel(9, 10).0[0];
        assert!(p > 10 && p < 245, "Expected blurred value, got {p}");
    }
}
