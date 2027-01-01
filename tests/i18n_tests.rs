use nuframe_comic_optimizer::i18n::Language;
use std::collections::HashSet;

#[test]
fn forty_four_unique_languages_match_nuflow_set() {
    assert_eq!(Language::ALL.len(), 44);
    let mut codes = HashSet::new();
    let mut names = HashSet::new();
    let en = Language::En.tr();
    for lang in Language::ALL {
        assert!(codes.insert(lang.code()), "duplicate code: {}", lang.code());
        assert!(
            names.insert(lang.native_name()),
            "duplicate native name: {}",
            lang.native_name()
        );
        let tr = lang.tr();
        assert!(
            tr.label_made_with.contains('♥'),
            "missing heart: {:?}",
            lang
        );
        assert!(
            tr.about_star_text.contains("Nuframe") && tr.about_star_text.contains("GitHub"),
            "star text missing Nuframe/GitHub: {:?}",
            lang
        );
        assert!(
            tr.btn_star_github.contains("Nuframe") && tr.btn_star_github.contains("GitHub"),
            "star button missing Nuframe/GitHub: {:?}",
            lang
        );
        assert!(!lang.theme_light_label().is_empty());
        assert!(!lang.theme_dark_label().is_empty());
        assert!(!lang.appearance_heading().is_empty());
        assert!(!lang.appearance_desc().is_empty());
        assert!(!lang.btn_cancel().is_empty());
        assert!(!lang.menu_file().is_empty());
        assert!(!lang.menu_edit().is_empty());
        assert!(!lang.status_settings_saved().is_empty());
        assert!(!lang.status_settings_save_failed().is_empty());
        assert!(!lang.batch_cancelled().is_empty());
        assert!(!lang.batch_worker_stopped().is_empty());
        assert!(!lang.batch_drop_ignored().is_empty());
        assert!(!lang.batch_unsupported_drop().is_empty());
        assert!(!lang.label_companion_apps().is_empty());
        assert!(
            tr.about_title.contains("Nuframe - Comic Optimizer"),
            "about_title missing full app name for {:?}: {}",
            lang,
            tr.about_title
        );
        assert_ne!(
            tr.label_email, "Email:",
            "unhyphenated E-mail for {:?}",
            lang
        );
        assert!(!lang.status_settings_reset().is_empty());
        assert!(!lang.btn_copy_log().is_empty());
        assert!(!lang.btn_copied().is_empty());
        assert!(!lang.btn_undo().is_empty());
        assert!(!lang.label_lossless().is_empty());
        assert!(!lang.batch_duplicate_drop().is_empty());
        assert!(!lang.batch_drop_modal_blocked().is_empty());
        assert!(
            lang.batch_unsupported_drop().contains("{count}"),
            "missing {{count}} placeholder for {:?}",
            lang
        );
        assert!(
            lang.batch_duplicate_drop().contains("{count}"),
            "missing {{count}} duplicate placeholder for {:?}",
            lang
        );
        for (field, val) in [
            ("heading_queue", lang.heading_queue()),
            ("heading_options", lang.heading_options()),
            ("heading_preview_sample", lang.heading_preview_sample()),
            ("col_archive", lang.col_archive()),
            ("col_size", lang.col_size()),
            ("col_action", lang.col_action()),
            ("label_output", lang.label_output()),
            ("label_output_summary", lang.label_output_summary()),
            ("label_dims_bounds", lang.label_dims_bounds()),
            ("label_grayscale_hint", lang.label_grayscale_hint()),
            ("label_4_levels", lang.label_4_levels()),
            ("label_256_levels", lang.label_256_levels()),
            ("label_cbr_note", lang.label_cbr_note()),
            ("caption_jpeg", lang.caption_jpeg()),
            ("caption_webp_lossless", lang.caption_webp_lossless()),
            ("caption_webp_lossy", lang.caption_webp_lossy()),
            ("caption_png", lang.caption_png()),
        ] {
            assert!(!val.is_empty(), "empty {field} for {:?}", lang);
        }
        assert!(
            lang.caption_webp_lossy().contains("{quality}"),
            "missing {{quality}} placeholder for {:?}",
            lang
        );
        assert!(
            !tr.tooltip_image_format.contains("PNG (RGBA)"),
            "stale PNG (RGBA) tooltip for {:?}",
            lang
        );
        assert!(
            !tr.tooltip_archive_format.contains("DEFLATE-9"),
            "stale DEFLATE-9 archive tooltip for {:?}",
            lang
        );

        for (field, val) in [
            ("btn_add_comics", tr.btn_add_comics),
            ("btn_clear", tr.btn_clear),
            ("btn_remove", tr.btn_remove),
            (
                "label_output_next_to_source",
                tr.label_output_next_to_source,
            ),
            ("btn_reset_output_folder", tr.btn_reset_output_folder),
            ("btn_output_folder", tr.btn_output_folder),
            ("btn_preview", tr.btn_preview),
            ("btn_convert", tr.btn_convert),
            ("btn_settings", tr.btn_settings),
            ("btn_about", tr.btn_about),
            ("about_title", tr.about_title),
            ("about_desc", tr.about_desc),
            ("btn_close", tr.btn_close),
            ("drop_prompt", tr.drop_prompt),
            ("tooltip_add_comics", tr.tooltip_add_comics),
            ("tooltip_output_folder", tr.tooltip_output_folder),
            ("tooltip_image_format", tr.tooltip_image_format),
            ("tooltip_quality", tr.tooltip_quality),
            ("tooltip_archive_format", tr.tooltip_archive_format),
            ("tooltip_os_junk", tr.tooltip_os_junk),
            ("tooltip_flatten", tr.tooltip_flatten),
            ("tooltip_grayscale", tr.tooltip_grayscale),
            ("tooltip_preview", tr.tooltip_preview),
            ("tooltip_convert", tr.tooltip_convert),
            ("tooltip_console", tr.tooltip_console),
        ] {
            assert!(!val.is_empty(), "empty {field} for {:?}", lang);
        }

        if lang != Language::En {
            assert_ne!(
                tr.btn_add_comics, en.btn_add_comics,
                "untranslated btn_add_comics for {:?}",
                lang
            );
            assert_ne!(
                tr.btn_remove, en.btn_remove,
                "untranslated btn_remove for {:?}",
                lang
            );
            assert_ne!(
                tr.btn_convert, en.btn_convert,
                "untranslated btn_convert for {:?}",
                lang
            );
            assert_ne!(
                tr.tooltip_preview, en.tooltip_preview,
                "untranslated tooltip_preview for {:?}",
                lang
            );
            assert_ne!(
                lang.theme_light_label(),
                Language::En.theme_light_label(),
                "untranslated theme_light_label for {:?}",
                lang
            );
            assert_ne!(
                lang.appearance_desc(),
                Language::En.appearance_desc(),
                "untranslated appearance_desc for {:?}",
                lang
            );
            assert_ne!(
                lang.batch_drop_ignored(),
                Language::En.batch_drop_ignored(),
                "untranslated batch_drop_ignored for {:?}",
                lang
            );
            assert_ne!(
                lang.batch_unsupported_drop(),
                Language::En.batch_unsupported_drop(),
                "untranslated batch_unsupported_drop for {:?}",
                lang
            );
            assert_ne!(
                lang.batch_duplicate_drop(),
                Language::En.batch_duplicate_drop(),
                "untranslated batch_duplicate_drop for {:?}",
                lang
            );
            assert_ne!(
                lang.batch_drop_modal_blocked(),
                Language::En.batch_drop_modal_blocked(),
                "untranslated batch_drop_modal_blocked for {:?}",
                lang
            );
        }

        let (prefix, span) = lang.format_batch_summary(3, 4, 1.25, 25.0);
        assert!(prefix.contains('3') && prefix.contains('4'), "{:?}", lang);
        assert!(
            span.contains("1.25 MB") && span.contains("25.0%"),
            "{:?}",
            lang
        );
        let (_, neg_span) = lang.format_batch_summary(1, 1, -0.5, -10.0);
        assert!(neg_span.contains("+0.50 MB"), "{:?}", lang);
    }
}

#[test]
fn language_aliases_resolve() {
    assert_eq!(Language::from_code("en_US.UTF-8"), Some(Language::En));
    assert_eq!(Language::from_code("no"), Some(Language::Nb));
    assert_eq!(Language::from_code("tl"), Some(Language::Fil));
    assert_eq!(Language::from_code("es-ES"), Some(Language::Es));
}

#[test]
fn macos_apple_languages_parsing() {
    use nuframe_comic_optimizer::i18n::parse_macos_apple_languages;

    // `defaults read -g AppleLanguages` plist output, Polish first.
    assert_eq!(
        parse_macos_apple_languages("(\n    \"pl-PL\",\n    \"en-PL\"\n)\n"),
        Some(Language::Pl)
    );
    // Unsupported preferences are skipped in favour of the next supported one.
    assert_eq!(
        parse_macos_apple_languages("(\n    \"ja-JP\",\n    \"zh-Hans\",\n    \"pl-PL\"\n)\n"),
        Some(Language::Pl)
    );
    // Bare `defaults read -g AppleLocale` value.
    assert_eq!(parse_macos_apple_languages("pl_PL\n"), Some(Language::Pl));
    // Empty / all-unsupported output yields no language (env/English fallback).
    assert_eq!(parse_macos_apple_languages(""), None);
    assert_eq!(parse_macos_apple_languages("(\n)\n"), None);
    assert_eq!(
        parse_macos_apple_languages("(\n    \"ja-JP\",\n    \"zh-Hans\"\n)\n"),
        None
    );
}

#[test]
fn macos_bundle_declares_all_localizations() {
    // Source-text guard: the DMG bundle's Info.plist (generated by
    // scripts/build-universal.sh) must declare every UI language, in
    // Language::ALL order, or macOS treats the bundle as English-only.
    let script = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/build-universal.sh"),
    )
    .expect("read scripts/build-universal.sh")
    .replace("\r\n", "\n");

    assert!(
        script.contains("<key>CFBundleDevelopmentRegion</key><string>en</string>"),
        "Info.plist must declare CFBundleDevelopmentRegion=en"
    );

    let after_key = script
        .split("<key>CFBundleLocalizations</key>")
        .nth(1)
        .expect("Info.plist must declare CFBundleLocalizations");
    let array = after_key
        .split("</array>")
        .next()
        .expect("CFBundleLocalizations array must close");
    let declared: Vec<&str> = array
        .split("<string>")
        .skip(1)
        .filter_map(|chunk| chunk.split("</string>").next())
        .collect();
    let expected: Vec<&str> = Language::ALL.iter().map(|lang| lang.code()).collect();
    assert_eq!(declared, expected);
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
