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
    assert!(dry.output_path.is_none());
    assert_eq!(dry.stats.images, 1);
    assert_eq!(dry.stats.resized, 1);
    assert_eq!(dry.stats.flattened, 1);
    assert_eq!(dry.stats.os_junk_removed, 1);
    assert_eq!(dry.stats.non_images_removed, 1);
    assert!(!out_dir.join("sample.cbz").exists());

    let real = process_comic(&src, Some(&out_dir), settings, false).unwrap();
    let real_path = real.output_path.expect("convert must return output path");
    assert!(real_path.exists());
    let written = read_comic_entries(&real_path).unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].0, "page_01.jpg");
    let decoded = image::load_from_memory(&written[0].1).unwrap();
    assert!(matches!(decoded, DynamicImage::ImageRgb8(_)));
    assert!(decoded.width() <= 800 && decoded.height() <= 1280);
}

#[test]
fn cross_extension_collisions_do_not_drop_pages() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("collide.cbz");
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();

    let entries = vec![
        ("ch1/001.png".into(), make_png(200, 300), false),
        ("ch2/001.jpg".into(), make_png(200, 300), false),
    ];
    write_zip_max_compression(&src, &entries).unwrap();

    let res = process_comic(
        &src,
        Some(&out_dir),
        Settings {
            format: OutputFormat::Jpeg,
            flatten_to_root: true,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    let out_path = res.output_path.expect("output path");
    let written = read_comic_entries(&out_path).unwrap();
    let names: Vec<&str> = written.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, vec!["001.jpg", "001_1.jpg"]);
}

#[test]
fn non_default_toggles_preserve_subfolders_and_non_images() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("preserve.cbz");
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();

    let entries = vec![
        ("ch1/001.png".into(), make_png(200, 300), false),
        ("ch1/001.jpg".into(), make_png(200, 300), false),
        ("ch1/ComicInfo.xml".into(), b"<ComicInfo/>".to_vec(), false),
        (".DS_Store".into(), b"junk".to_vec(), false),
    ];
    write_zip_max_compression(&src, &entries).unwrap();

    let res = process_comic(
        &src,
        Some(&out_dir),
        Settings {
            format: OutputFormat::Jpeg,
            remove_os_junk: false,
            flatten_to_root: false,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    assert_eq!(res.stats.flattened, 0);
    assert_eq!(res.stats.os_junk_removed, 0);
    assert_eq!(res.stats.non_images_removed, 0);
    let out_path = res.output_path.expect("output path");
    let written = read_comic_entries(&out_path).unwrap();
    let names: Vec<&str> = written.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec![
            ".DS_Store",
            "ch1/001.jpg",
            "ch1/001_1.jpg",
            "ch1/ComicInfo.xml"
        ]
    );
}

#[test]
fn corrupt_archive_and_corrupt_image_return_errors() {
    let tmp = TempDir::new().unwrap();
    let corrupt_zip = tmp.path().join("broken.cbz");
    std::fs::write(&corrupt_zip, b"not a zip archive").unwrap();
    assert!(process_comic(&corrupt_zip, None, Settings::default(), true).is_err());

    let bad_img_zip = tmp.path().join("bad_img.cbz");
    write_zip_max_compression(
        &bad_img_zip,
        &[("001.png".into(), b"corrupt".to_vec(), false)],
    )
    .unwrap();
    assert!(process_comic(&bad_img_zip, None, Settings::default(), true).is_err());
}

#[test]
fn zero_page_archive_fails_without_writing_output() {
    // NR-02
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("empty.cbz");
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    write_zip_max_compression(
        &src,
        &[
            ("readme.txt".into(), b"hi".to_vec(), false),
            (".DS_Store".into(), b"junk".to_vec(), false),
        ],
    )
    .unwrap();
    for dry_run in [true, false] {
        let err = process_comic(&src, Some(&out_dir), Settings::default(), dry_run)
            .expect_err("zero-page archive must fail");
        assert!(
            err.to_string().contains("No convertible image pages"),
            "{err}"
        );
    }
    assert_eq!(std::fs::read_dir(&out_dir).unwrap().count(), 0);
}

#[test]
fn natural_page_order_and_comicinfo_preserved_by_default() {
    // NR-03 + NR-04
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("order.cbz");
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let entries = vec![
        ("10.png".into(), make_png(50, 60), false),
        ("2.png".into(), make_png(50, 60), false),
        ("001a.png".into(), make_png(50, 60), false),
        ("1.png".into(), make_png(50, 60), false),
        (
            "meta/comicinfo.XML".into(),
            b"<ComicInfo><Series>X</Series></ComicInfo>".to_vec(),
            false,
        ),
        ("notes.txt".into(), b"trash".to_vec(), false),
    ];
    write_zip_max_compression(&src, &entries).unwrap();
    let res = process_comic(&src, Some(&out_dir), Settings::default(), false).unwrap();
    assert_eq!(res.stats.comicinfo_preserved, 1);
    assert_eq!(res.stats.non_images_removed, 1);
    let written = read_comic_entries(&res.output_path.unwrap()).unwrap();
    let names: Vec<&str> = written.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec!["1.jpg", "001a.jpg", "2.jpg", "10.jpg", "comicinfo.XML"]
    );
    assert!(written[4].1.windows(6).any(|w| w == b"Series"));
}

#[test]
fn process_comic_rejects_directory_and_missing_paths() {
    let tmp = TempDir::new().unwrap();
    assert!(process_comic(tmp.path(), None, Settings::default(), true).is_err());
    assert!(process_comic(
        &tmp.path().join("missing.cbz"),
        None,
        Settings::default(),
        false
    )
    .is_err());
}

#[test]
fn process_comic_fails_fast_when_output_dir_is_missing() {
    let tmp = TempDir::new().unwrap();
    let src = tmp.path().join("corrupt.cbz");
    std::fs::write(&src, b"not-a-zip").unwrap();
    let missing_out = tmp.path().join("does-not-exist");

    let err = process_comic(&src, Some(&missing_out), Settings::default(), false)
        .expect_err("missing output dir must fail before reading archive");
    assert!(
        err.to_string().contains("Output directory is not writable"),
        "expected fast output dir error, got: {err}"
    );
}
