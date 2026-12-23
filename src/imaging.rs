use crate::archive::{sort_entries_natural, unique_path_in_dir, unique_root_name};
use crate::error::NuframeError;
use crate::types::{Entry, OutputFormat, Settings, Stats};
use anyhow::{Context, Result};
use image::{
    imageops::FilterType, DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageReader,
};
use std::{
    collections::HashSet,
    io::Cursor,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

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

/// Decode raw image bytes with explicit dimension and allocation caps,
/// applying EXIF orientation so pages appear as authored (NR-07).
/// Returns the image plus whether an embedded ICC profile was present
/// (profiles are not preserved; pixels are treated as sRGB — see
/// USER_GUIDE "Color handling").
pub fn decode_image_with_limits(bytes: &[u8]) -> Result<DynamicImage> {
    Ok(decode_page(bytes)?.0)
}

fn decode_page(bytes: &[u8]) -> Result<(DynamicImage, bool)> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .context("Detect image format")?;
    let mut limits = image::Limits::no_limits();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    if decoder.total_bytes() > MAX_IMAGE_ALLOC_BYTES {
        anyhow::bail!("Image exceeds allocation limit ({MAX_IMAGE_ALLOC_BYTES} bytes)");
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let has_icc = decoder
        .icc_profile()
        .ok()
        .flatten()
        .is_some_and(|p| !p.is_empty());
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok((img, has_icc))
}

/// Count GIF image descriptors (frames) with a bounded block walk (NR-07).
pub fn gif_frame_count(bytes: &[u8]) -> usize {
    if bytes.len() < 13 || !matches!(&bytes[0..6], b"GIF87a" | b"GIF89a") {
        return 0;
    }
    let packed = bytes[10];
    let mut pos = 13usize;
    if packed & 0x80 != 0 {
        pos += 3 * (1usize << ((packed & 0x07) + 1));
    }
    let skip_sub_blocks = |bytes: &[u8], mut pos: usize| -> Option<usize> {
        loop {
            let size = *bytes.get(pos)? as usize;
            pos += 1;
            if size == 0 {
                return Some(pos);
            }
            pos = pos.checked_add(size)?;
            if pos > bytes.len() {
                return None;
            }
        }
    };
    let mut frames = 0usize;
    while let Some(&block) = bytes.get(pos) {
        match block {
            0x3B => break,
            0x21 => {
                // Extension: label byte, then data sub-blocks.
                match skip_sub_blocks(bytes, pos + 2) {
                    Some(next) => pos = next,
                    None => break,
                }
            }
            0x2C => {
                frames += 1;
                if frames > 1 {
                    return frames;
                }
                let Some(&img_packed) = bytes.get(pos + 9) else {
                    break;
                };
                let mut next = pos + 10;
                if img_packed & 0x80 != 0 {
                    next += 3 * (1usize << ((img_packed & 0x07) + 1));
                }
                next += 1; // LZW minimum code size
                match skip_sub_blocks(bytes, next) {
                    Some(n) => pos = n,
                    None => break,
                }
            }
            _ => break,
        }
    }
    frames
}

/// True for animated PNG (acTL) / WebP (ANIM chunk or VP8X animation flag).
pub fn is_animated_image(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut pos = 8usize;
        while pos + 8 <= bytes.len() {
            let len =
                u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                    as usize;
            let kind = &bytes[pos + 4..pos + 8];
            if kind == b"acTL" {
                return true;
            }
            if kind == b"IDAT" || kind == b"IEND" {
                return false;
            }
            match pos.checked_add(12 + len) {
                Some(next) if next > pos => pos = next,
                _ => return false,
            }
        }
        return false;
    }
    if bytes.len() >= 21 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let mut pos = 12usize;
        while pos + 8 <= bytes.len() {
            let kind = &bytes[pos..pos + 4];
            let len = u32::from_le_bytes([
                bytes[pos + 4],
                bytes[pos + 5],
                bytes[pos + 6],
                bytes[pos + 7],
            ]) as usize;
            if kind == b"ANIM" || kind == b"ANMF" {
                return true;
            }
            if kind == b"VP8X" && bytes.get(pos + 8).is_some_and(|f| f & 0x02 != 0) {
                return true;
            }
            let advance = 8 + len + (len % 2);
            match pos.checked_add(advance) {
                Some(next) if next > pos => pos = next,
                _ => return false,
            }
        }
    }
    false
}

/// Count TIFF IFDs (pages) by walking the IFD chain, bounded (NR-07).
pub fn tiff_page_count(bytes: &[u8]) -> usize {
    if bytes.len() < 8 {
        return 0;
    }
    let little = match &bytes[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return 0,
    };
    let u16_at = |pos: usize| -> Option<u16> {
        let b = bytes.get(pos..pos + 2)?;
        Some(if little {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |pos: usize| -> Option<u32> {
        let b = bytes.get(pos..pos + 4)?;
        Some(if little {
            u32::from_le_bytes([b[0], b[1], b[2], b[3]])
        } else {
            u32::from_be_bytes([b[0], b[1], b[2], b[3]])
        })
    };
    if u16_at(2) != Some(42) {
        return 0;
    }
    let mut ifd = match u32_at(4) {
        Some(v) if v > 0 => v as usize,
        _ => return 0,
    };
    let mut pages = 0usize;
    while ifd != 0 && pages <= 1024 {
        let Some(count) = u16_at(ifd) else { break };
        pages += 1;
        if pages > 1 {
            return pages;
        }
        let next_pos = ifd + 2 + count as usize * 12;
        match u32_at(next_pos) {
            Some(v) => ifd = v as usize,
            None => break,
        }
    }
    pages
}

pub fn convert_image_entries(
    entries: &mut Vec<Entry>,
    settings: Settings,
    stats: &mut Stats,
) -> Result<()> {
    convert_image_entries_with_progress(entries, settings, stats, None, None)
}

/// Convert pages in place. Corrupt pages are skipped and reported in
/// `stats.warnings` instead of aborting the archive (NR-05); the caller
/// fails only when zero pages succeed. `cancel` is checked before every
/// page and `progress(done, total)` fires after every page (NR-08).
pub fn convert_image_entries_with_progress(
    entries: &mut Vec<Entry>,
    settings: Settings,
    stats: &mut Stats,
    cancel: Option<&AtomicBool>,
    progress: Option<&dyn Fn(usize, usize)>,
) -> Result<()> {
    // Seed with kept non-image paths so rewritten image names can never collide with them.
    let mut used_lower: HashSet<String> = entries
        .iter()
        .filter(|(name, _, is_dir)| !*is_dir && !is_convertible_image(name))
        .map(|(name, _, _)| name.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let target_ext = settings.format.extension();
    let total_pages = entries
        .iter()
        .filter(|(name, _, is_dir)| !*is_dir && is_convertible_image(name))
        .count();
    let mut done_pages = 0usize;

    let mut index = 0usize;
    while index < entries.len() {
        let (name, bytes, is_dir) = &entries[index];
        if *is_dir || !is_convertible_image(name) {
            index += 1;
            continue;
        }
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(NuframeError::Cancelled.into());
        }
        let page_name = name.clone();
        // NR-07 warnings are recorded before conversion so they survive
        // even if a later step fails for this page.
        if gif_frame_count(bytes) > 1 || is_animated_image(bytes) {
            stats.warnings.push(NuframeError::AnimatedFirstFrame {
                name: page_name.clone(),
            });
            stats.issues += 1;
        } else if tiff_page_count(bytes) > 1 {
            stats.warnings.push(NuframeError::MultiPageFirstPage {
                name: page_name.clone(),
            });
            stats.issues += 1;
        }
        let converted = decode_page(bytes).and_then(|(img, has_icc)| {
            if has_icc {
                stats.warnings.push(NuframeError::IccProfileDropped {
                    name: page_name.clone(),
                });
                stats.issues += 1;
            }
            let (mut processed, was_resized) = resize_if_needed(img, settings.limits);
            if was_resized {
                stats.resized += 1;
            }
            if settings.grayscale {
                processed = apply_eink_grayscale(processed);
                stats.grayscale += 1;
            }
            encode_image(&processed, settings)
        });
        done_pages += 1;
        if let Some(report) = progress {
            report(done_pages, total_pages);
        }
        match converted {
            Ok(new_bytes) => {
                let (name, bytes, _) = &mut entries[index];
                *bytes = new_bytes;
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
                index += 1;
            }
            Err(_) => {
                // NR-05: skip + report the corrupt page, keep converting.
                stats.issues += 1;
                stats
                    .warnings
                    .push(NuframeError::PageSkipped { name: page_name });
                entries.remove(index);
            }
        }
    }
    sort_entries_natural(entries);
    Ok(())
}
