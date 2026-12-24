//! Wave 3 audit tests: NR-06 (name pre-filter / memory), NR-10
//! (bounded parallel deterministic conversion), NR-17 (preview parity,
//! log cap).

use image::ImageEncoder;
use nuframe_comic_optimizer::{
    app::console::{trim_log_lines, LogKind, LogLine, MAX_LOG_LINES},
    archive::{
        is_name_filtered_entry, read_zip_entries_with_limits_filtered, scrub_and_flatten_entries,
    },
    i18n::Language,
    imaging::{convert_image_entries, page_worker_count, MAX_PAGE_WORKERS},
    types::{Entry, Settings, Stats, DEFAULT_MAX_HEIGHT, DEFAULT_MAX_WIDTH},
};
use std::io::Write;

fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = zip::ZipWriter::new(file);
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in entries {
        writer.start_file(*name, opts).unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap();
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
fn nr06_junk_filtered_by_name_before_read_and_caps() {
    assert!(is_name_filtered_entry("__MACOSX/._page1.jpg"));
    assert!(is_name_filtered_entry("notes.txt"));
    assert!(!is_name_filtered_entry("page1.jpg"));
    assert!(!is_name_filtered_entry("ComicInfo.xml"));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("book.cbz");
    let page = png_page(7);
    let junk = vec![0u8; 4096];
    write_zip(
        &path,
        &[
            ("__MACOSX/._page1.png", &junk),
            ("readme.txt", &junk),
            ("page1.png", &page),
            ("ComicInfo.xml", b"<ComicInfo/>"),
        ],
    );
    // Total cap below junk size: unfiltered read must fail, filtered passes
    // and junk placeholders carry no bytes (memory ceiling, NR-06).
    assert!(read_zip_entries_with_limits_filtered(&path, 8192, 2048, false).is_err());
    let entries = read_zip_entries_with_limits_filtered(&path, 8192, 2048, true).unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries[0].1.is_empty() && entries[1].1.is_empty());
    assert_eq!(entries[2].1, page);
    // Scrub still counts the filtered placeholders.
    let (kept, junk_removed, non_images, _, comicinfo) =
        scrub_and_flatten_entries(entries, true, true);
    assert_eq!(kept.len(), 2);
    assert_eq!((junk_removed, non_images, comicinfo), (1, 1, 1));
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
fn nr17_preview_language_codes_match_rust() {
    let ts = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/preview/i18n.ts"))
        .unwrap();
    let mut ts_codes: Vec<&str> = ts
        .lines()
        .filter_map(|l| l.trim().strip_prefix("{ code: '"))
        .filter_map(|l| l.split('\'').next())
        .collect();
    ts_codes.sort_unstable();
    let mut rust_codes: Vec<&str> = Language::ALL.iter().map(|l| l.code()).collect();
    rust_codes.sort_unstable();
    assert_eq!(ts_codes.len(), 44);
    assert_eq!(ts_codes, rust_codes, "preview/Rust language drift (NR-17)");
}

#[test]
fn nr17_preview_default_dimensions_match_rust() {
    let ts = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/preview/nuframeEngine.ts"
    ))
    .unwrap();
    assert!(ts.contains(&format!("DEFAULT_MAX_WIDTH = {DEFAULT_MAX_WIDTH}")));
    assert!(ts.contains(&format!("DEFAULT_MAX_HEIGHT = {DEFAULT_MAX_HEIGHT}")));
}

#[test]
fn nr17_log_lines_capped() {
    let mut lines: Vec<LogLine> = (0..MAX_LOG_LINES + 50)
        .map(|i| LogLine {
            kind: LogKind::Info,
            text: i.to_string(),
            bold_range: None,
        })
        .collect();
    trim_log_lines(&mut lines);
    assert_eq!(lines.len(), MAX_LOG_LINES);
    assert_eq!(lines[0].text, "50");
}
