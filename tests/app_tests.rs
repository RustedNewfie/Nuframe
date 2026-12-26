use eframe::egui;
use nuframe_comic_optimizer::{
    app::console::{
        build_console_layout_job, display_file_name, format_compact_log_lines,
        format_summary_log_line, log_line_color, LogKind, LogLine,
    },
    i18n::Language,
    menu::MenuLabels,
    types::{OutputFormat, Stats},
};
use std::path::Path;

#[test]
fn bundled_assets_and_licenses_exist() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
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
        "assets/icons/about.png",
        "assets/icons/add_files.png",
        "assets/icons/book.png",
        "assets/icons/clear.png",
        "assets/icons/compress.png",
        "assets/icons/folder.png",
        "assets/icons/image_resizer.png",
        "assets/icons/layout.png",
        "assets/icons/preview.png",
        "assets/icons/settings.png",
        "assets/icons/sliders.png",
        "assets/icons/sparkles.png",
        "assets/icons/translate.png",
    ] {
        assert!(root.join(rel).is_file(), "missing asset: {rel}");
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
        comicinfo_preserved: 0,
        issues: 0,
        cbr_zip_fallback: false,
        details: vec![],
        warnings: vec![],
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

#[test]
fn console_layout_job_honors_colors_bold_range_and_utf8_safety() {
    let base_font = egui::FontId::new(12.0, egui::FontFamily::Monospace);
    let bold_font = egui::FontId::new(12.0, egui::FontFamily::Name("BitterBold".into()));
    let lines = vec![
        LogLine {
            kind: LogKind::Success,
            text: "✓ comic.cbz: 2.00→1.00 MB (+50.0%)".to_string(),
            bold_range: Some(15..38),
        },
        LogLine {
            kind: LogKind::Error,
            text: "✗ bad.cbz: →".to_string(),
            // Invalid mid-character UTF-8 range must fall back safely without panicking
            bold_range: Some(1..2),
        },
        LogLine {
            kind: LogKind::Info,
            text: "  note".to_string(),
            bold_range: Some(10..999),
        },
    ];
    let job = build_console_layout_job(&lines, false, base_font, bold_font.clone(), 400.0);
    assert_eq!(
        job.text,
        "✓ comic.cbz: 2.00→1.00 MB (+50.0%)\n✗ bad.cbz: →\n  note"
    );
    assert_eq!(job.wrap.max_width, 400.0);
    assert!(job.sections.iter().any(|s| s.format.font_id == bold_font
        && s.format.color == log_line_color(LogKind::Success, false)
        && &job.text[s.byte_range.start.0..s.byte_range.end.0] == "2.00→1.00 MB (+50.0%)"));
    assert!(job
        .sections
        .iter()
        .any(|s| s.format.color == log_line_color(LogKind::Error, false)));
    assert!(job
        .sections
        .iter()
        .any(|s| s.format.color == log_line_color(LogKind::Info, false)));
}

#[test]
fn menu_labels_localize_across_all_languages() {
    let en = MenuLabels::for_language(Language::En);
    assert_eq!(en.app_name, "Nuframe");
    assert_eq!(en.file, "File");
    assert_eq!(en.edit, "Edit");
    assert_eq!(en.about, "About Nuframe");
    assert_eq!(en.settings, "Settings...");
    assert_eq!(en.open, "Add comics...");

    for lang in Language::ALL {
        let labels = MenuLabels::for_language(lang);
        assert_eq!(labels.app_name, "Nuframe");
        assert!(!labels.file.is_empty());
        assert!(!labels.edit.is_empty());
        assert!(labels.about.contains("Nuframe"));
        assert!(labels.settings.ends_with("..."));
        assert!(labels.open.ends_with("..."));
        if lang != Language::En {
            assert_ne!(labels.about, en.about, "untranslated about for {:?}", lang);
            assert_ne!(
                labels.settings, en.settings,
                "untranslated settings for {:?}",
                lang
            );
        }
    }
}

#[test]
fn queue_remove_reset_output_and_canonical_dedup() {
    // NR-12
    use nuframe_comic_optimizer::app::NuframeApp;
    let dir = tempfile::TempDir::new().unwrap();
    let a = dir.path().join("a.cbz");
    let b = dir.path().join("b.cbz");
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();
    let mut app = NuframeApp::default();
    app.add_paths(vec![
        a.clone(),
        a.clone(),
        dir.path().join("./a.cbz"),
        b.clone(),
    ]);
    assert_eq!(app.queue.len(), 2, "canonical duplicates queued once");
    app.remove_queue_item(0);
    assert_eq!(app.queue, vec![b.clone()]);
    app.remove_queue_item(99); // no-op, must not panic
    assert_eq!(app.queue.len(), 1);
    app.output_dir = Some(dir.path().to_path_buf());
    app.reset_output_dir();
    assert!(app.output_dir.is_none());
}

#[test]
fn text_colors_meet_wcag_aa_contrast() {
    // NR-16
    use nuframe_comic_optimizer::app::theme::disabled_button_colors;
    fn lum(c: egui::Color32) -> f64 {
        let f = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn ratio(a: egui::Color32, b: egui::Color32) -> f64 {
        let (la, lb) = (lum(a), lum(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }
    for dark in [false, true] {
        let bg = if dark {
            egui::Color32::BLACK
        } else {
            egui::Color32::WHITE
        };
        for kind in [
            LogKind::Success,
            LogKind::Warning,
            LogKind::Error,
            LogKind::Info,
        ] {
            assert!(
                ratio(log_line_color(kind, dark), bg) >= 4.5,
                "{kind:?} dark={dark}"
            );
        }
        for (fg, bg) in disabled_button_colors(dark) {
            assert!(ratio(fg, bg) >= 4.5, "disabled dark={dark}");
        }
    }
}

#[test]
fn is_cancelled_error_matches_only_cancelled_variant() {
    // AUD-04
    use nuframe_comic_optimizer::{app::is_cancelled_error, error::NuframeError};
    let cancelled: anyhow::Error = NuframeError::Cancelled.into();
    let other: anyhow::Error = NuframeError::Generic {
        detail: "boom".into(),
    }
    .into();
    assert!(is_cancelled_error(&cancelled));
    assert!(!is_cancelled_error(&other));
}

#[test]
fn add_paths_counted_reports_unsupported_files() {
    // AUD-16
    use nuframe_comic_optimizer::app::NuframeApp;
    let dir = tempfile::TempDir::new().unwrap();
    let valid = dir.path().join("ok.cbz");
    let unsupported = dir.path().join("notes.txt");
    std::fs::write(&valid, b"x").unwrap();
    std::fs::write(&unsupported, b"x").unwrap();
    let mut app = NuframeApp::default();
    let skipped = app.add_paths_counted(vec![valid, unsupported]);
    assert_eq!(skipped, 1);
    assert_eq!(app.queue.len(), 1);
}

#[test]
fn format_compact_log_lines_warns_when_issues_present() {
    // RV-12: parity with web preview when s.issues > 0.
    let stats = Stats {
        images: 3,
        issues: 1,
        ..Stats::default()
    };
    let lines = format_compact_log_lines(
        Path::new("issue.cbz"),
        Some(1_000_000),
        Some(500_000),
        &stats,
        OutputFormat::Jpeg,
        Language::En,
    );
    assert_eq!(lines[0].kind, LogKind::Warning);
    assert!(
        lines[0].text.starts_with("⚠ "),
        "expected warning glyph, got: {}",
        lines[0].text
    );
}

#[test]
fn add_paths_counted_rejects_directory_with_comic_extension_and_dedups_segments() {
    use nuframe_comic_optimizer::app::NuframeApp;
    let dir = tempfile::TempDir::new().unwrap();
    let folder_cbz = dir.path().join("folder.cbz");
    std::fs::create_dir_all(&folder_cbz).unwrap();
    let sub = dir.path().join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    let real = dir.path().join("issue.cbz");
    std::fs::write(&real, b"x").unwrap();
    let dotdot = sub.join("..").join("issue.cbz");

    let mut app = NuframeApp::default();
    let skipped = app.add_paths_counted(vec![folder_cbz, real, dotdot]);
    assert_eq!(skipped, 1);
    assert_eq!(app.queue.len(), 1);
}

#[test]
fn run_batch_logs_mixed_results_and_summary() {
    use image::{ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
    use nuframe_comic_optimizer::{
        app::NuframeApp, archive::write_zip_max_compression, types::AppTheme,
    };

    let dir = tempfile::TempDir::new().unwrap();
    let mut img = RgbaImage::new(16, 16);
    for px in img.pixels_mut() {
        *px = Rgba([120, 140, 160, 255]);
    }
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(img.as_raw(), 16, 16, ExtendedColorType::Rgba8)
        .unwrap();

    let good = dir.path().join("good.cbz");
    write_zip_max_compression(&good, &[("001.png".into(), png, false)]).unwrap();
    let bad = dir.path().join("bad.cbz");
    std::fs::write(&bad, b"not-a-zip").unwrap();

    // No `..NuframeApp::default()`: struct-update moves fields out of a
    // `Drop` type (E0509) and would need the private fields to be visible.
    let mut app = NuframeApp::default();
    app.theme = AppTheme::Light;
    app.add_paths(vec![good, bad]);
    app.run_batch(true);

    assert_eq!(app.log_lines.len(), 3);
    assert_eq!(app.log_lines[0].kind, LogKind::Success);
    assert!(app.log_lines[0].text.contains("good.cbz"));
    assert_eq!(app.log_lines[1].kind, LogKind::Error);
    assert!(app.log_lines[1].text.contains("bad.cbz"));
    assert!(app.log_lines[2].text.contains("1 out of 2"));
}
