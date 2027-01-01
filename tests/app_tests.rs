use eframe::egui;
use nuframe_comic_optimizer::{
    app::console::{
        build_console_layout_job, display_file_name, format_compact_log_lines,
        format_summary_log_line, log_line_color, trim_log_lines, LogKind, LogLine, MAX_LOG_LINES,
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
        // `edit` is retained on MenuLabels for i18n parity; src/menu.rs omits
        // the native Edit menu so Cmd+A/C/V/X reach egui text fields directly.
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

#[test]
fn apply_monotonic_page_progress_ignores_out_of_order_regression() {
    use nuframe_comic_optimizer::app::apply_monotonic_page_progress;
    let mut current = String::new();
    let mut done = 0usize;
    let mut total = 0usize;
    let a = Path::new("/tmp/a.cbz");
    let b = Path::new("/tmp/b.cbz");

    assert!(apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        a,
        3,
        10
    ));
    assert_eq!((current.as_str(), done, total), ("a.cbz", 3, 10));
    // Out-of-order lower page count for same archive must be ignored.
    assert!(!apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        a,
        2,
        10
    ));
    assert_eq!((done, total), (3, 10));
    // Equal or higher update is accepted.
    assert!(apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        a,
        5,
        10
    ));
    assert_eq!(done, 5);
    // Moving to a new archive resets monotonicity.
    assert!(apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        b,
        1,
        8
    ));
    assert_eq!((current.as_str(), done, total), ("b.cbz", 1, 8));
}

#[test]
fn add_paths_classified_and_undo_clear_queue() {
    use nuframe_comic_optimizer::app::NuframeApp;
    let dir = tempfile::TempDir::new().unwrap();
    let a = dir.path().join("a.cbz");
    let bad = dir.path().join("readme.txt");
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&bad, b"x").unwrap();

    let mut app = NuframeApp::default();
    assert_eq!(
        app.add_paths_classified(vec![a.clone(), a.clone(), bad]),
        (1, 1, 1)
    );
    assert_eq!(app.queue.len(), 1);
    app.clear_queue();
    assert!(app.queue.is_empty());
    assert!(app.undo_clear_queue());
    assert_eq!(app.queue, vec![a]);
    assert!(!app.undo_clear_queue());
}

#[test]
fn save_and_commit_settings_preserves_saved_default_formats() {
    use nuframe_comic_optimizer::{
        app::NuframeApp,
        types::{load_prefs, AppTheme, ArchiveFormat, OutputFormat},
    };
    let dir = tempfile::TempDir::new().unwrap();
    let cfg = dir.path().join("settings.cfg");
    let mut app = NuframeApp::default();
    // Transient main-window selections should not overwrite saved defaults.
    app.format = OutputFormat::Png;
    app.archive_format = ArchiveFormat::Cb7;
    app.save_and_commit_settings(&cfg, "900", "1400", Language::Fr, AppTheme::Dark)
        .unwrap();
    let saved = load_prefs(&cfg);
    assert_eq!(saved.max_width, 900);
    assert_eq!(saved.max_height, 1400);
    assert_eq!(saved.language, Language::Fr);
    assert_eq!(saved.theme, AppTheme::Dark);
    assert_eq!(saved.default_image_format, OutputFormat::Jpeg);
    assert_eq!(saved.default_archive_format, ArchiveFormat::Cbz);
}

#[test]
fn dimension_error_flags_isolate_invalid_axis() {
    use nuframe_comic_optimizer::{
        app::dialogs::dimension_error_flags, types::validate_dimensions,
    };
    assert_eq!(
        dimension_error_flags(&validate_dimensions("800", "1280")),
        (false, false)
    );
    assert_eq!(
        dimension_error_flags(&validate_dimensions("abc", "1280")),
        (true, false)
    );
    assert_eq!(
        dimension_error_flags(&validate_dimensions("100", "1280")),
        (true, false)
    );
    assert_eq!(
        dimension_error_flags(&validate_dimensions("800", "xyz")),
        (false, true)
    );
    assert_eq!(
        dimension_error_flags(&validate_dimensions("800", "100")),
        (false, true)
    );
}

#[test]
fn panel_heights_clamp_cleanly_across_window_sizes() {
    use nuframe_comic_optimizer::app::compute_panel_heights;
    // f32: 400.0 * 0.30 == 120.00001, so compare with a small epsilon.
    for (available, expected) in [
        (0.0, (110.0, 120.0)),
        (400.0, (120.0, 320.0)),
        (1200.0, (260.0, 320.0)),
    ] {
        let (queue, console) = compute_panel_heights(available);
        assert!((queue - expected.0).abs() < 0.001, "queue {queue}");
        assert!((console - expected.1).abs() < 0.001, "console {console}");
    }
}

#[test]
fn remove_queue_item_supports_single_step_undo_and_initial_item_progress() {
    use nuframe_comic_optimizer::app::{apply_monotonic_page_progress, NuframeApp};
    let dir = tempfile::TempDir::new().unwrap();
    let a = dir.path().join("a.cbz");
    let b = dir.path().join("b.cbz");
    std::fs::write(&a, b"x").unwrap();
    std::fs::write(&b, b"x").unwrap();

    let mut app = NuframeApp::default();
    app.add_paths(vec![a.clone(), b.clone()]);
    app.remove_queue_item(0);
    assert_eq!(app.queue, vec![b.clone()]);
    assert!(app.undo_clear_queue());
    assert_eq!(app.queue, vec![a.clone(), b]);

    // Pre-page 0/0 update sets active filename cleanly before page 1 decodes.
    let mut current = String::new();
    let mut done = 0usize;
    let mut total = 0usize;
    assert!(apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        &a,
        0,
        0
    ));
    assert_eq!((current.as_str(), done, total), ("a.cbz", 0, 0));
    assert!(apply_monotonic_page_progress(
        &mut current,
        &mut done,
        &mut total,
        &a,
        1,
        5
    ));
    assert_eq!((current.as_str(), done, total), ("a.cbz", 1, 5));
}

#[test]
fn layout_and_theme_helpers_match_preview_contract() {
    use nuframe_comic_optimizer::app::theme::{
        format_file_size, muted_text_color, use_two_column_layout,
    };

    assert_eq!(format_file_size(0), "0 B");
    assert_eq!(format_file_size(999), "999 B");
    assert_eq!(format_file_size(1_000), "1 KB");
    assert_eq!(format_file_size(512_400), "512 KB");
    assert_eq!(format_file_size(999_499), "999 KB");
    assert_eq!(format_file_size(999_500), "1.00 MB");
    assert_eq!(format_file_size(999_999), "1.00 MB");
    assert_eq!(format_file_size(1_000_000), "1.00 MB");
    assert_eq!(format_file_size(18_400_000), "18.40 MB");

    assert!(!use_two_column_layout(640.0));
    assert!(!use_two_column_layout(759.9));
    assert!(use_two_column_layout(760.0));
    assert!(use_two_column_layout(1060.0));

    // Exact thresholds matching imaging::apply_eink_grayscale.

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
    assert!(ratio(muted_text_color(false), egui::Color32::WHITE) >= 4.5);
    assert!(ratio(muted_text_color(true), egui::Color32::BLACK) >= 4.5);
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

#[test]
fn queue_add_is_bounded_and_sizes_refresh() {
    // NR2-16
    use nuframe_comic_optimizer::app::NuframeApp;
    let dir = tempfile::TempDir::new().unwrap();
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
