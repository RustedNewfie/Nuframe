use image::{DynamicImage, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    error::NuframeError,
    imaging::{apply_eink_grayscale, convert_image_entries, encode_image, resize_if_needed},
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
        NuframeError::PageSkipped { name } if name == "bad.gif"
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
