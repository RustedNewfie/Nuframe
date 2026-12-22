use nuframe_comic_optimizer::types::{
    is_safe_archive_path, is_supported_comic, parse_prefs, serialize_prefs, validate_dimensions,
    AppTheme, ArchiveFormat, OutputFormat, Prefs, Settings, DEFAULT_MAX_HEIGHT, DEFAULT_MAX_WIDTH,
    DEFAULT_QUALITY,
};
use std::path::Path;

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
