use image::{ExtendedColorType, ImageEncoder, Rgba, RgbaImage};
use nuframe_comic_optimizer::{
    archive::{
        is_sevenz_magic, is_tar_magic, read_comic_entries, read_comic_entries_filtered,
        read_sevenz_entries_with_limits, read_sevenz_entries_with_limits_filtered,
        read_tar_entries_with_limits, read_tar_entries_with_limits_filtered, write_comic_archive,
        write_comic_archive_noclobber,
    },
    error::NuframeError,
    pipeline::process_comic,
    types::{is_supported_comic, parse_prefs, serialize_prefs, ArchiveFormat, Prefs, Settings},
};
use std::{
    io::Cursor,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn sample_entries() -> Vec<(String, Vec<u8>, bool)> {
    vec![
        ("chapter/001.jpg".into(), vec![0xFF, 0xD8, 1, 2, 3], false),
        (
            "chapter/002.jpg".into(),
            vec![0xFF, 0xD8, 4, 5, 6, 7],
            false,
        ),
        ("ComicInfo.xml".into(), b"<ComicInfo/>".to_vec(), false),
        ("__MACOSX/._001.jpg".into(), b"junk".to_vec(), false),
        ("notes.txt".into(), b"trash".to_vec(), false),
    ]
}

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

/// Build a raw tar file in-code (independent of Nuframe's writer).
fn build_tar_fixture(path: &Path, entries: &[(String, Vec<u8>, bool)]) {
    let file = std::fs::File::create(path).unwrap();
    let mut builder = tar::Builder::new(file);
    for (name, bytes, is_dir) in entries {
        let mut header = tar::Header::new_ustar();
        if *is_dir {
            header.set_entry_type(tar::EntryType::Directory);
            header.set_size(0);
            builder
                .append_data(&mut header, name, Cursor::new(Vec::new()))
                .unwrap();
        } else {
            header.set_size(bytes.len() as u64);
            builder
                .append_data(&mut header, name, Cursor::new(bytes.clone()))
                .unwrap();
        }
    }
    builder.finish().unwrap();
}

/// Build a raw 7z file in-code (independent of Nuframe's writer).
fn build_sevenz_fixture(path: &Path, entries: &[(String, Vec<u8>, bool)]) {
    let file = std::fs::File::create(path).unwrap();
    let mut writer = sevenz_rust2::ArchiveWriter::new(file).unwrap();
    for (name, bytes, is_dir) in entries {
        if *is_dir {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_directory(name),
                    None::<Cursor<Vec<u8>>>,
                )
                .unwrap();
        } else {
            writer
                .push_archive_entry(
                    sevenz_rust2::ArchiveEntry::new_file(name),
                    Some(Cursor::new(bytes.clone())),
                )
                .unwrap();
        }
    }
    writer.finish().unwrap();
}

fn file_entries(entries: &[(String, Vec<u8>, bool)]) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = entries
        .iter()
        .filter(|(_, _, is_dir)| !is_dir)
        .map(|(name, bytes, _)| (name.clone(), bytes.clone()))
        .collect();
    files.sort();
    files
}

#[test]
fn cb7_write_read_round_trip() {
    let tmp = TempDir::new().unwrap();
    let dest = tmp.path().join("round.cb7");
    let fallback = write_comic_archive(&dest, &sample_entries(), ArchiveFormat::Cb7).unwrap();
    assert!(!fallback, "cb7 must never use the ZIP fallback");
    assert!(is_sevenz_magic(&dest));
    let read = read_comic_entries(&dest).unwrap();
    assert_eq!(file_entries(&read), file_entries(&sample_entries()));
}

#[test]
fn cbt_write_read_round_trip() {
    let tmp = TempDir::new().unwrap();
    let dest = tmp.path().join("round.cbt");
    let fallback = write_comic_archive(&dest, &sample_entries(), ArchiveFormat::Cbt).unwrap();
    assert!(!fallback, "cbt must never use the ZIP fallback");
    assert!(is_tar_magic(&dest));
    let read = read_comic_entries(&dest).unwrap();
    assert_eq!(file_entries(&read), file_entries(&sample_entries()));
}

#[test]
fn cb7_and_cbt_noclobber_suffixes() {
    let tmp = TempDir::new().unwrap();
    let source = tmp.path().join("issue.cbz");
    for format in [ArchiveFormat::Cb7, ArchiveFormat::Cbt] {
        let (first, fallback) =
            write_comic_archive_noclobber(tmp.path(), &source, &sample_entries(), format).unwrap();
        assert!(!fallback);
        assert_eq!(
            first.file_name().unwrap().to_str().unwrap(),
            format!("issue.{}", format.extension())
        );
        let (second, _) =
            write_comic_archive_noclobber(tmp.path(), &source, &sample_entries(), format).unwrap();
        assert_eq!(
            second.file_name().unwrap().to_str().unwrap(),
            format!("issue-1.{}", format.extension())
        );
        assert_eq!(
            file_entries(&read_comic_entries(&second).unwrap()),
            file_entries(&sample_entries())
        );
    }
}

#[test]
fn reads_in_code_cb7_and_cbt_fixtures_with_junk_filter() {
    let tmp = TempDir::new().unwrap();
    let mut entries = sample_entries();
    entries.push(("chapter/".into(), Vec::new(), true));

    let cb7 = tmp.path().join("fixture.cb7");
    build_sevenz_fixture(&cb7, &entries);
    let read = read_comic_entries_filtered(&cb7, true).unwrap();
    // Junk/non-image entries become empty placeholders (NR-06).
    let junk = read
        .iter()
        .find(|(n, _, _)| n.contains("__MACOSX"))
        .unwrap();
    assert!(junk.1.is_empty());
    let page = read
        .iter()
        .find(|(n, _, _)| n == "chapter/001.jpg")
        .unwrap();
    assert_eq!(page.1, vec![0xFF, 0xD8, 1, 2, 3]);
    assert!(read.iter().any(|(n, _, _)| n == "ComicInfo.xml"));

    let cbt = tmp.path().join("fixture.cbt");
    build_tar_fixture(&cbt, &entries);
    let read = read_comic_entries_filtered(&cbt, true).unwrap();
    let junk = read
        .iter()
        .find(|(n, _, _)| n.contains("__MACOSX"))
        .unwrap();
    assert!(junk.1.is_empty());
    let page = read
        .iter()
        .find(|(n, _, _)| n == "chapter/002.jpg")
        .unwrap();
    assert_eq!(page.1, vec![0xFF, 0xD8, 4, 5, 6, 7]);
    assert!(read.iter().any(|(n, _, d)| n.starts_with("chapter") && *d));
}

#[test]
fn magic_detection_wins_over_extension() {
    let tmp = TempDir::new().unwrap();
    // 7z content wearing a .cbz name, tar content wearing a .cb7 name,
    // and ZIP content wearing a .cbt name all route by magic bytes.
    let disguised_cb7 = tmp.path().join("disguised.cbz");
    build_sevenz_fixture(&disguised_cb7, &sample_entries());
    assert_eq!(
        file_entries(&read_comic_entries(&disguised_cb7).unwrap()),
        file_entries(&sample_entries())
    );

    let disguised_cbt = tmp.path().join("disguised.cb7");
    build_tar_fixture(&disguised_cbt, &sample_entries());
    assert_eq!(
        file_entries(&read_comic_entries(&disguised_cbt).unwrap()),
        file_entries(&sample_entries())
    );

    let disguised_cbz = tmp.path().join("disguised.cbt");
    write_comic_archive(&disguised_cbz, &sample_entries(), ArchiveFormat::Cbz).unwrap();
    assert_eq!(
        file_entries(&read_comic_entries(&disguised_cbz).unwrap()),
        file_entries(&sample_entries())
    );
}

#[test]
fn cb7_and_cbt_caps_are_enforced() {
    let tmp = TempDir::new().unwrap();
    let big = vec![("001.jpg".into(), vec![7u8; 4096], false)];

    let cb7 = tmp.path().join("big.cb7");
    build_sevenz_fixture(&cb7, &big);
    let err = read_sevenz_entries_with_limits(&cb7, 1024, 1 << 20).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::EntryTooLarge { .. })
    ));
    let err = read_sevenz_entries_with_limits(&cb7, 1 << 20, 2048).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::ArchiveTooLarge { .. })
    ));

    let cbt = tmp.path().join("big.cbt");
    build_tar_fixture(&cbt, &big);
    let err = read_tar_entries_with_limits(&cbt, 1024, 1 << 20).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::EntryTooLarge { .. })
    ));
    let err = read_tar_entries_with_limits(&cbt, 1 << 20, 2048).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::ArchiveTooLarge { .. })
    ));
}

#[test]
fn cb7_and_cbt_reject_unsafe_paths() {
    let tmp = TempDir::new().unwrap();
    let evil = vec![("../evil.jpg".into(), vec![1, 2, 3], false)];

    let cb7 = tmp.path().join("evil.cb7");
    build_sevenz_fixture(&cb7, &evil);
    let err = read_comic_entries(&cb7).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafePath { .. })
    ));

    // The tar crate refuses to *write* ../ paths via append_data, so
    // hand-craft the header name bytes after building a benign archive.
    let cbt = tmp.path().join("evil.cbt");
    build_tar_fixture(&cbt, &[("x/evil.jpg".into(), vec![1, 2, 3], false)]);
    let mut raw = std::fs::read(&cbt).unwrap();
    raw[..9].copy_from_slice(b"../evil.j");
    // Fix the header checksum (bytes 148..156, octal, NUL/space ended).
    for b in &mut raw[148..156] {
        *b = b' ';
    }
    let sum: u32 = raw[..512].iter().map(|b| *b as u32).sum();
    raw[148..154].copy_from_slice(format!("{sum:06o}").as_bytes());
    raw[154] = 0;
    raw[155] = b' ';
    std::fs::write(&cbt, &raw).unwrap();
    let err = read_comic_entries(&cbt).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafePath { .. })
    ));
}

#[test]
fn cbt_rejects_symlink_entries() {
    let tmp = TempDir::new().unwrap();
    let cbt = tmp.path().join("link.cbt");
    let file = std::fs::File::create(&cbt).unwrap();
    let mut builder = tar::Builder::new(file);
    let mut header = tar::Header::new_ustar();
    header.set_entry_type(tar::EntryType::Symlink);
    header.set_size(0);
    header.set_link_name("/etc/passwd").unwrap();
    builder
        .append_data(&mut header, "001.jpg", Cursor::new(Vec::new()))
        .unwrap();
    builder.finish().unwrap();

    let err = read_comic_entries(&cbt).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafeLink { .. })
    ));
}

#[test]
fn archive_format_keys_and_supported_extensions() {
    assert_eq!(ArchiveFormat::ALL.len(), 4);
    for format in ArchiveFormat::ALL {
        assert_eq!(ArchiveFormat::from_key(format.key()), Some(format));
        assert_eq!(format.extension(), format.key());
        assert!(is_supported_comic(&PathBuf::from(format!(
            "issue.{}",
            format.extension()
        ))));
        assert!(is_supported_comic(&PathBuf::from(format!(
            "ISSUE.{}",
            format.extension().to_ascii_uppercase()
        ))));
    }
    assert_eq!(ArchiveFormat::from_key("7z"), Some(ArchiveFormat::Cb7));
    assert_eq!(ArchiveFormat::from_key("tar"), Some(ArchiveFormat::Cbt));
    assert_eq!(ArchiveFormat::Cb7.label(), ".cb7 (7z)");
    assert_eq!(ArchiveFormat::Cbt.label(), ".cbt (tar)");
    // Generic container extensions stay out of scope.
    for ext in ["zip", "rar", "7z", "tar", "pdf", "epub"] {
        assert!(!is_supported_comic(&PathBuf::from(format!("issue.{ext}"))));
    }
    // Prefs persistence round-trips the new keys.
    for format in [ArchiveFormat::Cb7, ArchiveFormat::Cbt] {
        let prefs = Prefs {
            default_archive_format: format,
            ..Prefs::default()
        };
        let parsed = parse_prefs(&serialize_prefs(&prefs));
        assert_eq!(parsed.default_archive_format, format);
    }
}

#[test]
fn pipeline_converts_cb7_to_cbz_and_cbt_to_cb7() {
    let tmp = TempDir::new().unwrap();
    let out_dir = tmp.path().join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let pages = vec![
        ("chapter/001.png".into(), make_png(200, 300), false),
        ("chapter/002.png".into(), make_png(200, 300), false),
        ("ComicInfo.xml".into(), b"<ComicInfo/>".to_vec(), false),
        ("__MACOSX/._001.png".into(), b"junk".to_vec(), false),
    ];

    let src_cb7 = tmp.path().join("issue.cb7");
    build_sevenz_fixture(&src_cb7, &pages);
    let settings = Settings {
        archive_format: ArchiveFormat::Cbz,
        ..Settings::default()
    };
    let res = process_comic(&src_cb7, Some(&out_dir), settings, false).unwrap();
    let out = res.output_path.expect("convert must return output path");
    assert_eq!(out.extension().unwrap(), "cbz");
    assert_eq!(res.stats.images, 2);
    assert_eq!(res.stats.os_junk_removed, 1);
    assert_eq!(res.stats.comicinfo_preserved, 1);
    let names: Vec<String> = read_comic_entries(&out)
        .unwrap()
        .into_iter()
        .map(|(n, _, _)| n)
        .collect();
    assert!(names.iter().any(|n| n == "001.jpg"));
    assert!(names.iter().any(|n| n == "ComicInfo.xml"));

    let src_cbt = tmp.path().join("issue2.cbt");
    build_tar_fixture(&src_cbt, &pages);
    let settings = Settings {
        archive_format: ArchiveFormat::Cb7,
        ..Settings::default()
    };
    let res = process_comic(&src_cbt, Some(&out_dir), settings, false).unwrap();
    let out = res.output_path.expect("convert must return output path");
    assert_eq!(out.extension().unwrap(), "cb7");
    assert!(is_sevenz_magic(&out));
    assert!(!res.stats.cbr_zip_fallback);
    let names: Vec<String> = read_comic_entries(&out)
        .unwrap()
        .into_iter()
        .map(|(n, _, _)| n)
        .collect();
    assert!(names.iter().any(|n| n == "002.jpg"));
}

#[test]
fn cbt_round_trips_long_filenames_with_gnu_header() {
    let tmp = TempDir::new().unwrap();
    let long_dir = format!("series_{}", "a".repeat(120));
    let long_file = format!("chapter_{}_page_001.jpg", "b".repeat(120));
    let rel_path = format!("{long_dir}/{long_file}");
    assert!(rel_path.len() > 255);
    let entries = vec![(rel_path.clone(), vec![0xFF, 0xD8, 9, 8, 7], false)];
    let dest = tmp.path().join("long_names.cbt");
    let fallback = write_comic_archive(&dest, &entries, ArchiveFormat::Cbt).unwrap();
    assert!(!fallback);
    let read = read_comic_entries(&dest).unwrap();
    assert_eq!(file_entries(&read), file_entries(&entries));
}

#[test]
fn cb7_filter_junk_caps_declared_skipped_bytes() {
    // RV-07: solid 7z junk entries are capped at 4x max_total_bytes before decoding.
    let tmp = TempDir::new().unwrap();
    let cb7 = tmp.path().join("junk_heavy.cb7");
    let entries = vec![
        ("001.jpg".into(), vec![0xFF, 0xD8, 1, 2], false),
        ("junk.bin".into(), vec![0u8; 2048], false),
    ];
    build_sevenz_fixture(&cb7, &entries);
    // 2048 > 256 * 4 (1024) => rejected before decoding
    let err = read_sevenz_entries_with_limits_filtered(&cb7, 1024, 256, true).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::ArchiveTooLarge { .. })
    ));
    // 2048 <= 1024 * 4 (4096) => allowed with drained empty placeholder
    let ok = read_sevenz_entries_with_limits_filtered(&cb7, 1024, 1024, true).unwrap();
    assert_eq!(ok.len(), 2);
    let junk = ok.iter().find(|(n, _, _)| n == "junk.bin").unwrap();
    assert!(junk.1.is_empty());
}

#[test]
fn cbt_rejects_hard_link_entries() {
    let tmp = TempDir::new().unwrap();
    let cbt = tmp.path().join("hardlink.cbt");
    let file = std::fs::File::create(&cbt).unwrap();
    let mut builder = tar::Builder::new(file);
    let mut header = tar::Header::new_ustar();
    header.set_entry_type(tar::EntryType::Link);
    header.set_size(0);
    header.set_link_name("001.jpg").unwrap();
    builder
        .append_data(&mut header, "002.jpg", Cursor::new(Vec::new()))
        .unwrap();
    builder.finish().unwrap();

    let err = read_comic_entries(&cbt).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafeLink { .. })
    ));
}

#[test]
fn tar_filter_junk_skips_oversized_junk_entry() {
    let tmp = TempDir::new().unwrap();
    let cbt = tmp.path().join("junk_heavy.cbt");
    let entries = vec![
        ("001.jpg".into(), vec![0xFF, 0xD8, 1, 2], false),
        ("notes.txt".into(), vec![0u8; 4096], false),
    ];
    build_tar_fixture(&cbt, &entries);

    let err = read_tar_entries_with_limits_filtered(&cbt, 1024, 2048, false).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::EntryTooLarge { .. })
    ));

    let ok = read_tar_entries_with_limits_filtered(&cbt, 1024, 2048, true).unwrap();
    assert_eq!(ok.len(), 2);
    assert_eq!(ok[0].1, vec![0xFF, 0xD8, 1, 2]);
    assert!(ok[1].1.is_empty());
}
