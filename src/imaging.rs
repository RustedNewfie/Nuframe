use crate::archive::{sort_entries_natural, unique_path_in_dir, unique_root_name};
use crate::types::{Entry, OutputFormat, Settings, Stats};
use anyhow::{Context, Result};
use image::{imageops::FilterType, DynamicImage, ExtendedColorType, ImageEncoder, ImageReader};
use std::{collections::HashSet, io::Cursor, path::Path};

/// Safety limits guarding against image decompression bombs during comic conversion.
pub const MAX_IMAGE_WIDTH: u32 = 20_000;
pub const MAX_IMAGE_HEIGHT: u32 = 20_000;
pub const MAX_IMAGE_ALLOC_BYTES: u64 = 512 * 1024 * 1024;

pub fn is_convertible_image(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp"
    )
}

/// Quantize luminance to four exact gray values (0, 85, 170, 255) while preserving alpha.
pub fn apply_eink_grayscale(img: DynamicImage) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    for pixel in rgba.pixels_mut() {
        let y = (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
            .round() as u8;
        let level = ((y as u16 * 3 + 127) / 255) as u8 * 85;
        pixel[0] = level;
        pixel[1] = level;
        pixel[2] = level;
    }
    DynamicImage::ImageRgba8(rgba)
}

/// Resize proportionally only when image exceeds the configured maximum dimensions.
pub fn resize_if_needed(img: DynamicImage, limits: Option<(u32, u32)>) -> (DynamicImage, bool) {
    if let Some((max_w, max_h)) = limits {
        if img.width() > max_w || img.height() > max_h {
            return (img.resize(max_w, max_h, FilterType::Lanczos3), true);
        }
    }
    (img, false)
}

pub fn encode_image(img: &DynamicImage, settings: Settings) -> Result<Vec<u8>> {
    match settings.format {
        OutputFormat::Jpeg => {
            // Composite alpha onto pure white so transparent comic pages never turn black in JPEG.
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut rgb = image::RgbImage::new(w, h);
            for (x, y, px) in rgba.enumerate_pixels() {
                let a = px[3] as f32 / 255.0;
                let inv = 1.0 - a;
                let r = (px[0] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
                let g = (px[1] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
                let b = (px[2] as f32 * a + 255.0 * inv).round().clamp(0.0, 255.0) as u8;
                rgb.put_pixel(x, y, image::Rgb([r, g, b]));
            }
            let mut out = Vec::new();
            let quality = settings.quality.round().clamp(1.0, 100.0) as u8;
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).write_image(
                rgb.as_raw(),
                w,
                h,
                ExtendedColorType::Rgb8,
            )?;
            Ok(out)
        }
        OutputFormat::Webp => {
            let rgba = img.to_rgba8();
            let encoder = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height());
            Ok(if settings.lossless {
                encoder.encode_lossless()
            } else {
                encoder.encode(settings.quality)
            }
            .to_vec())
        }
        OutputFormat::Png => {
            // Best compression; drop alpha when opaque and use gray8/LA8 for
            // grayscale pages instead of always writing RGBA (NR-09).
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let opaque = rgba.pixels().all(|p| p[3] == 255);
            let gray = rgba.pixels().all(|p| p[0] == p[1] && p[1] == p[2]);
            let mut out = Vec::new();
            let encoder = image::codecs::png::PngEncoder::new_with_quality(
                &mut out,
                image::codecs::png::CompressionType::Best,
                image::codecs::png::FilterType::Adaptive,
            );
            match (opaque, gray) {
                (true, true) => {
                    let raw: Vec<u8> = rgba.pixels().map(|p| p[0]).collect();
                    encoder.write_image(&raw, w, h, ExtendedColorType::L8)?;
                }
                (true, false) => {
                    let rgb = img.to_rgb8();
                    encoder.write_image(rgb.as_raw(), w, h, ExtendedColorType::Rgb8)?;
                }
                (false, true) => {
                    let raw: Vec<u8> = rgba.pixels().flat_map(|p| [p[0], p[3]]).collect();
                    encoder.write_image(&raw, w, h, ExtendedColorType::La8)?;
                }
                (false, false) => {
                    encoder.write_image(rgba.as_raw(), w, h, ExtendedColorType::Rgba8)?;
                }
            }
            Ok(out)
        }
    }
}

/// Decode raw image bytes with explicit dimension and allocation caps.
pub fn decode_image_with_limits(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .context("Detect image format")?;
    let mut limits = image::Limits::no_limits();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    reader.limits(limits);
    reader.decode().map_err(Into::into)
}

pub fn convert_image_entries(
    entries: &mut [Entry],
    settings: Settings,
    stats: &mut Stats,
) -> Result<()> {
    // Seed with kept non-image paths so rewritten image names can never collide with them.
    let mut used_lower: HashSet<String> = entries
        .iter()
        .filter(|(name, _, is_dir)| !*is_dir && !is_convertible_image(name))
        .map(|(name, _, _)| name.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let target_ext = settings.format.extension();

    for (name, bytes, is_dir) in entries.iter_mut() {
        if *is_dir || !is_convertible_image(name) {
            continue;
        }
        let img = decode_image_with_limits(bytes).with_context(|| format!("Decode {name}"))?;
        let (mut processed, was_resized) = resize_if_needed(img, settings.limits);
        if was_resized {
            stats.resized += 1;
        }
        if settings.grayscale {
            processed = apply_eink_grayscale(processed);
            stats.grayscale += 1;
        }
        *bytes = encode_image(&processed, settings).with_context(|| format!("Encode {name}"))?;
        let normalized = name.replace('\\', "/");
        let (dir_prefix, file_name) = match normalized.rsplit_once('/') {
            Some((dir, file)) => (Some(dir), file),
            None => (None, normalized.as_str()),
        };
        let stem = file_name
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(file_name);
        let candidate = format!("{stem}.{target_ext}");
        *name = match dir_prefix {
            Some(dir) => unique_path_in_dir(dir, &candidate, &mut used_lower),
            None => unique_root_name(&candidate, &mut used_lower),
        };
        stats.images += 1;
    }
    sort_entries_natural(entries);
    Ok(())
}
