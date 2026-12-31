use image::{DynamicImage, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    error::NuframeError,
    imaging::{
        apply_eink_grayscale, convert_image_entries, encode_image, is_animated_image,
        resize_if_needed, tiff_page_count, MAX_WEBP_DIMENSION,
    },
    types::{OutputFormat, Settings, Stats},
};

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
    use image::{ExtendedColorType, ImageEncoder};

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
