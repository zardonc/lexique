use image::{
    DynamicImage, GrayImage, Luma, Rgba, RgbaImage,
    imageops::{self, FilterType},
};

use super::MAX_SIDE;

pub const SMALL_IMAGE_THRESHOLD_PX: u32 = 120;
pub const DEFAULT_PADDING_PX: u32 = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreprocessOptions {
    pub upscale_small_images: bool,
    pub padding_px: u32,
    pub auto_invert_dark: bool,
    pub adaptive_threshold: bool,
    pub max_side: u32,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self {
            upscale_small_images: true,
            padding_px: DEFAULT_PADDING_PX,
            auto_invert_dark: true,
            adaptive_threshold: false,
            max_side: MAX_SIDE,
        }
    }
}

/// Preprocesses a copy of `source` for OCR without mutating `source`.
/// Steps:
/// 1. Optional 2x Bicubic (`CatmullRom`) upscale for small images (respecting `max_side`).
/// 2. Adaptive solid-color border padding (default 20px) based on border median luminance.
/// 3. Optional dark-mode automatic inversion when border median luminance < 128.
/// 4. Grayscale conversion with optional local adaptive thresholding.
pub fn preprocess_for_web_worker(source: &RgbaImage, options: &PreprocessOptions) -> DynamicImage {
    let mut working = source.clone();

    // 1. Small-image 2x Bicubic (CatmullRom) upscaling respecting max_side
    if options.upscale_small_images {
        let min_side = working.width().min(working.height());
        if min_side > 0
            && min_side < SMALL_IMAGE_THRESHOLD_PX
            && working.width().saturating_mul(2) <= options.max_side
            && working.height().saturating_mul(2) <= options.max_side
        {
            working = imageops::resize(
                &working,
                working.width() * 2,
                working.height() * 2,
                FilterType::CatmullRom,
            );
        }
    }

    // Estimate background luminance from border pixels before padding
    let border_luma = border_median_luma(&working);

    // 2. Adaptive border padding (respecting max_side)
    let pad = options.padding_px;
    if pad > 0 {
        let max_pad_x = options.max_side.saturating_sub(working.width()) / 2;
        let max_pad_y = options.max_side.saturating_sub(working.height()) / 2;
        let effective_pad = pad.min(max_pad_x).min(max_pad_y);
        if effective_pad > 0 {
            let bg = Rgba([border_luma, border_luma, border_luma, 255]);
            let mut padded = RgbaImage::from_pixel(
                working.width() + effective_pad * 2,
                working.height() + effective_pad * 2,
                bg,
            );
            imageops::replace(
                &mut padded,
                &working,
                i64::from(effective_pad),
                i64::from(effective_pad),
            );
            working = padded;
        }
    }

    // 3. Grayscale conversion
    let mut gray = DynamicImage::ImageRgba8(working).to_luma8();

    // 4. Dark-mode automatic inversion
    if options.auto_invert_dark && border_luma < 128 {
        for pixel in gray.pixels_mut() {
            pixel[0] = 255 - pixel[0];
        }
    }

    // 5. Optional adaptive thresholding (local mean with window radius 7, offset C = 10)
    if options.adaptive_threshold {
        gray = adaptive_threshold_mean(&gray, 7, 10);
    }

    DynamicImage::ImageLuma8(gray)
}

fn pixel_luma(p: &Rgba<u8>) -> u8 {
    // Standard Rec.601 luma
    let r = u32::from(p[0]);
    let g = u32::from(p[1]);
    let b = u32::from(p[2]);
    ((299 * r + 587 * g + 114 * b) / 1000) as u8
}

fn border_median_luma(image: &RgbaImage) -> u8 {
    let (w, h) = image.dimensions();
    if w == 0 || h == 0 {
        return 255;
    }
    let mut samples = Vec::with_capacity((w as usize + h as usize) * 2);
    for x in 0..w {
        samples.push(pixel_luma(image.get_pixel(x, 0)));
        if h > 1 {
            samples.push(pixel_luma(image.get_pixel(x, h - 1)));
        }
    }
    for y in 1..h.saturating_sub(1) {
        samples.push(pixel_luma(image.get_pixel(0, y)));
        if w > 1 {
            samples.push(pixel_luma(image.get_pixel(w - 1, y)));
        }
    }
    if samples.is_empty() {
        return 255;
    }
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn adaptive_threshold_mean(gray: &GrayImage, radius: usize, offset: i32) -> GrayImage {
    let (w, h) = gray.dimensions();
    let w_us = w as usize;
    let h_us = h as usize;
    if w_us == 0 || h_us == 0 {
        return gray.clone();
    }

    // Integral image (summed-area table) for O(1) local mean per pixel
    let stride = w_us + 1;
    let mut integral = vec![0_u64; (h_us + 1) * stride];
    for y in 0..h_us {
        let mut row_sum = 0_u64;
        for x in 0..w_us {
            row_sum += u64::from(gray.get_pixel(x as u32, y as u32)[0]);
            integral[(y + 1) * stride + (x + 1)] = integral[y * stride + (x + 1)] + row_sum;
        }
    }

    let mut out = GrayImage::new(w, h);
    for y in 0..h_us {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(h_us);
        for x in 0..w_us {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w_us);
            let sum = integral[y1 * stride + x1] + integral[y0 * stride + x0]
                - integral[y0 * stride + x1]
                - integral[y1 * stride + x0];
            let area = ((x1 - x0) * (y1 - y0)) as u64;
            let mean = (sum / area) as i32;
            let val = i32::from(gray.get_pixel(x as u32, y as u32)[0]);
            let bin = if val > mean - offset { 255 } else { 0 };
            out.put_pixel(x as u32, y as u32, Luma([bin]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upscales_small_images_adds_padding_and_preserves_source() {
        let source = RgbaImage::from_pixel(100, 40, Rgba([240, 240, 240, 255]));
        let snapshot = source.clone();

        let processed = preprocess_for_web_worker(&source, &PreprocessOptions::default());
        assert_eq!(source, snapshot);
        // 100x40 -> 2x upscale = 200x80 -> +20px padding each side = 240x120
        assert_eq!((processed.width(), processed.height()), (240, 120));
    }

    #[test]
    fn single_line_capture_preprocesses_beyond_raw_psm_height_threshold() {
        let source = RgbaImage::from_pixel(300, 24, Rgba([245, 245, 245, 255]));
        let processed = preprocess_for_web_worker(&source, &PreprocessOptions::default());
        // 300x24 -> 2x upscale = 600x48 -> +20px padding each side = 640x88 (> 64px raw PSM 7 cutoff)
        assert_eq!((processed.width(), processed.height()), (640, 88));
    }

    #[test]
    fn respects_max_side_limit_during_upscale_and_padding() {
        let source = RgbaImage::from_pixel(3000, 50, Rgba([250, 250, 250, 255]));
        let processed = preprocess_for_web_worker(&source, &PreprocessOptions::default());
        // 3000 * 2 > 4096 so no upscale; +20px padding each side = 3040x90
        assert_eq!((processed.width(), processed.height()), (3040, 90));
    }

    #[test]
    fn auto_inverts_dark_mode_background_to_light() {
        let mut dark = RgbaImage::from_pixel(140, 140, Rgba([20, 20, 20, 255]));
        dark.put_pixel(70, 70, Rgba([240, 240, 240, 255]));

        let processed = preprocess_for_web_worker(&dark, &PreprocessOptions::default()).to_luma8();
        // Border should now be light (255 - 20 = 235)
        assert!(processed.get_pixel(0, 0)[0] > 200);
        // Bright text pixel at (70+20, 70+20) should now be dark (255 - 240 = 15)
        assert!(processed.get_pixel(90, 90)[0] < 50);
    }

    #[test]
    fn adaptive_threshold_produces_binary_output() {
        let mut img = RgbaImage::from_pixel(140, 140, Rgba([240, 240, 240, 255]));
        for x in 50..90 {
            img.put_pixel(x, 70, Rgba([30, 30, 30, 255]));
        }
        let processed = preprocess_for_web_worker(
            &img,
            &PreprocessOptions {
                adaptive_threshold: true,
                ..PreprocessOptions::default()
            },
        )
        .to_luma8();
        assert!(processed.pixels().all(|p| p[0] == 0 || p[0] == 255));
        assert_eq!(processed.get_pixel(90, 90)[0], 0);
        assert_eq!(processed.get_pixel(10, 10)[0], 255);
    }
}
