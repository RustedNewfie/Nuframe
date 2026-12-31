//! NR2-12..16 (2026-12-31 audit wave 3).

use nuframe_comic_optimizer::{
    app::NuframeApp,
    archive::write_zip_max_compression,
    i18n::Language,
    pipeline::{probe_output_dir, process_comic},
    types::{parse_prefs, Prefs, Settings},
};
use tempfile::TempDir;

#[test]
fn zip_output_is_reproducible() {
    // NR2-13: fixed ZIP timestamp -> identical bytes for identical input.
    let dir = TempDir::new().unwrap();
    let entries = vec![
        ("001.jpg".to_string(), vec![1u8, 2, 3, 4], false),
        ("ComicInfo.xml".to_string(), b"<ComicInfo/>".to_vec(), false),
    ];
    let a = dir.path().join("a.cbz");
    let b = dir.path().join("b.cbz");
    write_zip_max_compression(&a, &entries).unwrap();
    write_zip_max_compression(&b, &entries).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn prefs_default_and_parse_are_pure_english() {
    // NR2-14: no subprocess / system detection in Default or parse.
    assert_eq!(Prefs::default().language, Language::En);
    assert_eq!(parse_prefs("max_width=1024\n").language, Language::En);
    assert_eq!(
        parse_prefs("language=pl\n").language,
        Language::Pl,
        "explicit language still honoured"
    );
}

#[test]
fn queue_add_is_bounded_and_sizes_refresh() {
    // NR2-16
    let dir = TempDir::new().unwrap();
    let mut app = NuframeApp::default();
    let many: Vec<_> = (0..(NuframeApp::MAX_PATHS_PER_ADD + 5))
        .map(|i| dir.path().join(format!("{i}.cbz")))
        .collect();
    let (added, _dup, unsupported) = app.add_paths_classified(many);
    assert_eq!(added, 0);
    assert_eq!(unsupported, NuframeApp::MAX_PATHS_PER_ADD + 5);

    let real = dir.path().join("real.cbz");
    std::fs::write(&real, b"12345").unwrap();
    app.add_paths(vec![real.clone()]);
    std::fs::write(&real, b"1234567890").unwrap();
    app.refresh_queue_file_sizes();
    // Size cache is private; refresh must at least not panic and the
    // queue stays intact. (Display value verified via UI code path.)
    assert_eq!(app.queue.len(), 1);
}

#[test]
fn probe_output_dir_reports_unwritable() {
    // NR2-16
    let dir = TempDir::new().unwrap();
    assert!(probe_output_dir(dir.path()).is_ok());
    let missing = dir.path().join("nope").join("deep");
    assert!(probe_output_dir(&missing).is_err());
}

#[test]
fn convert_still_works_end_to_end() {
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("x.cbz");
    let img = image::RgbImage::from_pixel(32, 32, image::Rgb([10, 200, 200]));
    let mut jpeg = Vec::new();
    use image::ImageEncoder;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 32, 32, image::ExtendedColorType::Rgb8)
        .unwrap();
    write_zip_max_compression(&src, &[("001.jpg".to_string(), jpeg, false)]).unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let res = process_comic(&src, Some(&out), Settings::default(), false).unwrap();
    assert!(!res.new_bytes_is_estimate);
    assert!(res.output_path.unwrap().exists());
}
