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
/// WebP bitstream maximum dimension per axis (14-bit width/height minus 1).
pub const MAX_WEBP_DIMENSION: u32 = 16_383;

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
    // NR-06: quantize in place per variant; no forced RGBA copy.
    fn level(r: u8, g: u8, b: u8) -> u8 {
        let y = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round() as u8;
        ((y as u16 * 3 + 127) / 255) as u8 * 85
    }
    match img {
        DynamicImage::ImageRgb8(mut rgb) => {
            for px in rgb.pixels_mut() {
                let l = level(px[0], px[1], px[2]);
                *px = image::Rgb([l, l, l]);
            }
            DynamicImage::ImageRgb8(rgb)
        }
        DynamicImage::ImageLuma8(mut gray) => {
            for px in gray.pixels_mut() {
                px[0] = level(px[0], px[0], px[0]);
            }
            DynamicImage::ImageLuma8(gray)
        }
        DynamicImage::ImageLumaA8(mut la) => {
            for px in la.pixels_mut() {
                px[0] = level(px[0], px[0], px[0]);
            }
            DynamicImage::ImageLumaA8(la)
        }
        other => {
            let mut rgba = other.to_rgba8();
            for pixel in rgba.pixels_mut() {
                let l = level(pixel[0], pixel[1], pixel[2]);
                pixel[0] = l;
                pixel[1] = l;
                pixel[2] = l;
            }
            DynamicImage::ImageRgba8(rgba)
        }
    }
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

fn sanitize_quality(quality: f32) -> f32 {
    if quality.is_finite() {
        quality
    } else {
        crate::types::DEFAULT_QUALITY
    }
}

pub fn encode_image(img: &DynamicImage, settings: Settings) -> Result<Vec<u8>> {
    match settings.format {
        OutputFormat::Jpeg => {
            // NR-06: opaque RGB and Luma8 pages encode directly, no RGBA round-trip.
            let quality = sanitize_quality(settings.quality).round().clamp(1.0, 100.0) as u8;
            match img {
                DynamicImage::ImageRgb8(rgb) => {
                    let (w, h) = rgb.dimensions();
                    let mut out = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                        .write_image(rgb.as_raw(), w, h, ExtendedColorType::Rgb8)?;
                    return Ok(out);
                }
                DynamicImage::ImageLuma8(luma) => {
                    let (w, h) = luma.dimensions();
                    let mut out = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                        .write_image(luma.as_raw(), w, h, ExtendedColorType::L8)?;
                    return Ok(out);
                }
                DynamicImage::ImageLumaA8(la) => {
                    let (w, h) = la.dimensions();
                    let px_count = (w as usize).saturating_mul(h as usize);
                    let mut luma = Vec::new();
                    luma.try_reserve_exact(px_count)
                        .context("Allocate luminance buffer for JPEG encode")?;
                    for src in la.as_raw().as_chunks::<2>().0 {
                        let a = src[1] as u32;
                        let inv = 255 - a;
                        luma.push(((src[0] as u32 * a + 255 * inv + 127) / 255) as u8);
                    }
                    let mut out = Vec::new();
                    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
                        .write_image(&luma, w, h, ExtendedColorType::L8)?;
                    return Ok(out);
                }
                _ => {}
            }
            // Composite alpha onto pure white so transparent comic pages never turn black in JPEG.
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let mut rgb = image::RgbImage::new(w, h);
            for (src, dst) in rgba
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(rgb.as_mut().as_chunks_mut::<3>().0.iter_mut())
            {
                let a = src[3] as u32;
                let inv = 255 - a;
                dst[0] = ((src[0] as u32 * a + 255 * inv + 127) / 255) as u8;
                dst[1] = ((src[1] as u32 * a + 255 * inv + 127) / 255) as u8;
                dst[2] = ((src[2] as u32 * a + 255 * inv + 127) / 255) as u8;
            }
            let mut out = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality).write_image(
                rgb.as_raw(),
                w,
                h,
                ExtendedColorType::Rgb8,
            )?;
            Ok(out)
        }
        OutputFormat::Webp => {
            let (w, h) = (img.width(), img.height());
            if w > MAX_WEBP_DIMENSION || h > MAX_WEBP_DIMENSION {
                return Err(NuframeError::WebpTooLarge {
                    width: w,
                    height: h,
                    limit: MAX_WEBP_DIMENSION,
                }
                .into());
            }
            // NR-06: encode RGB/RGBA buffers directly; avoid RGBA expansion for Luma8.
            let rgba_owned;
            let rgb_owned;
            let encoder = match img {
                DynamicImage::ImageRgba8(rgba) => {
                    webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
                }
                DynamicImage::ImageRgb8(rgb) => {
                    webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height())
                }
                DynamicImage::ImageLuma8(_) => {
                    rgb_owned = img.to_rgb8();
                    webp::Encoder::from_rgb(
                        rgb_owned.as_raw(),
                        rgb_owned.width(),
                        rgb_owned.height(),
                    )
                }
                other => {
                    rgba_owned = other.to_rgba8();
                    webp::Encoder::from_rgba(
                        rgba_owned.as_raw(),
                        rgba_owned.width(),
                        rgba_owned.height(),
                    )
                }
            };
            let encoded = if settings.lossless {
                encoder.encode_lossless()
            } else {
                encoder.encode(sanitize_quality(settings.quality).clamp(0.0, 100.0))
            };
            if encoded.is_empty() {
                return Err(NuframeError::WebpEmpty {
                    width: w,
                    height: h,
                }
                .into());
            }
            Ok(encoded.to_vec())
        }
        OutputFormat::Png => {
            // Best compression; drop alpha when opaque and use gray8/LA8 for
            // grayscale pages instead of always writing RGBA (NR-09).
            let mut out = Vec::new();
            // NR2-07: Best+Adaptive is very slow on large pages; above
            // ~4 MP use Fast (still lossless, slightly larger files).
            let pixels = (img.width() as u64).saturating_mul(img.height() as u64);
            let compression = if pixels > 4_000_000 {
                image::codecs::png::CompressionType::Fast
            } else {
                image::codecs::png::CompressionType::Best
            };
            let encoder = image::codecs::png::PngEncoder::new_with_quality(
                &mut out,
                compression,
                image::codecs::png::FilterType::Adaptive,
            );
            match img {
                DynamicImage::ImageLuma8(luma) => {
                    encoder.write_image(
                        luma.as_raw(),
                        luma.width(),
                        luma.height(),
                        ExtendedColorType::L8,
                    )?;
                }
                DynamicImage::ImageLumaA8(la) => {
                    let (w, h) = la.dimensions();
                    if la.pixels().all(|p| p[1] == 255) {
                        let luma: Vec<u8> = la.pixels().map(|p| p[0]).collect();
                        encoder.write_image(&luma, w, h, ExtendedColorType::L8)?;
                    } else {
                        encoder.write_image(la.as_raw(), w, h, ExtendedColorType::La8)?;
                    }
                }
                DynamicImage::ImageRgb8(rgb) => {
                    let (w, h) = rgb.dimensions();
                    let raw = rgb.as_raw();
                    let gray = raw
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .all(|p| p[0] == p[1] && p[1] == p[2]);
                    if gray {
                        let luma: Vec<u8> = raw.as_chunks::<3>().0.iter().map(|p| p[0]).collect();
                        encoder.write_image(&luma, w, h, ExtendedColorType::L8)?;
                    } else {
                        encoder.write_image(raw, w, h, ExtendedColorType::Rgb8)?;
                    }
                }
                _ => {
                    let rgba_owned;
                    let rgba = match img.as_rgba8() {
                        Some(buf) => buf,
                        None => {
                            rgba_owned = img.to_rgba8();
                            &rgba_owned
                        }
                    };
                    let (w, h) = rgba.dimensions();
                    let px_count = (w as usize).saturating_mul(h as usize);
                    let mut opaque = true;
                    let mut gray = true;
                    for p in rgba.pixels() {
                        if p[3] != 255 {
                            opaque = false;
                        }
                        if p[0] != p[1] || p[1] != p[2] {
                            gray = false;
                        }
                        if !opaque && !gray {
                            break;
                        }
                    }
                    match (opaque, gray) {
                        (true, true) => {
                            let mut raw = Vec::new();
                            raw.try_reserve_exact(px_count)
                                .context("Allocate grayscale PNG buffer")?;
                            for p in rgba.pixels() {
                                raw.push(p[0]);
                            }
                            encoder.write_image(&raw, w, h, ExtendedColorType::L8)?;
                        }
                        (true, false) => {
                            let cap = px_count
                                .checked_mul(3)
                                .context("PNG RGB buffer size overflow")?;
                            let mut raw = Vec::new();
                            raw.try_reserve_exact(cap)
                                .context("Allocate RGB PNG buffer")?;
                            for p in rgba.pixels() {
                                raw.extend_from_slice(&[p[0], p[1], p[2]]);
                            }
                            encoder.write_image(&raw, w, h, ExtendedColorType::Rgb8)?;
                        }
                        (false, true) => {
                            let cap = px_count
                                .checked_mul(2)
                                .context("PNG gray+alpha buffer size overflow")?;
                            let mut raw = Vec::new();
                            raw.try_reserve_exact(cap)
                                .context("Allocate gray+alpha PNG buffer")?;
                            for p in rgba.pixels() {
                                raw.extend_from_slice(&[p[0], p[3]]);
                            }
                            encoder.write_image(&raw, w, h, ExtendedColorType::La8)?;
                        }
                        (false, false) => {
                            encoder.write_image(rgba.as_raw(), w, h, ExtendedColorType::Rgba8)?;
                        }
                    }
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
    if orientation != image::metadata::Orientation::NoTransforms
        && decoder.total_bytes() > MAX_IMAGE_ALLOC_BYTES / 2
    {
        anyhow::bail!(
            "Image exceeds allocation limit when applying orientation ({MAX_IMAGE_ALLOC_BYTES} bytes)"
        );
    }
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

/// True for multi-frame GIF, animated PNG (acTL), or animated WebP (ANIM/ANMF/VP8X).
pub fn is_animated_image(bytes: &[u8]) -> bool {
    if gif_frame_count(bytes) > 1 {
        return true;
    }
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
            match len.checked_add(12).and_then(|n| pos.checked_add(n)) {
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
            if kind == b"VP8X"
                && len >= 10
                && pos.checked_add(18).is_some_and(|end| end <= bytes.len())
                && bytes[pos + 8] & 0x02 != 0
            {
                return true;
            }
            let Some(advance) = len.checked_add(len % 2).and_then(|n| n.checked_add(8)) else {
                return false;
            };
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
        let end = pos.checked_add(2)?;
        let b = bytes.get(pos..end)?;
        Some(if little {
            u16::from_le_bytes([b[0], b[1]])
        } else {
            u16::from_be_bytes([b[0], b[1]])
        })
    };
    let u32_at = |pos: usize| -> Option<u32> {
        let end = pos.checked_add(4)?;
        let b = bytes.get(pos..end)?;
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
    while ifd != 0 && pages < 2 {
        let Some(count) = u16_at(ifd) else { break };
        pages += 1;
        if pages > 1 {
            return pages;
        }
        let Some(entries_bytes) = (count as usize).checked_mul(12) else {
            break;
        };
        let Some(next_pos) = ifd
            .checked_add(2)
            .and_then(|p| p.checked_add(entries_bytes))
        else {
            break;
        };
        match u32_at(next_pos) {
            Some(v) => {
                let next_ifd = v as usize;
                if next_ifd == ifd {
                    break;
                }
                ifd = next_ifd;
            }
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

/// Upper bound on parallel page workers (NR-10; raised 4 -> 8 in NR2-07,
/// the byte budget below still bounds decoded memory).
pub const MAX_PAGE_WORKERS: usize = 8;
/// Aggregate in-flight input budget steering worker count (NR-06/NR-10):
/// very large pages convert with fewer workers so decoded buffers stay
/// bounded instead of scaling with core count.
pub const PAGE_WORKER_BUDGET_BYTES: u64 = 256 * 1024 * 1024;

/// Bounded worker count for `total_input_bytes` across `pages` (NR-10).
pub fn page_worker_count(pages: usize, total_input_bytes: u64) -> usize {
    page_worker_count_bounded(pages, total_input_bytes, 0)
}

fn page_worker_count_bounded(pages: usize, total_input_bytes: u64, max_page_bytes: u64) -> usize {
    if pages <= 1 {
        return 1;
    }
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let avg = (total_input_bytes / pages as u64).max(1);
    // Use the larger of average and worst-case page size with a 2x working-buffer
    // multiplier (decode + resize/encode) so mixed-size archives do not over-subscribe RAM.
    let effective = avg.max(max_page_bytes).saturating_mul(2);
    let by_budget = (PAGE_WORKER_BUDGET_BYTES / effective).max(1) as usize;
    cores.min(MAX_PAGE_WORKERS).min(pages).min(by_budget).max(1)
}

/// Plan the next conversion chunk `[start..end)` and its bounded worker count
/// using decoded RGBA estimates against [`PAGE_WORKER_BUDGET_BYTES`].
pub fn plan_conversion_chunk(estimates: &[u64], start: usize) -> (usize, usize) {
    if start >= estimates.len() {
        return (start, 1);
    }
    let mut end = start;
    let mut chunk_bytes = 0u64;
    while end < estimates.len() {
        let est = estimates[end];
        if end > start && chunk_bytes.saturating_add(est) > PAGE_WORKER_BUDGET_BYTES {
            break;
        }
        chunk_bytes = chunk_bytes.saturating_add(est);
        end += 1;
    }
    let chunk_len = end - start;
    let chunk_max = estimates[start..end].iter().copied().max().unwrap_or(0);
    let workers = page_worker_count_bounded(chunk_len, chunk_bytes, chunk_max);
    (end, workers)
}

fn estimate_decoded_bytes(bytes: &[u8]) -> u64 {
    let mut reader = match ImageReader::new(Cursor::new(bytes)).with_guessed_format() {
        Ok(r) => r,
        Err(_) => return bytes.len() as u64,
    };
    let mut limits = image::Limits::no_limits();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_IMAGE_ALLOC_BYTES);
    reader.limits(limits);
    match reader.into_dimensions() {
        Ok((w, h)) => (w as u64)
            .saturating_mul(h as u64)
            .saturating_mul(4)
            .min(MAX_IMAGE_ALLOC_BYTES)
            .saturating_add(bytes.len() as u64),
        Err(_) => bytes.len() as u64,
    }
}

struct PageOutcome {
    warnings: Vec<NuframeError>,
    resized: bool,
    grayscaled: bool,
    result: Result<Vec<u8>>,
}

fn convert_one_page(name: &str, bytes: &[u8], settings: Settings) -> PageOutcome {
    let mut warnings = Vec::new();
    if is_animated_image(bytes) {
        warnings.push(NuframeError::AnimatedFirstFrame {
            name: name.to_string(),
        });
    } else if tiff_page_count(bytes) > 1 {
        warnings.push(NuframeError::MultiPageFirstPage {
            name: name.to_string(),
        });
    }
    let mut resized = false;
    let mut grayscaled = false;
    let result = decode_page(bytes).and_then(|(img, has_icc)| {
        if has_icc {
            warnings.push(NuframeError::IccProfileDropped {
                name: name.to_string(),
            });
        }
        let (mut processed, was_resized) = resize_if_needed(img, settings.limits);
        resized = was_resized;
        if settings.grayscale {
            processed = apply_eink_grayscale(processed);
            grayscaled = true;
        }
        encode_image(&processed, settings)
    });
    PageOutcome {
        warnings,
        resized,
        grayscaled,
        result,
    }
}

/// Convert pages in place, in parallel with a bounded worker pool
/// (NR-10). Output is deterministic: target names are assigned
/// sequentially in entry order before workers start, results are
/// applied in original page order, and warnings/statistics aggregate
/// in that same order regardless of completion order. Corrupt pages
/// are skipped and reported (NR-05); `cancel` is checked before every
/// page and `progress(done, total)` fires after every page (NR-08).
/// Conversion runs in bounded chunks applied incrementally (NR2-03);
/// a mid-conversion cancel may leave earlier chunks already converted,
/// so callers retry from the source archive, not from `entries`.
pub fn convert_image_entries_with_progress(
    entries: &mut Vec<Entry>,
    settings: Settings,
    stats: &mut Stats,
    cancel: Option<&AtomicBool>,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<()> {
    // NR2-02: a conversion cancelled before it starts leaves entries intact.
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(NuframeError::Cancelled.into());
    }
    // Seed with kept non-image paths so rewritten image names can never collide with them.
    let mut used_lower: HashSet<String> = entries
        .iter()
        .filter(|(name, _, is_dir)| !*is_dir && !is_convertible_image(name))
        .map(|(name, _, _)| name.replace('\\', "/").to_ascii_lowercase())
        .collect();
    let target_ext = settings.format.extension();
    let page_indices: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, (name, _, is_dir))| !*is_dir && is_convertible_image(name))
        .map(|(i, _)| i)
        .collect();
    let total_pages = page_indices.len();

    // Assign target names sequentially (deterministic collision suffixes).
    let mut target_names: Vec<String> = Vec::with_capacity(total_pages);
    for &index in &page_indices {
        let normalized = entries[index].0.replace('\\', "/");
        let (dir_prefix, file_name) = match normalized.rsplit_once('/') {
            Some((dir, file)) => (Some(dir), file),
            None => (None, normalized.as_str()),
        };
        let stem = file_name
            .rsplit_once('.')
            .map(|(s, _)| s)
            .unwrap_or(file_name);
        let candidate = format!("{stem}.{target_ext}");
        target_names.push(match dir_prefix {
            Some(dir) => unique_path_in_dir(dir, &candidate, &mut used_lower),
            None => unique_root_name(&candidate, &mut used_lower),
        });
    }

    let page_names: Vec<String> = page_indices.iter().map(|&i| entries[i].0.clone()).collect();
    // Probe each page header once (NR2-07) and reuse for worker sizing
    // and chunking instead of re-parsing per decision.
    let estimates: Vec<u64> = page_indices
        .iter()
        .map(|&i| estimate_decoded_bytes(&entries[i].1))
        .collect();
    let progress_state = std::sync::Mutex::new((0usize, progress));
    let report = || {
        let mut guard = progress_state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.0 += 1;
        let n = guard.0;
        if let Some(cb) = guard.1 {
            cb(n, total_pages);
        }
    };

    struct AbortOnPanic<'a>(&'a AtomicBool);
    impl Drop for AbortOnPanic<'_> {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.store(true, Ordering::Relaxed);
            }
        }
    }

    // NR2-03 / RA-05: convert in bounded chunks sized to decoded RGBA estimates
    // and apply each chunk before starting the next, so converted outputs never
    // accumulate for the whole archive while every original is still alive. Peak
    // is roughly remaining originals + one chunk of outputs + per-worker decoded
    // buffers (bounded by PAGE_WORKER_BUDGET_BYTES / MAX_IMAGE_ALLOC_BYTES
    // for a single huge page, which forces one worker).
    let mut remove: HashSet<usize> = HashSet::new();
    let mut ordinal_start = 0usize;
    while ordinal_start < total_pages {
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(NuframeError::Cancelled.into());
        }
        let (ordinal_end, workers) = plan_conversion_chunk(&estimates, ordinal_start);
        let chunk_len = ordinal_end - ordinal_start;
        let next_ordinal = std::sync::atomic::AtomicUsize::new(ordinal_start);
        let aborted = AtomicBool::new(false);
        let mut worker_panicked = false;
        let outcomes: Vec<(usize, PageOutcome)> = {
            let entries_ref = &*entries;
            let page_indices_ref = &page_indices;
            let page_names_ref = &page_names;
            std::thread::scope(|scope| {
                let mut handles = Vec::with_capacity(workers);
                for _ in 0..workers {
                    let report = &report;
                    let next_ordinal = &next_ordinal;
                    let aborted = &aborted;
                    handles.push(scope.spawn(move || {
                        let _abort_guard = AbortOnPanic(aborted);
                        let mut out = Vec::new();
                        loop {
                            if cancel.is_some_and(|c| c.load(Ordering::Relaxed))
                                || aborted.load(Ordering::Relaxed)
                            {
                                break;
                            }
                            let ordinal = next_ordinal.fetch_add(1, Ordering::Relaxed);
                            if ordinal >= ordinal_end {
                                break;
                            }
                            let bytes = &entries_ref[page_indices_ref[ordinal]].1;
                            let outcome =
                                convert_one_page(&page_names_ref[ordinal], bytes, settings);
                            out.push((ordinal, outcome));
                            report();
                        }
                        out
                    }));
                }
                let mut all = Vec::with_capacity(chunk_len);
                for handle in handles {
                    match handle.join() {
                        Ok(mut part) => all.append(&mut part),
                        Err(_) => {
                            worker_panicked = true;
                            aborted.store(true, Ordering::Relaxed);
                        }
                    }
                }
                all
            })
        };
        if worker_panicked {
            return Err(NuframeError::WorkerPanicked.into());
        }
        if outcomes.len() < chunk_len {
            return Err(NuframeError::Cancelled.into());
        }
        let mut outcomes = outcomes;
        outcomes.sort_by_key(|(ordinal, _)| *ordinal);
        // Apply this chunk in original page order, freeing originals.
        for (ordinal, outcome) in outcomes {
            let index = page_indices[ordinal];
            match outcome.result {
                Ok(new_bytes) => {
                    for warning in outcome.warnings {
                        stats.record_warning(warning);
                    }
                    if outcome.resized {
                        stats.resized += 1;
                    }
                    if outcome.grayscaled {
                        stats.grayscale += 1;
                    }
                    entries[index].1 = new_bytes;
                    entries[index].0 = target_names[ordinal].clone();
                    stats.images += 1;
                }
                Err(err) => {
                    // NR2-10: keep a short reason instead of discarding it.
                    let detail = format!("{err:#}");
                    let detail: String = detail.chars().take(200).collect();
                    stats.record_warning(NuframeError::PageSkippedWithReason {
                        name: page_names[ordinal].clone(),
                        detail,
                    });
                    remove.insert(index);
                }
            }
        }
        ordinal_start = ordinal_end;
    }
    stats.finish_warnings();
    if !remove.is_empty() {
        let mut i = 0usize;
        entries.retain(|_| {
            let keep = !remove.contains(&i);
            i += 1;
            keep
        });
    }
    sort_entries_natural(entries);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_count_caps_when_one_page_is_huge() {
        let huge = PAGE_WORKER_BUDGET_BYTES;
        let total = huge.saturating_add(50 * 1024 * 1024);
        assert_eq!(page_worker_count_bounded(51, total, huge), 1);
        assert_eq!(page_worker_count_bounded(1, total, huge), 1);
    }
}
