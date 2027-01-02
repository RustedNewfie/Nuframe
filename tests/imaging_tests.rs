use image::{DynamicImage, ImageEncoder, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    error::NuframeError,
    imaging::{
        apply_eink_grayscale, convert_image_entries, convert_image_entries_with_progress,
        decode_image_with_limits, encode_image, gif_frame_count, is_animated_image,
        is_convertible_image, page_worker_count, plan_conversion_chunk, resize_if_needed,
        tiff_page_count, MAX_PAGE_WORKERS, MAX_WEBP_DIMENSION, PAGE_WORKER_BUDGET_BYTES,
    },
    types::{Entry, OutputFormat, Settings, Stats},
};
use std::sync::atomic::AtomicBool;

#[test]
fn eink_grayscale_quantizes_to_four_levels_and_preserves_alpha() {
    let mut img = RgbaImage::new(4, 1);
    img.put_pixel(0, 0, Rgba([10, 10, 10, 200]));
    img.put_pixel(1, 0, Rgba([90, 90, 90, 150]));
    img.put_pixel(2, 0, Rgba([175, 175, 175, 100]));
    img.put_pixel(3, 0, Rgba([250, 250, 250, 50]));

    let out = apply_eink_grayscale(DynamicImage::ImageRgba8(img)).to_rgba8();
    assert_eq!(out.get_pixel(0, 0).0, [0, 0, 0, 200]);
    assert_eq!(out.get_pixel(1, 0).0, [85, 85, 85, 150]);
    assert_eq!(out.get_pixel(2, 0).0, [170, 170, 170, 100]);
    assert_eq!(out.get_pixel(3, 0).0, [255, 255, 255, 50]);
}

#[test]
fn resize_keeps_smaller_images_untouched() {
    let small = DynamicImage::ImageRgba8(RgbaImage::new(400, 600));
    let (out, resized) = resize_if_needed(small, Some((800, 1280)));
    assert!(!resized);
    assert_eq!((out.width(), out.height()), (400, 600));

    let large = DynamicImage::ImageRgba8(RgbaImage::new(1600, 2400));
    let (out_large, resized_large) = resize_if_needed(large, Some((800, 1280)));
    assert!(resized_large);
    assert!(out_large.width() <= 800 && out_large.height() <= 1280);
}

#[test]
fn jpeg_composites_transparency_onto_white() {
    let mut img = RgbaImage::new(2, 2);
    for px in img.pixels_mut() {
        *px = Rgba([0, 0, 0, 0]);
    }
    let bytes = encode_image(
        &DynamicImage::ImageRgba8(img),
        Settings {
            format: OutputFormat::Jpeg,
            quality: 90.0,
            ..Settings::default()
        },
    )
    .expect("JPEG encode must succeed");
    let decoded = image::load_from_memory(&bytes)
        .expect("JPEG decode")
        .to_rgb8();
    let p = decoded.get_pixel(0, 0);
    assert!(p[0] > 240 && p[1] > 240 && p[2] > 240);
}

#[test]
fn png_best_drops_alpha_and_uses_gray8_for_grayscale() {
    // NR-09: PNG IHDR color type at byte 25 (0=gray, 2=RGB, 4=LA, 6=RGBA).
    let settings = Settings {
        format: OutputFormat::Png,
        ..Settings::default()
    };
    let mut gray = RgbaImage::new(8, 8);
    for px in gray.pixels_mut() {
        *px = Rgba([120, 120, 120, 255]);
    }
    let bytes = encode_image(&DynamicImage::ImageRgba8(gray), settings).unwrap();
    assert_eq!(bytes[25], 0, "opaque grayscale must be gray8");

    let mut color = RgbaImage::new(8, 8);
    for px in color.pixels_mut() {
        *px = Rgba([200, 40, 40, 255]);
    }
    let bytes = encode_image(&DynamicImage::ImageRgba8(color), settings).unwrap();
    assert_eq!(bytes[25], 2, "opaque color must be RGB8");

    let mut alpha_gray = RgbaImage::new(8, 8);
    for px in alpha_gray.pixels_mut() {
        *px = Rgba([90, 90, 90, 128]);
    }
    let bytes = encode_image(&DynamicImage::ImageRgba8(alpha_gray), settings).unwrap();
    assert_eq!(bytes[25], 4, "grayscale+alpha must be LA8");

    let mut alpha_color = RgbaImage::new(8, 8);
    for px in alpha_color.pixels_mut() {
        *px = Rgba([10, 200, 40, 128]);
    }
    let bytes = encode_image(&DynamicImage::ImageRgba8(alpha_color), settings).unwrap();
    assert_eq!(bytes[25], 6, "color+alpha stays RGBA8");
    assert!(image::load_from_memory(&bytes).is_ok());
}

#[test]
fn corrupt_animated_gif_does_not_emit_animated_warning() {
    // AUD-05: a truncated two-frame GIF must report only PageSkipped.
    let mut bad_gif = Vec::new();
    bad_gif.extend_from_slice(b"GIF89a");
    bad_gif.extend_from_slice(&[1, 0, 1, 0, 0x00, 0, 0]);
    // Frame 1 descriptor (truncated payload)
    bad_gif.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 1, 0, 0]);
    // Frame 2 descriptor (truncated)
    bad_gif.extend_from_slice(&[0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]);
    let mut entries = vec![("bad.gif".to_string(), bad_gif, false)];
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert!(entries.is_empty());
    assert_eq!(stats.issues, 1);
    assert_eq!(stats.warnings.len(), 1);
    assert!(matches!(
        &stats.warnings[0],
        NuframeError::PageSkippedWithReason { name, .. } if name == "bad.gif"
    ));
}

#[test]
fn webp_quality_clamps_out_of_range_values() {
    // AUD-18
    let img = DynamicImage::ImageRgba8(RgbaImage::new(4, 4));
    for quality in [-5.0_f32, 0.0, 100.0, 150.0] {
        let bytes = encode_image(
            &img,
            Settings {
                format: OutputFormat::Webp,
                quality,
                lossless: false,
                ..Settings::default()
            },
        )
        .expect("WebP encode with clamped quality must succeed");
        assert!(image::load_from_memory(&bytes).is_ok());
    }
}

#[test]
fn encode_image_sanitizes_non_finite_quality() {
    // RV-10: NaN/Infinity quality falls back to DEFAULT_QUALITY instead of casting to 0.
    let rgba = DynamicImage::ImageRgba8(RgbaImage::new(4, 4));
    let rgb = DynamicImage::ImageRgb8(image::RgbImage::new(4, 4));
    for quality in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for format in [OutputFormat::Jpeg, OutputFormat::Webp] {
            for img in [&rgba, &rgb] {
                let bytes = encode_image(
                    img,
                    Settings {
                        format,
                        quality,
                        lossless: false,
                        ..Settings::default()
                    },
                )
                .expect("non-finite quality must encode safely");
                assert!(image::load_from_memory(&bytes).is_ok());
            }
        }
    }
}

#[test]
fn is_animated_image_requires_full_vp8x_chunk() {
    // RV-05: a VP8X chunk with len < 10 must not read trailing bytes as animation flags.
    let mut webp = b"RIFF\x16\x00\x00\x00WEBPVP8X".to_vec();
    webp.extend_from_slice(&4u32.to_le_bytes()); // len = 4 (< 10)
    webp.extend_from_slice(&[0x02, 0x00, 0x00, 0x00]); // flag byte has 0x02 set
    webp.extend_from_slice(b"VP8 \x00\x00\x00\x00");
    assert!(!is_animated_image(&webp));
}

#[test]
fn tiff_page_count_breaks_on_self_looping_ifd() {
    // RV-16: an IFD whose next offset equals itself must report 1 page, not 2.
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&8u32.to_le_bytes()); // IFD at offset 8
    tiff.extend_from_slice(&0u16.to_le_bytes()); // 0 entries
    tiff.extend_from_slice(&8u32.to_le_bytes()); // next IFD loops back to 8
    assert_eq!(tiff_page_count(&tiff), 1);
}

#[test]
fn luma_and_luma_alpha_preserve_direct_encoding_and_eink_levels() {
    let mut la = image::GrayAlphaImage::new(4, 1);
    la.put_pixel(0, 0, image::LumaA([10, 200]));
    la.put_pixel(1, 0, image::LumaA([90, 150]));
    la.put_pixel(2, 0, image::LumaA([175, 100]));
    la.put_pixel(3, 0, image::LumaA([250, 255]));

    let quantized = apply_eink_grayscale(DynamicImage::ImageLumaA8(la));
    let DynamicImage::ImageLumaA8(ref la_out) = quantized else {
        panic!("expected ImageLumaA8 variant without RGBA promotion");
    };
    assert_eq!(la_out.get_pixel(0, 0).0, [0, 200]);
    assert_eq!(la_out.get_pixel(1, 0).0, [85, 150]);
    assert_eq!(la_out.get_pixel(2, 0).0, [170, 100]);
    assert_eq!(la_out.get_pixel(3, 0).0, [255, 255]);

    let png_translucent = encode_image(
        &quantized,
        Settings {
            format: OutputFormat::Png,
            ..Settings::default()
        },
    )
    .unwrap();
    assert_eq!(
        png_translucent[25], 4,
        "translucent LumaA8 must encode as LA8"
    );

    let opaque_la = DynamicImage::ImageLumaA8(image::GrayAlphaImage::from_pixel(
        4,
        4,
        image::LumaA([85, 255]),
    ));
    let png_opaque = encode_image(
        &opaque_la,
        Settings {
            format: OutputFormat::Png,
            ..Settings::default()
        },
    )
    .unwrap();
    assert_eq!(png_opaque[25], 0, "opaque LumaA8 must compact to L8");

    let luma8 = DynamicImage::ImageLuma8(image::GrayImage::from_pixel(4, 4, image::Luma([170])));
    let jpeg_bytes = encode_image(
        &luma8,
        Settings {
            format: OutputFormat::Jpeg,
            quality: 85.0,
            ..Settings::default()
        },
    )
    .unwrap();
    assert!(image::load_from_memory(&jpeg_bytes).is_ok());
}

#[test]
fn valid_two_frame_gif_emits_animated_first_frame_warning() {
    let gif: Vec<u8> = vec![
        0x47, 0x49, 0x46, 0x38, 0x39, 0x61, 0x01, 0x00, 0x01, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00,
        0x00, 0xff, 0xff, 0xff, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
        0x02, 0x44, 0x01, 0x00, 0x2c, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02,
        0x02, 0x44, 0x01, 0x00, 0x3b,
    ];
    assert!(is_animated_image(&gif));

    let mut entries = vec![("anim.gif".to_string(), gif, false)];
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(entries.len(), 1);
    assert!(stats
        .warnings
        .iter()
        .any(|w| matches!(w, NuframeError::AnimatedFirstFrame { name } if name == "anim.gif")));
}

#[test]
fn icc_profile_and_multipage_tiff_emit_expected_warnings() {
    use image::ExtendedColorType;

    fn crc32_ieee(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    let mut base_png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut base_png)
        .write_image(&[128u8, 128, 128], 1, 1, ExtendedColorType::Rgb8)
        .unwrap();
    // Inject an iCCP chunk immediately after PNG signature + IHDR (33 bytes).
    let mut iccp_payload = Vec::from(&b"sRGB\0\0"[..]);
    iccp_payload.extend_from_slice(&[120, 156, 203, 76, 78, 6, 0, 2, 103, 1, 48]);
    let mut chunk_crc_input = Vec::from(&b"iCCP"[..]);
    chunk_crc_input.extend_from_slice(&iccp_payload);
    let mut png_with_icc = Vec::new();
    png_with_icc.extend_from_slice(&base_png[..33]);
    png_with_icc.extend_from_slice(&(iccp_payload.len() as u32).to_be_bytes());
    png_with_icc.extend_from_slice(&chunk_crc_input);
    png_with_icc.extend_from_slice(&crc32_ieee(&chunk_crc_input).to_be_bytes());
    png_with_icc.extend_from_slice(&base_png[33..]);

    // Minimal valid 2-IFD baseline 1x1 Luma8 uncompressed TIFF.
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II");
    tiff.extend_from_slice(&42u16.to_le_bytes());
    tiff.extend_from_slice(&10u32.to_le_bytes()); // IFD0 offset
    tiff.extend_from_slice(&[128u8, 0u8]); // offset 8: 1px strip + pad
    let write_ifd = |buf: &mut Vec<u8>, next_ifd: u32| {
        let tags: [(u16, u16, u32, u32); 8] = [
            (256, 3, 1, 1), // ImageWidth
            (257, 3, 1, 1), // ImageLength
            (258, 3, 1, 8), // BitsPerSample
            (259, 3, 1, 1), // Compression = None
            (262, 3, 1, 1), // Photometric = BlackIsZero
            (273, 4, 1, 8), // StripOffsets = 8
            (278, 3, 1, 1), // RowsPerStrip
            (279, 4, 1, 1), // StripByteCounts = 1
        ];
        buf.extend_from_slice(&(tags.len() as u16).to_le_bytes());
        for (tag, typ, count, val) in tags {
            buf.extend_from_slice(&tag.to_le_bytes());
            buf.extend_from_slice(&typ.to_le_bytes());
            buf.extend_from_slice(&count.to_le_bytes());
            buf.extend_from_slice(&val.to_le_bytes());
        }
        buf.extend_from_slice(&next_ifd.to_le_bytes());
    };
    let ifd1_offset = 10u32 + 2 + 8 * 12 + 4;
    write_ifd(&mut tiff, ifd1_offset);
    write_ifd(&mut tiff, 0);
    assert_eq!(tiff_page_count(&tiff), 2);

    let mut entries = vec![
        ("icc.png".to_string(), png_with_icc, false),
        ("pages.tif".to_string(), tiff, false),
    ];
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(entries.len(), 2);
    assert!(stats
        .warnings
        .iter()
        .any(|w| matches!(w, NuframeError::IccProfileDropped { name } if name == "icc.png")));
    assert!(stats
        .warnings
        .iter()
        .any(|w| matches!(w, NuframeError::MultiPageFirstPage { name } if name == "pages.tif")));
}

#[test]
fn luma8_webp_encodes_cleanly_and_jpeg_alpha_math_is_exact() {
    let luma = DynamicImage::ImageLuma8(image::GrayImage::from_pixel(8, 8, image::Luma([170])));
    let webp_bytes = encode_image(
        &luma,
        Settings {
            format: OutputFormat::Webp,
            lossless: true,
            ..Settings::default()
        },
    )
    .expect("Luma8 WebP encode must succeed");
    assert!(image::load_from_memory(&webp_bytes).is_ok());

    let mut semi = RgbaImage::new(2, 1);
    semi.put_pixel(0, 0, Rgba([0, 0, 0, 0]));
    semi.put_pixel(1, 0, Rgba([100, 150, 200, 255]));
    let jpeg_bytes = encode_image(
        &DynamicImage::ImageRgba8(semi),
        Settings {
            format: OutputFormat::Jpeg,
            quality: 95.0,
            ..Settings::default()
        },
    )
    .expect("JPEG alpha composite must succeed");
    let decoded = image::load_from_memory(&jpeg_bytes).unwrap().to_rgb8();
    let white = decoded.get_pixel(0, 0);
    assert!(white[0] > 240 && white[1] > 240 && white[2] > 240);
}

#[test]
fn webp_rejects_oversized_dimensions_and_truncated_vp8x_is_safe() {
    let oversized = DynamicImage::ImageRgb8(image::RgbImage::new(MAX_WEBP_DIMENSION + 1, 1));
    let err = encode_image(
        &oversized,
        Settings {
            format: OutputFormat::Webp,
            ..Settings::default()
        },
    )
    .expect_err("WebP dimension above 16383 must be rejected");
    assert!(err.to_string().contains("exceed format limit"), "{err}");

    // RIFF....WEBP + VP8X header (8 bytes) + only 1 flag byte (truncated payload).
    let mut truncated_vp8x = Vec::new();
    truncated_vp8x.extend_from_slice(b"RIFF");
    truncated_vp8x.extend_from_slice(&13u32.to_le_bytes());
    truncated_vp8x.extend_from_slice(b"WEBP");
    truncated_vp8x.extend_from_slice(b"VP8X");
    truncated_vp8x.extend_from_slice(&10u32.to_le_bytes());
    truncated_vp8x.push(0x02); // animation flag set, but 9 bytes missing
    assert!(!is_animated_image(&truncated_vp8x));
}

fn jpeg_bytes(w: u32, h: u32) -> Vec<u8> {
    let img = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30])));
    let mut out = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut out),
        image::ImageFormat::Jpeg,
    )
    .unwrap();
    out
}

fn jpeg_with_exif_orientation(orientation: u16) -> Vec<u8> {
    let base = jpeg_bytes(8, 4);
    // APP1 segment: "Exif\0\0" + little-endian TIFF, one IFD entry
    // (tag 0x0112 Orientation, SHORT, count 1).
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0\x08\0\0\0");
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&0u32.to_le_bytes());
    let mut app1 = Vec::new();
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    let seg_len = (app1.len() + 2) as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&base[..2]); // SOI
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(&app1);
    out.extend_from_slice(&base[2..]);
    out
}

fn png_page(seed: u8) -> Vec<u8> {
    let img = image::RgbImage::from_fn(16, 16, |x, y| {
        image::Rgb([seed.wrapping_add(x as u8), seed.wrapping_add(y as u8), seed])
    });
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}

#[test]
fn exif_orientation_applied_to_pages() {
    // Orientation 6 = rotate 90 CW: 8x4 stored becomes 4x8 displayed.
    let mut entries = vec![("001.jpg".into(), jpeg_with_exif_orientation(6), false)];
    let mut stats = Stats::default();
    convert_image_entries(
        &mut entries,
        Settings {
            limits: None,
            ..Settings::default()
        },
        &mut stats,
    )
    .unwrap();
    assert_eq!(stats.images, 1);
    let decoded = image::load_from_memory(&entries[0].1).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (4, 8));
}

#[test]
fn animated_and_multipage_detection() {
    // Two-frame GIF via the image crate encoder.
    let mut gif = Vec::new();
    {
        let frame = |v: u8| {
            image::Frame::new(image::RgbaImage::from_pixel(
                4,
                4,
                image::Rgba([v, v, v, 255]),
            ))
        };
        let mut enc = image::codecs::gif::GifEncoder::new(&mut gif);
        enc.encode_frames([frame(10), frame(200)]).unwrap();
    }
    assert_eq!(gif_frame_count(&gif), 2);
    let mut entries = vec![("001.gif".into(), gif, false)];
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert!(stats
        .warnings
        .iter()
        .any(|w| matches!(w, NuframeError::AnimatedFirstFrame { .. })));

    // Synthetic APNG header (acTL before IDAT) and animated WebP chunk.
    let mut apng = b"\x89PNG\r\n\x1a\n".to_vec();
    apng.extend_from_slice(&8u32.to_be_bytes());
    apng.extend_from_slice(b"acTL");
    apng.extend_from_slice(&[0u8; 12]);
    assert!(is_animated_image(&apng));
    let mut webp = b"RIFF\x10\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0".to_vec();
    webp.extend_from_slice(&[0u8; 6]);
    assert!(is_animated_image(&webp));
    assert!(!is_animated_image(&jpeg_bytes(4, 4)));

    // Synthetic 2-IFD TIFF header.
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0\x08\0\0\0"); // first IFD at 8
    tiff.extend_from_slice(&0u16.to_le_bytes()); // 0 entries
    tiff.extend_from_slice(&14u32.to_le_bytes()); // next IFD at 14
    tiff.extend_from_slice(&0u16.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff_page_count(&tiff), 2);
    assert_eq!(tiff_page_count(&jpeg_bytes(4, 4)), 0);
}

#[test]
fn cancel_and_progress_are_per_page() {
    let mut entries: Vec<_> = (1..=3)
        .map(|i| (format!("00{i}.jpg"), jpeg_bytes(8, 8), false))
        .collect();
    let cancel = AtomicBool::new(true);
    let mut stats = Stats::default();
    let err = convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&cancel),
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::Cancelled)
    ));
    assert_eq!(stats.images, 0);

    // Retry on the SAME entries: a cancelled conversion must leave
    // page buffers intact, not drain them.
    let seen = std::sync::Mutex::new(Vec::new());
    let report = |done: usize, total: usize| seen.lock().unwrap().push((done, total));
    let mut stats = Stats::default();
    convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&AtomicBool::new(false)),
        Some(&report),
    )
    .unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![(1, 3), (2, 3), (3, 3)]);
    assert_eq!(stats.images, 3);
}

#[test]
fn image_header_scanners_handle_overflowing_chunk_lengths() {
    // PNG with u32::MAX chunk length (must not overflow pos + len + 12).
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&u32::MAX.to_be_bytes());
    png.extend_from_slice(b"XXXX");
    assert!(!is_animated_image(&png));

    // WebP with u32::MAX chunk length (must not overflow len + (len % 2) + 8).
    let mut webp = b"RIFF\x10\0\0\0WEBPVP8X".to_vec();
    webp.extend_from_slice(&u32::MAX.to_le_bytes());
    webp.extend_from_slice(&[0u8; 8]);
    assert!(!is_animated_image(&webp));

    // TIFF with crafted huge IFD offset and huge entry count.
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&(u32::MAX - 1).to_le_bytes());
    assert_eq!(tiff_page_count(&tiff), 0);

    let mut tiff_huge_count = b"II*\0\x08\0\0\0".to_vec();
    tiff_huge_count.extend_from_slice(&u16::MAX.to_le_bytes());
    assert_eq!(tiff_page_count(&tiff_huge_count), 1);
}

#[test]
fn dynamic_work_stealing_reports_monotonic_progress_on_mixed_sizes() {
    let mut entries: Vec<_> = (1..=6u32)
        .map(|i| (format!("00{i}.jpg"), jpeg_bytes(i * 12, i * 16), false))
        .collect();
    let seen = std::sync::Mutex::new(Vec::new());
    let report = |done: usize, total: usize| seen.lock().unwrap().push((done, total));
    let mut stats = Stats::default();
    convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&AtomicBool::new(false)),
        Some(&report),
    )
    .unwrap();
    let progress = seen.into_inner().unwrap();
    assert_eq!(
        progress,
        vec![(1, 6), (2, 6), (3, 6), (4, 6), (5, 6), (6, 6)]
    );
    assert_eq!(stats.images, 6);
}

#[test]
fn nr10_worker_count_bounded_by_cores_pages_and_budget() {
    assert_eq!(page_worker_count(0, 0), 1);
    assert_eq!(page_worker_count(1, 10), 1);
    assert!(page_worker_count(100, 100 * 1024) <= MAX_PAGE_WORKERS);
    // Huge pages: budget forces a single worker.
    assert_eq!(page_worker_count(100, 100 * 512 * 1024 * 1024), 1);
}

#[test]
fn nr10_parallel_conversion_is_deterministic() {
    let make = || -> Vec<Entry> {
        (1..=12u8)
            .map(|i| (format!("p{i}.png"), png_page(i * 17), false))
            .chain(std::iter::once((
                "ComicInfo.xml".to_string(),
                b"<ComicInfo/>".to_vec(),
                false,
            )))
            .collect()
    };
    let mut a = make();
    let mut stats_a = Stats::default();
    convert_image_entries(&mut a, Settings::default(), &mut stats_a).unwrap();
    let mut b = make();
    let mut stats_b = Stats::default();
    convert_image_entries(&mut b, Settings::default(), &mut stats_b).unwrap();
    assert_eq!(a, b, "parallel output must be byte-identical across runs");
    assert_eq!(stats_a.images, 12);
    assert_eq!(stats_b.images, 12);
    let names: Vec<&str> = a.iter().map(|e| e.0.as_str()).collect();
    assert_eq!(names.first().copied(), Some("ComicInfo.xml"));
    assert!(names.contains(&"p2.jpg") && names.contains(&"p10.jpg"));
}

#[test]
fn chunked_conversion_many_pages_deterministic() {
    // 40 small JPEG pages cross several conversion chunks by count of
    // outcomes applied incrementally; order/names stay deterministic.
    let img = image::RgbImage::from_pixel(16, 16, image::Rgb([200, 30, 30]));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    let mut entries: Vec<_> = (1..=40)
        .map(|i| (format!("{i:03}.jpg"), jpeg.clone(), false))
        .collect();
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(stats.images, 40);
    assert_eq!(entries.len(), 40);
    assert_eq!(entries[0].0, "001.jpg");
    assert_eq!(entries[39].0, "040.jpg");
}

#[test]
fn mislabeled_exr_page_is_skipped_not_decoded() {
    // NR2-08: EXR magic in a .jpg page; trimmed image features mean no
    // EXR decoder exists to run on it.
    let mut entries = vec![(
        "001.jpg".to_string(),
        vec![0x76, 0x2F, 0x31, 0x01, 0, 0, 0, 0],
        false,
    )];
    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([10, 10, 200]));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 8, 8, image::ExtendedColorType::Rgb8)
        .unwrap();
    entries.push(("002.jpg".to_string(), jpeg, false));
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(stats.images, 1);
    assert_eq!(stats.issues, 1);
}

#[test]
fn is_convertible_image_checks_extensions_case_and_stem() {
    for good in [
        "001.jpg",
        "001.JPEG",
        "ch1/001.png",
        "a.gif",
        "b.bmp",
        "c.tif",
        "d.tiff",
        "e.webp",
    ] {
        assert!(is_convertible_image(good), "expected convertible: {good}");
    }
    for bad in [
        "",
        "noext",
        ".png",
        "dir/.jpg",
        "page.",
        "notes.txt",
        "ComicInfo.xml",
    ] {
        assert!(!is_convertible_image(bad), "expected rejected: {bad}");
    }
}

#[test]
fn decode_image_with_limits_decodes_valid_and_rejects_corrupt() {
    let valid = jpeg_bytes(12, 10);
    let img = decode_image_with_limits(&valid).expect("valid jpeg must decode");
    assert_eq!((img.width(), img.height()), (12, 10));
    assert!(decode_image_with_limits(b"not an image").is_err());
}

#[test]
fn eink_grayscale_handles_rgb8_and_luma8_and_png_compacts_gray_rgb8() {
    let mut rgb = image::RgbImage::new(4, 1);
    rgb.put_pixel(0, 0, image::Rgb([10, 10, 10]));
    rgb.put_pixel(1, 0, image::Rgb([90, 90, 90]));
    rgb.put_pixel(2, 0, image::Rgb([175, 175, 175]));
    rgb.put_pixel(3, 0, image::Rgb([250, 250, 250]));
    let rgb_out = apply_eink_grayscale(DynamicImage::ImageRgb8(rgb)).to_rgb8();
    assert_eq!(rgb_out.get_pixel(0, 0).0, [0, 0, 0]);
    assert_eq!(rgb_out.get_pixel(1, 0).0, [85, 85, 85]);
    assert_eq!(rgb_out.get_pixel(2, 0).0, [170, 170, 170]);
    assert_eq!(rgb_out.get_pixel(3, 0).0, [255, 255, 255]);

    let mut luma = image::GrayImage::new(4, 1);
    luma.put_pixel(0, 0, image::Luma([10]));
    luma.put_pixel(1, 0, image::Luma([90]));
    luma.put_pixel(2, 0, image::Luma([175]));
    luma.put_pixel(3, 0, image::Luma([250]));
    let luma_out = apply_eink_grayscale(DynamicImage::ImageLuma8(luma));
    let DynamicImage::ImageLuma8(ref gray) = luma_out else {
        panic!("expected ImageLuma8 variant");
    };
    assert_eq!(gray.get_pixel(0, 0).0, [0]);
    assert_eq!(gray.get_pixel(1, 0).0, [85]);
    assert_eq!(gray.get_pixel(2, 0).0, [170]);
    assert_eq!(gray.get_pixel(3, 0).0, [255]);

    let settings = Settings {
        format: OutputFormat::Png,
        ..Settings::default()
    };
    let luma_png = encode_image(&luma_out, settings).unwrap();
    assert_eq!(luma_png[25], 0, "ImageLuma8 must encode as gray8");

    let gray_rgb = DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        4,
        4,
        image::Rgb([128, 128, 128]),
    ));
    let gray_rgb_png = encode_image(&gray_rgb, settings).unwrap();
    assert_eq!(gray_rgb_png[25], 0, "all-gray RGB8 must compact to gray8");
}

#[test]
fn animated_and_tiff_header_edge_cases() {
    // WebP ANIM and ANMF chunks are detected as animated; static VP8X is not.
    let mut anim = b"RIFF\x14\0\0\0WEBPVP8X\x0a\0\0\0\x00\0\0\0".to_vec();
    anim.extend_from_slice(&[0u8; 6]);
    assert!(!is_animated_image(&anim));
    anim.extend_from_slice(b"ANIM\x06\0\0\0\0\0\0\0\0\0");
    assert!(is_animated_image(&anim));

    let mut anmf = b"RIFF\x14\0\0\0WEBPVP8X\x0a\0\0\0\x00\0\0\0".to_vec();
    anmf.extend_from_slice(&[0u8; 6]);
    anmf.extend_from_slice(b"ANMF\x00\0\0\0");
    assert!(is_animated_image(&anmf));

    // PNG with IDAT before acTL returns false.
    let mut png_idat = b"\x89PNG\r\n\x1a\n".to_vec();
    png_idat.extend_from_slice(&0u32.to_be_bytes());
    png_idat.extend_from_slice(b"IDAT");
    png_idat.extend_from_slice(&0u32.to_be_bytes()); // CRC
    png_idat.extend_from_slice(&0u32.to_be_bytes());
    png_idat.extend_from_slice(b"acTL");
    assert!(!is_animated_image(&png_idat));

    // GIF87a single-frame with comment extension block (0x21).
    let gif87a: Vec<u8> = vec![
        b'G', b'I', b'F', b'8', b'7', b'a', 1, 0, 1, 0, 0x00, 0, 0, // header
        0x21, 0xFE, 2, b'h', b'i', 0, // comment extension
        0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 1, 0, 0, // 1 frame
        0x3B,
    ];
    assert_eq!(gif_frame_count(&gif87a), 1);
    assert!(!is_animated_image(&gif87a));
    assert_eq!(gif_frame_count(b"GIF"), 0);
    assert_eq!(gif_frame_count(b"not a gif header bytes"), 0);

    // Big-endian (MM) 2-IFD TIFF.
    let mut tiff_be = Vec::new();
    tiff_be.extend_from_slice(b"MM");
    tiff_be.extend_from_slice(&42u16.to_be_bytes());
    tiff_be.extend_from_slice(&8u32.to_be_bytes());
    tiff_be.extend_from_slice(&0u16.to_be_bytes());
    tiff_be.extend_from_slice(&14u32.to_be_bytes());
    tiff_be.extend_from_slice(&0u16.to_be_bytes());
    tiff_be.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(tiff_page_count(&tiff_be), 2);

    // TIFF negative cases: short, wrong magic (43), zero IFD offset.
    assert_eq!(tiff_page_count(b"II*\0"), 0);
    let mut bad_magic = b"II".to_vec();
    bad_magic.extend_from_slice(&43u16.to_le_bytes());
    bad_magic.extend_from_slice(&8u32.to_le_bytes());
    assert_eq!(tiff_page_count(&bad_magic), 0);
    assert_eq!(tiff_page_count(b"II*\0\0\0\0\0"), 0);
}

#[test]
fn plan_conversion_chunk_batches_high_res_and_clamps_huge() {
    let hi_res = 2400u64 * 3600 * 4;
    let estimates = vec![hi_res; 10];
    let (end, workers) = plan_conversion_chunk(&estimates, 0);
    assert!(end > 1 && end <= estimates.len(), "end={end}");
    assert!((1..=MAX_PAGE_WORKERS).contains(&workers));
    if std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        >= 2
    {
        assert!(
            workers >= 2,
            "expected parallel workers for 2400x3600 pages"
        );
    }

    let huge = vec![PAGE_WORKER_BUDGET_BYTES, hi_res];
    assert_eq!(plan_conversion_chunk(&huge, 0), (1, 1));
    assert_eq!(plan_conversion_chunk(&huge, 2), (2, 1));
}

#[test]
fn encode_jpeg_luma_alpha_composites_over_white() {
    let mut la = image::GrayAlphaImage::new(2, 1);
    la.put_pixel(0, 0, image::LumaA([0, 0])); // fully transparent -> white
    la.put_pixel(1, 0, image::LumaA([0, 255])); // opaque black -> black
    let settings = Settings {
        format: OutputFormat::Jpeg,
        quality: 95.0,
        ..Settings::default()
    };
    let encoded = encode_image(&DynamicImage::ImageLumaA8(la), settings).unwrap();
    assert!(encoded.starts_with(&[0xFF, 0xD8]));
    let decoded = decode_image_with_limits(&encoded).unwrap().to_luma8();
    assert!(decoded.get_pixel(0, 0)[0] >= 240);
    assert!(decoded.get_pixel(1, 0)[0] <= 15);
}
