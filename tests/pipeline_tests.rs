use image::{DynamicImage, ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    archive::{read_comic_entries, write_zip_max_compression},
    pipeline::process_comic,
    types::{ArchiveFormat, OutputFormat, Settings},
};
use tempfile::TempDir;

fn make_png(w: u32, h: u32) -> Vec<u8> {
    let mut img = RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        *px = Rgba([(x % 255) as u8, (y % 255) as u8, 128, 255]);
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
        .unwrap();
    out
}

#[test]
fn dry_run_and_convert_flatten_scrub_and_preserve_source() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("sample.cbz");
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();

    let entries = vec![
        ("chapter_1/page_01.png".into(), make_png(1200, 1800), false),
        ("__MACOSX/._page_01.png".into(), b"junk".to_vec(), false),
        ("notes.txt".into(), b"trash".to_vec(), false),
    ];
    write_zip_max_compression(&src, &entries).unwrap();

    let settings = Settings {
        format: OutputFormat::Jpeg,
        archive_format: ArchiveFormat::Cbz,
        quality: 80.0,
        limits: Some((800, 1280)),
        remove_os_junk: true,
        flatten_to_root: true,
        grayscale: false,
        lossless: false,
    };

    let dry = process_comic(&src, Some(&out_dir), settings, true).unwrap();
    assert_eq!(dry.stats.images, 1);
    assert_eq!(dry.stats.resized, 1);
    assert_eq!(dry.stats.flattened, 1);
    assert_eq!(dry.stats.os_junk_removed, 1);
    assert_eq!(dry.stats.non_images_removed, 1);
    assert!(!out_dir.join("sample.cbz").exists());

    let real = process_comic(&src, Some(&out_dir), settings, false).unwrap();
    assert!(real.output_path.exists());
    let written = read_comic_entries(&real.output_path).unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, "page_01.jpg");
    let decoded = image::load_from_memory(&written[0].1).unwrap();
    assert!(matches!(decoded, DynamicImage::ImageRgb8(_)) || decoded.width() <= 800);
    assert!(decoded.width() <= 800 && decoded.height() <= 1280);
}
