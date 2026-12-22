use image::{DynamicImage, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    imaging::{apply_eink_grayscale, encode_image, resize_if_needed},
    types::{OutputFormat, Settings},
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
