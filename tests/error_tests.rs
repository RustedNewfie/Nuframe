//! Typed error localization across all 44 languages, single-pass placeholder
//! substitution, and warning capping / truncation summaries.

use nuframe_comic_optimizer::{
    error::{localize_error, NuframeError},
    i18n::Language,
    imaging::convert_image_entries,
    types::{validate_dimensions, Settings, Stats, MAX_WARNINGS_PER_ARCHIVE},
};

#[test]
fn typed_errors_localized_in_all_44_languages() {
    let samples = [
        NuframeError::ArchiveEmpty {
            path: "x.cbz".into(),
        },
        NuframeError::NoConvertiblePages {
            path: "x.cbz".into(),
        },
        NuframeError::UnsafePath {
            name: "../evil.jpg".into(),
        },
        NuframeError::EntryTooLarge {
            name: "a.jpg".into(),
            limit: 42,
        },
        NuframeError::TooManyEntries { count: 9, limit: 3 },
        NuframeError::RarTimeout {
            path: "x.cbr".into(),
        },
        NuframeError::PageSkipped {
            name: "002.jpg".into(),
        },
        NuframeError::AnimatedFirstFrame {
            name: "001.gif".into(),
        },
        NuframeError::WidthOutOfRange {
            min: 240,
            max: 4320,
        },
        NuframeError::Cancelled,
    ];
    for lang in Language::ALL {
        for sample in &samples {
            let text = sample.localized(lang);
            assert!(!text.is_empty(), "{lang:?} {sample:?}");
            assert!(
                !text.contains('{'),
                "unsubstituted placeholder {lang:?}: {text}"
            );
        }
        if lang != Language::En {
            assert_ne!(
                NuframeError::Cancelled.localized(lang),
                NuframeError::Cancelled.localized(Language::En),
                "untranslated Cancelled for {lang:?}"
            );
            assert_ne!(
                NuframeError::ArchiveEmpty { path: "x".into() }.localized(lang),
                NuframeError::ArchiveEmpty { path: "x".into() }.localized(Language::En),
                "untranslated ArchiveEmpty for {lang:?}"
            );
        }
    }
    // Validation errors are typed and localizable.
    let err = validate_dimensions("abc", "1280").unwrap_err();
    assert!(matches!(err, NuframeError::WidthNotNumber { .. }));
    assert!(err.localized(Language::Pl).contains("Szerokość"));
    // anyhow downcast path used by the GUI.
    let wrapped: anyhow::Error = NuframeError::RarTimeout {
        path: "a.cbr".into(),
    }
    .into();
    assert!(localize_error(&wrapped, Language::Pl).contains("czas"));
    let generic = anyhow::anyhow!("disk full");
    assert!(localize_error(&generic, Language::Pl).contains("disk full"));
}

#[test]
fn localized_error_replaces_placeholders_in_single_pass() {
    let err = NuframeError::EntryTooLarge {
        name: "{limit}".into(),
        limit: 42,
    };
    let text = err.localized(Language::En);
    assert!(
        text.contains("{limit}") && text.contains("42"),
        "expected literal {{limit}} and 42 in {text:?}"
    );
    let rar = NuframeError::RarExtractFailed {
        path: "{detail}".into(),
        detail: "boom".into(),
    };
    let rar_text = rar.localized(Language::En);
    assert!(
        rar_text.contains("{detail}") && rar_text.contains("boom"),
        "expected literal {{detail}} and boom in {rar_text:?}"
    );
}

#[test]
fn warnings_capped_with_summary_and_reason_kept() {
    // NR2-10: 150 corrupt pages -> capped warnings + truncation summary,
    // issues counts all, reason detail present.
    let mut entries: Vec<_> = (1..=150)
        .map(|i| (format!("{i:03}.jpg"), b"not a jpeg".to_vec(), false))
        .collect();
    // One valid page so conversion succeeds overall.
    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([10, 200, 10]));
    let mut jpeg = Vec::new();
    use image::ImageEncoder;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 8, 8, image::ExtendedColorType::Rgb8)
        .unwrap();
    entries.push(("999.jpg".to_string(), jpeg, false));
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(stats.images, 1);
    assert_eq!(stats.issues, 150);
    assert!(stats.warnings.len() <= MAX_WARNINGS_PER_ARCHIVE);
    assert!(matches!(
        stats.warnings.last(),
        Some(NuframeError::WarningsTruncated { count }) if *count >= 50
    ));
    assert!(matches!(
        &stats.warnings[0],
        NuframeError::PageSkippedWithReason { detail, .. } if !detail.is_empty()
    ));
    // New templates localized in all 44 languages, placeholders filled.
    for lang in Language::ALL {
        let text = NuframeError::WarningsTruncated { count: 7 }.localized(lang);
        assert!(
            text.contains('7') && !text.contains("{count}"),
            "{lang:?}: {text}"
        );
        let text = NuframeError::PageSkippedWithReason {
            name: "001.jpg".into(),
            detail: "boom".into(),
        }
        .localized(lang);
        assert!(
            text.contains("001.jpg") && text.contains("boom") && !text.contains('{'),
            "{lang:?}: {text}"
        );
    }
}

#[test]
fn remaining_error_variants_localize_and_display_cleanly() {
    let samples = [
        NuframeError::HeightNotNumber {
            min: 320,
            max: 7680,
        },
        NuframeError::HeightOutOfRange {
            min: 320,
            max: 7680,
        },
        NuframeError::DuplicateEntry {
            name: "001.jpg".into(),
        },
        NuframeError::UnsafeLink {
            name: "link.jpg".into(),
        },
        NuframeError::ArchiveTooLarge { limit: 1024 },
        NuframeError::RarExtractFailed {
            path: "x.cbr".into(),
            detail: "bad rar".into(),
        },
        NuframeError::EncryptedArchive {
            path: "secret.cb7".into(),
        },
        NuframeError::SourceNotFile { path: "dir".into() },
        NuframeError::OutputNotWritable {
            path: "/ro".into(),
            detail: "permission denied".into(),
        },
        NuframeError::WebpTooLarge {
            width: 20000,
            height: 100,
            limit: 16383,
        },
        NuframeError::WebpEmpty {
            width: 8,
            height: 8,
        },
        NuframeError::WorkerPanicked,
        NuframeError::PersistFailed {
            path: "out.cbz".into(),
            detail: "disk full".into(),
        },
        NuframeError::MultiPageFirstPage {
            name: "scan.tif".into(),
        },
        NuframeError::IccProfileDropped {
            name: "icc.png".into(),
        },
        NuframeError::SettingsLocationUnknown,
        NuframeError::Generic {
            detail: "io error".into(),
        },
    ];
    for sample in &samples {
        assert_eq!(sample.to_string(), sample.localized(Language::En));
        for lang in Language::ALL {
            let text = sample.localized(lang);
            assert!(!text.is_empty(), "{lang:?} {sample:?}");
            assert!(
                !text.contains('{'),
                "unsubstituted placeholder {lang:?}: {text}"
            );
        }
    }
    assert!(matches!(
        validate_dimensions("800", "abc").unwrap_err(),
        NuframeError::HeightNotNumber { .. }
    ));
    assert!(matches!(
        validate_dimensions("800", "100").unwrap_err(),
        NuframeError::HeightOutOfRange { .. }
    ));
}

#[test]
fn is_warning_classifies_only_non_fatal_warning_variants() {
    let warnings = [
        NuframeError::PageSkipped {
            name: "001.jpg".into(),
        },
        NuframeError::PageSkippedWithReason {
            name: "001.jpg".into(),
            detail: "bad".into(),
        },
        NuframeError::WarningsTruncated { count: 3 },
        NuframeError::AnimatedFirstFrame {
            name: "001.gif".into(),
        },
        NuframeError::MultiPageFirstPage {
            name: "001.tif".into(),
        },
        NuframeError::IccProfileDropped {
            name: "001.png".into(),
        },
    ];
    for w in &warnings {
        assert!(w.is_warning(), "expected warning: {w:?}");
    }

    let errors = [
        NuframeError::WidthNotNumber {
            min: 240,
            max: 4320,
        },
        NuframeError::HeightNotNumber {
            min: 320,
            max: 7680,
        },
        NuframeError::WidthOutOfRange {
            min: 240,
            max: 4320,
        },
        NuframeError::HeightOutOfRange {
            min: 320,
            max: 7680,
        },
        NuframeError::ArchiveEmpty {
            path: "a.cbz".into(),
        },
        NuframeError::NoConvertiblePages {
            path: "a.cbz".into(),
        },
        NuframeError::UnsafePath {
            name: "../a".into(),
        },
        NuframeError::UnsafeLink { name: "l".into() },
        NuframeError::DuplicateEntry {
            name: "001.jpg".into(),
        },
        NuframeError::EntryTooLarge {
            name: "001.jpg".into(),
            limit: 1,
        },
        NuframeError::ArchiveTooLarge { limit: 1 },
        NuframeError::TooManyEntries { count: 2, limit: 1 },
        NuframeError::RarExtractFailed {
            path: "a.cbr".into(),
            detail: "x".into(),
        },
        NuframeError::RarTimeout {
            path: "a.cbr".into(),
        },
        NuframeError::EncryptedArchive {
            path: "a.cb7".into(),
        },
        NuframeError::SourceNotFile { path: "dir".into() },
        NuframeError::OutputNotWritable {
            path: "/ro".into(),
            detail: "no".into(),
        },
        NuframeError::WebpTooLarge {
            width: 1,
            height: 1,
            limit: 1,
        },
        NuframeError::WebpEmpty {
            width: 1,
            height: 1,
        },
        NuframeError::WorkerPanicked,
        NuframeError::PersistFailed {
            path: "a".into(),
            detail: "b".into(),
        },
        NuframeError::SettingsLocationUnknown,
        NuframeError::Cancelled,
        NuframeError::Generic { detail: "x".into() },
    ];
    for e in &errors {
        assert!(!e.is_warning(), "expected fatal error: {e:?}");
    }
}
