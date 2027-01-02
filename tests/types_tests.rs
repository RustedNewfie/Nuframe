#[cfg(unix)]
use nuframe_comic_optimizer::types::resolve_settings_path_linux;
use nuframe_comic_optimizer::{
    error::NuframeError,
    i18n::Language,
    types::{
        is_safe_archive_path, is_supported_comic, load_prefs, parse_prefs, save_prefs,
        serialize_prefs, validate_dimensions, AppTheme, ArchiveEntry, ArchiveFormat, Entry,
        OutputFormat, Prefs, Settings, Stats, DEFAULT_MAX_HEIGHT, DEFAULT_MAX_WIDTH,
        DEFAULT_QUALITY, MAX_WARNINGS_PER_ARCHIVE,
    },
};
#[cfg(unix)]
use std::ffi::OsStr;
use std::path::Path;
use tempfile::TempDir;

#[test]
fn defaults_match_nuframe_spec() {
    let s = Settings::default();
    assert_eq!(s.format, OutputFormat::Jpeg);
    assert_eq!(s.archive_format, ArchiveFormat::Cbz);
    assert_eq!(s.quality, DEFAULT_QUALITY);
    assert_eq!(s.limits, Some((DEFAULT_MAX_WIDTH, DEFAULT_MAX_HEIGHT)));
    assert!(s.remove_os_junk);
    assert!(s.flatten_to_root);
    assert!(!s.grayscale);
}

#[test]
fn dimension_bounds_are_enforced() {
    assert_eq!(validate_dimensions("800", "1280"), Ok((800, 1280)));
    assert_eq!(validate_dimensions("240", "320"), Ok((240, 320)));
    assert_eq!(validate_dimensions("4320", "7680"), Ok((4320, 7680)));
    assert!(validate_dimensions("239", "1280").is_err());
    assert!(validate_dimensions("4321", "1280").is_err());
    assert!(validate_dimensions("800", "319").is_err());
    assert!(validate_dimensions("800", "7681").is_err());
    assert!(validate_dimensions("abc", "1280").is_err());
}

#[test]
fn theme_and_format_aliases_parse() {
    assert_eq!(AppTheme::from_key("paper"), Some(AppTheme::Light));
    assert_eq!(AppTheme::from_key("inverted"), Some(AppTheme::Dark));
    assert_eq!(OutputFormat::from_key("jpg"), Some(OutputFormat::Jpeg));
    assert_eq!(OutputFormat::from_key("webp"), Some(OutputFormat::Webp));
    assert_eq!(OutputFormat::from_key("png"), Some(OutputFormat::Png));
    assert_eq!(ArchiveFormat::from_key("cbz"), Some(ArchiveFormat::Cbz));
    assert_eq!(ArchiveFormat::from_key("cbr"), Some(ArchiveFormat::Cbr));
}

#[test]
fn comic_extensions_and_path_traversal_guards() {
    assert!(is_supported_comic(Path::new("issue01.CBZ")));
    assert!(is_supported_comic(Path::new("issue02.cbr")));
    assert!(!is_supported_comic(Path::new("book.epub")));
    assert!(is_safe_archive_path("ch1/page01.png"));
    assert!(!is_safe_archive_path("../evil.png"));
    assert!(!is_safe_archive_path("/abs/page.png"));
    assert!(!is_safe_archive_path("C:\\windows\\page.png"));
    // NR-15: Windows reserved / ADS / trailing-dot / dot-segment names.
    for bad in [
        "CON.jpg",
        "ch1/nul.png",
        "com1.txt",
        "LPT9",
        "a/b:c.jpg",
        "page.jpg ",
        "page.",
        "ch1/./page.jpg",
        "ch1//page.jpg",
        "page?.jpg",
        "aux/001.jpg",
    ] {
        assert!(!is_safe_archive_path(bad), "must reject {bad}");
    }
    for good in [
        "ch1/page01.png",
        "ComicInfo.xml",
        ".DS_Store",
        "001a.jpg",
        "ch1/",
    ] {
        assert!(is_safe_archive_path(good), "must accept {good}");
    }
}

#[test]
fn prefs_round_trip() {
    let prefs = Prefs {
        max_width: 1024,
        max_height: 1600,
        theme: AppTheme::Dark,
        default_archive_format: ArchiveFormat::Cbr,
        default_image_format: OutputFormat::Webp,
        ..Prefs::default()
    };
    let encoded = serialize_prefs(&prefs);
    let parsed = parse_prefs(&encoded);
    assert_eq!(parsed.max_width, 1024);
    assert_eq!(parsed.max_height, 1600);
    assert_eq!(parsed.theme, AppTheme::Dark);
    assert_eq!(parsed.default_archive_format, ArchiveFormat::Cbr);
    assert_eq!(parsed.default_image_format, OutputFormat::Webp);
}

#[test]
fn save_and_load_prefs_handle_disk_round_trip_and_invalid_values() {
    let tmp = TempDir::new().unwrap();
    let cfg = tmp.path().join("nested").join("settings.cfg");
    let prefs = Prefs {
        max_width: 960,
        max_height: 1440,
        theme: AppTheme::Dark,
        default_archive_format: ArchiveFormat::Cbr,
        default_image_format: OutputFormat::Png,
        ..Prefs::default()
    };
    save_prefs(&cfg, &prefs).unwrap();
    let loaded = load_prefs(&cfg);
    assert_eq!(loaded.max_width, 960);
    assert_eq!(loaded.max_height, 1440);
    assert_eq!(loaded.theme, AppTheme::Dark);
    assert_eq!(loaded.default_archive_format, ArchiveFormat::Cbr);
    assert_eq!(loaded.default_image_format, OutputFormat::Png);

    // Out-of-bounds and unknown values fall back safely
    let bad_cfg = tmp.path().join("bad.cfg");
    std::fs::write(
        &bad_cfg,
        "max_width=50\nmax_height=99999\ntheme=unknown\nimage_format=bmp\n",
    )
    .unwrap();
    let fallback = load_prefs(&bad_cfg);
    assert_eq!(fallback.max_width, DEFAULT_MAX_WIDTH);
    assert_eq!(fallback.max_height, DEFAULT_MAX_HEIGHT);
    assert_eq!(fallback.theme, AppTheme::Light);
    assert_eq!(fallback.default_image_format, OutputFormat::Jpeg);

    // RV-17: one valid dimension applies even if the other is out of bounds.
    let partial = parse_prefs("max_width=1024\nmax_height=99999\n");
    assert_eq!(partial.max_width, 1024);
    assert_eq!(partial.max_height, DEFAULT_MAX_HEIGHT);
}

#[test]
fn atomic_save_prefs_replaces_existing_and_persist_validates_dimensions() {
    let tmp = TempDir::new().unwrap();
    let cfg = tmp.path().join("settings.cfg");
    let first = Prefs {
        max_width: 800,
        max_height: 1280,
        ..Prefs::default()
    };
    save_prefs(&cfg, &first).unwrap();
    let second = Prefs {
        max_width: 1024,
        max_height: 1536,
        theme: AppTheme::Dark,
        ..Prefs::default()
    };
    save_prefs(&cfg, &second).unwrap();
    let loaded = load_prefs(&cfg);
    assert_eq!(loaded.max_width, 1024);
    assert_eq!(loaded.max_height, 1536);
    assert_eq!(loaded.theme, AppTheme::Dark);
    let entries: Vec<_> = std::fs::read_dir(tmp.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1, "leftover temp files: {entries:?}");

    // save_prefs returns Err when target path is an existing directory
    assert!(save_prefs(tmp.path(), &second).is_err());

    // NuframeApp::persist_prefs rejects out-of-bounds dimensions instead of substituting defaults
    let mut app = nuframe_comic_optimizer::app::NuframeApp::default();
    app.max_width = "100".to_string();
    assert!(app.persist_prefs().is_err());
}

#[cfg(unix)]
#[test]
fn resolve_settings_path_linux_ignores_empty_and_relative_xdg() {
    let home = Some(OsStr::new("/home/tester"));
    let expected_fallback =
        Some(Path::new("/home/tester/.config/nuframe/settings.cfg").to_path_buf());

    assert_eq!(resolve_settings_path_linux(None, home), expected_fallback);
    assert_eq!(
        resolve_settings_path_linux(Some(OsStr::new("")), home),
        expected_fallback
    );
    assert_eq!(
        resolve_settings_path_linux(Some(OsStr::new("relative/cfg")), home),
        expected_fallback
    );
    assert_eq!(
        resolve_settings_path_linux(Some(OsStr::new("/custom/xdg")), home),
        Some(Path::new("/custom/xdg/nuframe/settings.cfg").to_path_buf())
    );
    assert_eq!(
        resolve_settings_path_linux(Some(OsStr::new("relative/cfg")), None),
        None
    );
    assert_eq!(
        resolve_settings_path_linux(None, Some(OsStr::new(""))),
        None
    );
}

#[test]
fn save_and_commit_settings_keeps_live_state_unchanged_on_failure() {
    let tmp = TempDir::new().unwrap();
    let mut app = nuframe_comic_optimizer::app::NuframeApp::default();
    assert_eq!(app.max_width, "800");
    assert_eq!(app.max_height, "1280");
    assert_eq!(app.lang, Language::En);
    assert_eq!(app.theme, AppTheme::Light);

    // Failing write (directory path) must leave live app state untouched
    assert!(app
        .save_and_commit_settings(tmp.path(), "1024", "1600", Language::Fr, AppTheme::Dark)
        .is_err());
    assert_eq!(app.max_width, "800");
    assert_eq!(app.max_height, "1280");
    assert_eq!(app.lang, Language::En);
    assert_eq!(app.theme, AppTheme::Light);

    // Invalid dimensions must also leave live state untouched
    let cfg = tmp.path().join("settings.cfg");
    assert!(app
        .save_and_commit_settings(&cfg, "100", "1600", Language::De, AppTheme::Dark)
        .is_err());
    assert_eq!(app.max_width, "800");
    assert_eq!(app.lang, Language::En);
    assert_eq!(app.theme, AppTheme::Light);
    assert!(!cfg.exists());

    // Valid save persists to disk and commits all live fields
    app.save_and_commit_settings(&cfg, "1024", "1600", Language::Fr, AppTheme::Dark)
        .unwrap();
    assert_eq!(app.max_width, "1024");
    assert_eq!(app.max_height, "1600");
    assert_eq!(app.lang, Language::Fr);
    assert_eq!(app.theme, AppTheme::Dark);
    let loaded = load_prefs(&cfg);
    assert_eq!(loaded.max_width, 1024);
    assert_eq!(loaded.max_height, 1600);
    assert_eq!(loaded.language, Language::Fr);
    assert_eq!(loaded.theme, AppTheme::Dark);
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
fn archive_entry_from_conversions_round_trip() {
    let raw: Entry = ("chapter/001.jpg".to_string(), vec![1, 2, 3], false);
    let named: ArchiveEntry = raw.clone().into();
    assert_eq!(named.name, "chapter/001.jpg");
    assert_eq!(named.bytes, vec![1, 2, 3]);
    assert!(!named.is_dir);
    let back: Entry = named.into();
    assert_eq!(back, raw);
}

#[test]
fn stats_warning_cap_truncation_and_details() {
    // Below cap: missing warnings collapse into WarningsTruncated { count: hidden }.
    let mut below = Stats {
        issues: 5,
        os_junk_removed: 2,
        non_images_removed: 3,
        ..Stats::default()
    };
    assert_eq!(below.total_scrubbed(), 5);
    below.push_warning(NuframeError::PageSkipped {
        name: "001.jpg".into(),
    });
    below.push_warning(NuframeError::PageSkipped {
        name: "002.jpg".into(),
    });
    below.finish_warnings();
    assert_eq!(below.warnings.len(), 3);
    assert!(matches!(
        below.warnings.last(),
        Some(NuframeError::WarningsTruncated { count: 3 })
    ));
    // Calling finish_warnings twice is idempotent.
    below.finish_warnings();
    assert_eq!(below.warnings.len(), 3);

    // At cap: last slot is replaced so len stays <= MAX_WARNINGS_PER_ARCHIVE.
    let mut capped = Stats {
        issues: MAX_WARNINGS_PER_ARCHIVE + 4,
        ..Stats::default()
    };
    for i in 0..(MAX_WARNINGS_PER_ARCHIVE + 4) {
        capped.push_warning(NuframeError::PageSkipped {
            name: format!("{i:03}.jpg"),
        });
    }
    assert_eq!(capped.warnings.len(), MAX_WARNINGS_PER_ARCHIVE);
    capped.finish_warnings();
    assert_eq!(capped.warnings.len(), MAX_WARNINGS_PER_ARCHIVE);
    assert!(matches!(
        capped.warnings.last(),
        Some(NuframeError::WarningsTruncated { count: 5 })
    ));

    // When issues == warnings.len(), no truncation summary is added.
    let mut exact = Stats {
        issues: 1,
        ..Stats::default()
    };
    exact.push_warning(NuframeError::PageSkipped {
        name: "only.jpg".into(),
    });
    exact.finish_warnings();
    assert_eq!(exact.warnings.len(), 1);

    exact.add_detail("ComicInfo.xml", "preserved");
    assert_eq!(
        exact.details,
        vec![("ComicInfo.xml".to_string(), "preserved".to_string())]
    );
}

#[test]
fn format_mime_types_and_theme_helpers() {
    assert_eq!(OutputFormat::Jpeg.mime_type(), "image/jpeg");
    assert_eq!(OutputFormat::Webp.mime_type(), "image/webp");
    assert_eq!(OutputFormat::Png.mime_type(), "image/png");
    assert!(!AppTheme::Light.is_dark());
    assert!(AppTheme::Dark.is_dark());
    for theme in AppTheme::ALL {
        assert!(!theme.label(Language::En).is_empty());
        assert!(!theme.label(Language::Pl).is_empty());
    }
}

#[test]
fn is_safe_archive_path_rejects_extra_reserved_padded_and_bidi_chars() {
    for bad in [
        "conin$.png",
        "CONOUT$.jpg",
        "clock$.webp",
        "CON .jpg",
        "dir/aux .png",
        "page\u{202E}gpj.exe",
        "page\u{200B}.jpg",
        "page\u{FEFF}.jpg",
        "page\u{061C}.jpg",
    ] {
        assert!(!is_safe_archive_path(bad), "should reject {bad:?}");
    }
    assert!(is_safe_archive_path("chapter 1/001.jpg"));
}

#[test]
fn load_prefs_invalid_language_falls_back_to_system_language() {
    let dir = TempDir::new().unwrap();
    let cfg = dir.path().join("settings.cfg");
    std::fs::write(&cfg, "max_width=1024\nlanguage=xx-invalid\n").unwrap();
    let loaded = load_prefs(&cfg);
    assert_eq!(loaded.max_width, 1024);
    assert_eq!(
        loaded.language,
        nuframe_comic_optimizer::i18n::detect_system_language()
    );
}

#[test]
fn stats_record_warning_increments_issues_and_caps() {
    let mut stats = Stats::default();
    for i in 0..(MAX_WARNINGS_PER_ARCHIVE + 2) {
        stats.record_warning(NuframeError::PageSkipped {
            name: format!("{i:03}.jpg"),
        });
    }
    assert_eq!(stats.issues, MAX_WARNINGS_PER_ARCHIVE + 2);
    assert_eq!(stats.warnings.len(), MAX_WARNINGS_PER_ARCHIVE);
    stats.finish_warnings();
    assert_eq!(stats.warnings.len(), MAX_WARNINGS_PER_ARCHIVE);
    assert!(matches!(
        stats.warnings.last(),
        Some(NuframeError::WarningsTruncated { count: 3 })
    ));
}
