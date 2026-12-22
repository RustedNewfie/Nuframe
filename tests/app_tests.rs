use nuframe_comic_optimizer::{
    app::console::{display_file_name, format_compact_log_lines, format_summary_log_line},
    i18n::Language,
    types::{OutputFormat, Stats},
};
use std::path::Path;

#[test]
fn bundled_assets_and_licenses_exist() {
    for rel in [
        "assets/BitterPro-Regular.ttf",
        "assets/BitterPro-Bold.ttf",
        "assets/DejaVuSans.ttf",
        "assets/FONT-LICENSE.txt",
        "assets/LUCIDE-LICENSE.txt",
        "assets/icon.png",
        "assets/icon.ico",
        "assets/dmg_background.png",
        "assets/banner.png",
    ] {
        assert!(Path::new(rel).is_file(), "missing asset: {rel}");
    }
}

#[test]
fn compact_console_formats_filename_and_batch_summary() {
    assert_eq!(
        display_file_name(Path::new("/tmp/comic/issue1.cbz")),
        "issue1.cbz"
    );
    let stats = Stats {
        images: 24,
        resized: 20,
        flattened: 24,
        os_junk_removed: 2,
        non_images_removed: 1,
        grayscale: 0,
        issues: 0,
        cbr_zip_fallback: false,
        details: vec![],
    };
    let lines = format_compact_log_lines(
        Path::new("/tmp/comic/issue1.cbz"),
        Some(10_000_000),
        Some(4_000_000),
        &stats,
        OutputFormat::Jpeg,
        Language::En,
    );
    assert!(lines[0].text.contains("issue1.cbz"));
    assert!(lines[0].text.contains("10.00→4.00 MB (+60.0%)"));

    let summary = format_summary_log_line(2, 2, 20_000_000, 8_000_000, Language::En);
    assert_eq!(
        summary.text,
        "2 out of 2 successfully converted - Saved 12.00 MB (60.0%)"
    );
}
