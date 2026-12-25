//! Audit Wave 2 regression tests: NR-01/05/07/08/11/14.
use nuframe_comic_optimizer::{
    archive::{
        enforce_listing_limits, parse_bsdtar_listing, parse_unrar_listing, read_comic_entries,
        write_zip_max_compression, ListedEntry, MAX_ARCHIVE_BYTES, MAX_ENTRY_BYTES,
    },
    error::{localize_error, NuframeError},
    i18n::Language,
    imaging::{
        convert_image_entries, convert_image_entries_with_progress, gif_frame_count,
        is_animated_image, tiff_page_count,
    },
    pipeline::process_comic_with_progress,
    types::{is_safe_archive_path, validate_dimensions, Settings, Stats},
};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;

fn jpeg_bytes(w: u32, h: u32) -> Vec<u8> {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        w,
        h,
        image::Rgb([200, 30, 30]),
    ));
    let mut out = Vec::new();
    img.write_to(
        &mut std::io::Cursor::new(&mut out),
        image::ImageFormat::Jpeg,
    )
    .unwrap();
    out
}

fn cbz_with(
    dir: &TempDir,
    name: &str,
    entries: Vec<(String, Vec<u8>, bool)>,
) -> std::path::PathBuf {
    let path = dir.path().join(name);
    write_zip_max_compression(&path, &entries).unwrap();
    path
}

// ---------- NR-01: listing parsers + pre-extraction caps ----------

#[test]
fn unrar_and_bsdtar_listings_parse_and_enforce_caps() {
    let unrar = "\
Archive: test.cbr
Details: RAR 5

        Name: 001.jpg
        Type: File
        Size: 12345
        Packed size: 12000

        Name: sub/002.jpg
        Type: File
        Size: 999

        Name: sub
        Type: Directory
        Size: 0
";
    let listed = parse_unrar_listing(unrar);
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].size, Some(12345));
    assert!(listed[2].is_dir);
    enforce_listing_limits(&listed).unwrap();

    let bsdtar = "\
-rw-r--r--  0 user  group     12345 Jan  1  2020 001.jpg
lrwxrwxrwx  0 user  group         0 Jan  1  2020 evil.jpg -> /etc/passwd
drwxr-xr-x  0 user  group         0 Jan  1  2020 sub/
-rw-r--r-- user/group 777 2020-01-01 00:00 gnu name.jpg
";
    let listed = parse_bsdtar_listing(bsdtar);
    assert_eq!(listed.len(), 4, "{listed:?}");
    assert_eq!(listed[0].size, Some(12345));
    assert!(listed[1].is_link);
    assert_eq!(listed[3].size, Some(777));
    assert_eq!(listed[3].name, "gnu name.jpg");
    // Link entry rejects the whole archive before extraction.
    let err = enforce_listing_limits(&listed).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafeLink { .. })
    ));

    // RAR bomb: total declared size over the cap.
    let bomb: Vec<ListedEntry> = (0..9)
        .map(|i| ListedEntry {
            name: format!("{i}.jpg"),
            size: Some(MAX_ENTRY_BYTES),
            is_dir: false,
            is_link: false,
        })
        .collect();
    const _: () = assert!(9 * MAX_ENTRY_BYTES > MAX_ARCHIVE_BYTES);
    assert!(matches!(
        enforce_listing_limits(&bomb)
            .unwrap_err()
            .downcast_ref::<NuframeError>(),
        Some(NuframeError::ArchiveTooLarge { .. })
    ));
    // Single oversized entry.
    let big = vec![ListedEntry {
        name: "a.jpg".into(),
        size: Some(MAX_ENTRY_BYTES + 1),
        is_dir: false,
        is_link: false,
    }];
    assert!(matches!(
        enforce_listing_limits(&big)
            .unwrap_err()
            .downcast_ref::<NuframeError>(),
        Some(NuframeError::EntryTooLarge { .. })
    ));
    // Unsafe path in listing.
    let evil = vec![ListedEntry {
        name: "../evil.jpg".into(),
        size: Some(1),
        is_dir: false,
        is_link: false,
    }];
    assert!(matches!(
        enforce_listing_limits(&evil)
            .unwrap_err()
            .downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafePath { .. })
    ));
}

#[cfg(unix)]
fn write_fake_bin(dir: &TempDir, name: &str, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.path().join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn rar_bomb_listing_rejected_before_extraction() {
    use nuframe_comic_optimizer::archive::read_rar_entries_with_bins;
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("bomb.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    let marker = dir.path().join("extracted.marker");
    let script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: big.jpg\\n        Type: File\\n        Size: {}\\n'\n  exit 0\nfi\ntouch \"{}\"\nexit 0\n",
        MAX_ARCHIVE_BYTES + 1,
        marker.display()
    );
    let unrar = write_fake_bin(&dir, "fake-unrar.sh", &script);
    let bsdtar = write_fake_bin(&dir, "fake-bsdtar.sh", "#!/bin/sh\nexit 1\n");
    let err = read_rar_entries_with_bins(&archive, &unrar, &bsdtar).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::EntryTooLarge { .. } | NuframeError::ArchiveTooLarge { .. })
    ));
    assert!(!marker.exists(), "extraction ran despite bomb listing");
}

#[cfg(unix)]
#[test]
fn hanging_rar_extractor_is_killed_on_timeout() {
    use nuframe_comic_optimizer::archive::read_rar_entries_with_bins_and_timeouts;
    use std::time::{Duration, Instant};
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("hang.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    let script = "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 10\\n'\n  exit 0\nfi\nsleep 30\n";
    let unrar = write_fake_bin(&dir, "fake-unrar.sh", script);
    let bsdtar = write_fake_bin(&dir, "fake-bsdtar.sh", "#!/bin/sh\nexit 1\n");
    let started = Instant::now();
    let err = read_rar_entries_with_bins_and_timeouts(
        &archive,
        &unrar,
        &bsdtar,
        Duration::from_secs(5),
        Duration::from_millis(300),
    )
    .unwrap_err();
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "hang not killed"
    );
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::RarTimeout { .. })
    ));
}

#[cfg(unix)]
#[test]
fn collect_rejects_hardlinks() {
    use nuframe_comic_optimizer::archive::collect_dir_entries_with_limits;
    let root = TempDir::new().unwrap();
    let outside = TempDir::new().unwrap();
    let secret = outside.path().join("secret.txt");
    std::fs::write(&secret, b"secret").unwrap();
    // Same filesystem in practice for TempDir; skip if hard link fails.
    if std::fs::hard_link(&secret, root.path().join("linked.txt")).is_err() {
        return;
    }
    let mut out = Vec::new();
    let mut total = 0u64;
    let err =
        collect_dir_entries_with_limits(root.path(), root.path(), &mut out, &mut total, 1024, 4096)
            .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafeLink { .. })
    ));
}

// ---------- NR-05: skip + report corrupt pages ----------

#[test]
fn corrupt_page_skipped_good_pages_convert() {
    let dir = TempDir::new().unwrap();
    let src = cbz_with(
        &dir,
        "mixed.cbz",
        vec![
            ("001.jpg".into(), jpeg_bytes(16, 16), false),
            ("002.jpg".into(), b"not a jpeg at all".to_vec(), false),
            ("003.jpg".into(), jpeg_bytes(16, 16), false),
        ],
    );
    let out = TempDir::new().unwrap();
    let res = process_comic_with_progress(
        &src,
        Some(out.path()),
        Settings::default(),
        false,
        None,
        None,
    )
    .unwrap();
    assert_eq!(res.stats.images, 2);
    assert_eq!(res.stats.issues, 1);
    assert!(res.stats.warnings.iter().any(|w| matches!(
        w,
        NuframeError::PageSkipped { name } if name == "002.jpg"
    )));
    let written = read_comic_entries(res.output_path.as_ref().unwrap()).unwrap();
    assert_eq!(written.len(), 2);
}

#[test]
fn all_corrupt_pages_fail_without_output() {
    let dir = TempDir::new().unwrap();
    let src = cbz_with(
        &dir,
        "bad.cbz",
        vec![("001.jpg".into(), b"junk".to_vec(), false)],
    );
    let out = TempDir::new().unwrap();
    let err = process_comic_with_progress(
        &src,
        Some(out.path()),
        Settings::default(),
        false,
        None,
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::NoConvertiblePages { .. })
    ));
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

// ---------- NR-07: EXIF orientation, animation, multipage, ICC ----------

fn jpeg_with_exif_orientation(orientation: u16) -> Vec<u8> {
    let base = jpeg_bytes(8, 4);
    // APP1 segment: "Exif\0\0" + little-endian TIFF, one IFD entry
    // (tag 0x0112 Orientation, SHORT, count 1).
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0\x08\0\0\0");
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&0x0112u16.to_le_bytes());
    tiff.extend_from_slice(&3u16.to_le_bytes());
    tiff.extend_from_slice(&1u32.to_le_bytes());
    tiff.extend_from_slice(&orientation.to_le_bytes());
    tiff.extend_from_slice(&[0, 0]);
    tiff.extend_from_slice(&0u32.to_le_bytes());
    let mut app1 = Vec::new();
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    let seg_len = (app1.len() + 2) as u16;
    let mut out = Vec::new();
    out.extend_from_slice(&base[..2]); // SOI
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&seg_len.to_be_bytes());
    out.extend_from_slice(&app1);
    out.extend_from_slice(&base[2..]);
    out
}

#[test]
fn exif_orientation_applied_to_pages() {
    // Orientation 6 = rotate 90 CW: 8x4 stored becomes 4x8 displayed.
    let mut entries = vec![("001.jpg".into(), jpeg_with_exif_orientation(6), false)];
    let mut stats = Stats::default();
    convert_image_entries(
        &mut entries,
        Settings {
            limits: None,
            ..Settings::default()
        },
        &mut stats,
    )
    .unwrap();
    assert_eq!(stats.images, 1);
    let decoded = image::load_from_memory(&entries[0].1).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (4, 8));
}

#[test]
fn animated_and_multipage_detection() {
    // Two-frame GIF via the image crate encoder.
    let mut gif = Vec::new();
    {
        let frame = |v: u8| {
            image::Frame::new(image::RgbaImage::from_pixel(
                4,
                4,
                image::Rgba([v, v, v, 255]),
            ))
        };
        let mut enc = image::codecs::gif::GifEncoder::new(&mut gif);
        enc.encode_frames([frame(10), frame(200)]).unwrap();
    }
    assert_eq!(gif_frame_count(&gif), 2);
    let mut entries = vec![("001.gif".into(), gif, false)];
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert!(stats
        .warnings
        .iter()
        .any(|w| matches!(w, NuframeError::AnimatedFirstFrame { .. })));

    // Synthetic APNG header (acTL before IDAT) and animated WebP chunk.
    let mut apng = b"\x89PNG\r\n\x1a\n".to_vec();
    apng.extend_from_slice(&8u32.to_be_bytes());
    apng.extend_from_slice(b"acTL");
    apng.extend_from_slice(&[0u8; 12]);
    assert!(is_animated_image(&apng));
    let mut webp = b"RIFF\x10\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0".to_vec();
    webp.extend_from_slice(&[0u8; 6]);
    assert!(is_animated_image(&webp));
    assert!(!is_animated_image(&jpeg_bytes(4, 4)));

    // Synthetic 2-IFD TIFF header.
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II*\0\x08\0\0\0"); // first IFD at 8
    tiff.extend_from_slice(&0u16.to_le_bytes()); // 0 entries
    tiff.extend_from_slice(&14u32.to_le_bytes()); // next IFD at 14
    tiff.extend_from_slice(&0u16.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());
    assert_eq!(tiff_page_count(&tiff), 2);
    assert_eq!(tiff_page_count(&jpeg_bytes(4, 4)), 0);
}

// ---------- NR-08: per-page cancel + progress ----------

#[test]
fn cancel_and_progress_are_per_page() {
    let mut entries: Vec<_> = (1..=3)
        .map(|i| (format!("00{i}.jpg"), jpeg_bytes(8, 8), false))
        .collect();
    let cancel = AtomicBool::new(true);
    let mut stats = Stats::default();
    let err = convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&cancel),
        None,
    )
    .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::Cancelled)
    ));
    assert_eq!(stats.images, 0);

    // The cancelled call drained the page buffers out of `entries`
    // (workers take ownership), so rebuild fresh entries for part two.
    let mut entries: Vec<_> = (1..=3)
        .map(|i| (format!("00{i}.jpg"), jpeg_bytes(8, 8), false))
        .collect();
    let seen = std::sync::Mutex::new(Vec::new());
    let report = |done: usize, total: usize| seen.lock().unwrap().push((done, total));
    let mut stats = Stats::default();
    convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&AtomicBool::new(false)),
        Some(&report),
    )
    .unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![(1, 3), (2, 3), (3, 3)]);
    assert_eq!(stats.images, 3);
}

// ---------- NR-11: typed errors localized in all 44 languages ----------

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

// ---------- NR-14: property tests + generated RAR fixtures ----------

proptest::proptest! {
    #[test]
    fn safe_path_predicate_rejects_traversal_and_reserved(
        seg in "[a-zA-Z0-9_.-]{0,12}",
        prefix in proptest::sample::select(vec!["", "/", "\\", "../", "a/../", "a/./", "a//"]),
    ) {
        let candidate = format!("{prefix}{seg}");
        if !prefix.is_empty() {
            proptest::prop_assert!(!is_safe_archive_path(&candidate), "{candidate:?}");
        }
    }

    #[test]
    fn safe_path_predicate_rejects_control_and_ads(
        name in "[a-z]{1,8}",
        bad in proptest::sample::select(vec![':', '<', '>', '"', '|', '?', '*', '\u{1}', '\u{7f}']),
    ) {
        let candidate = format!("{name}{bad}.jpg");
        proptest::prop_assert!(!is_safe_archive_path(&candidate), "{candidate:?}");
        proptest::prop_assert!(!is_safe_archive_path("CON.jpg"));
        proptest::prop_assert!(!is_safe_archive_path("dir/nul"));
        proptest::prop_assert!(!is_safe_archive_path("trailing./x.jpg"));
        proptest::prop_assert!(is_safe_archive_path("chapter 1/001.jpg"));
    }

    #[test]
    fn natural_cmp_is_antisymmetric(
        a in "[a-zA-Z0-9]{0,10}",
        b in "[a-zA-Z0-9]{0,10}",
    ) {
        use nuframe_comic_optimizer::archive::natural_cmp;
        proptest::prop_assert_eq!(natural_cmp(&a, &b), natural_cmp(&b, &a).reverse());
        proptest::prop_assert_eq!(natural_cmp(&a, &a), std::cmp::Ordering::Equal);
    }
}

/// Minimal stored (uncompressed) RAR4 archive builder (NR-14): no
/// proprietary `rar` needed to produce the fixture.
fn build_rar4_store(files: &[(&str, &[u8])]) -> Vec<u8> {
    fn block(kind: u8, flags: u16, extra: &[u8], data: &[u8]) -> Vec<u8> {
        let head_size = (7 + extra.len()) as u16;
        let mut body = vec![kind];
        body.extend_from_slice(&flags.to_le_bytes());
        body.extend_from_slice(&head_size.to_le_bytes());
        body.extend_from_slice(extra);
        let crc = crc32(&body) as u16;
        let mut out = crc.to_le_bytes().to_vec();
        out.extend_from_slice(&body);
        out.extend_from_slice(data);
        out
    }
    let mut out = b"Rar!\x1a\x07\x00".to_vec();
    out.extend(block(0x73, 0x0000, &[0; 6], &[])); // MAIN_HEAD
    for (name, data) in files {
        let mut extra = Vec::new();
        extra.extend_from_slice(&(data.len() as u32).to_le_bytes()); // PACK_SIZE
        extra.extend_from_slice(&(data.len() as u32).to_le_bytes()); // UNP_SIZE
        extra.push(2); // HOST_OS = Unix
        extra.extend_from_slice(&crc32(data).to_le_bytes()); // FILE_CRC
        extra.extend_from_slice(&0u32.to_le_bytes()); // FTIME
        extra.push(20); // UNP_VER
        extra.push(0x30); // METHOD = store
        extra.extend_from_slice(&(name.len() as u16).to_le_bytes());
        extra.extend_from_slice(&0o100644u32.to_le_bytes()); // ATTR
        extra.extend_from_slice(name.as_bytes());
        out.extend(block(0x74, 0x8000, &extra, data)); // FILE_HEAD + data
    }
    out.extend(block(0x7B, 0x0000, &[], &[])); // ENDARC_HEAD
    out
}

/// Minimal stored RAR5 archive builder (NR-14).
fn build_rar5_store(files: &[(&str, &[u8])]) -> Vec<u8> {
    fn vint(mut v: u64, out: &mut Vec<u8>) {
        loop {
            let mut b = (v & 0x7F) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            out.push(b);
            if v == 0 {
                break;
            }
        }
    }
    fn header(kind: u64, flags: u64, body: &[u8], data: &[u8]) -> Vec<u8> {
        let mut inner = Vec::new();
        vint(kind, &mut inner);
        vint(flags, &mut inner);
        if flags & 0x0002 != 0 {
            vint(data.len() as u64, &mut inner); // data area size
        }
        inner.extend_from_slice(body);
        let mut sized = Vec::new();
        vint(inner.len() as u64, &mut sized);
        sized.extend_from_slice(&inner);
        let mut out = crc32(&sized).to_le_bytes().to_vec();
        out.extend_from_slice(&sized);
        out.extend_from_slice(data);
        out
    }
    let mut out = b"Rar!\x1a\x07\x01\x00".to_vec();
    let mut main_body = Vec::new();
    vint(0, &mut main_body); // archive flags
    out.extend(header(1, 0, &main_body, &[]));
    for (name, data) in files {
        let mut body = Vec::new();
        vint(0x0004, &mut body); // file flags: data CRC present
        vint(data.len() as u64, &mut body); // unpacked size
        vint(0o100644, &mut body); // attributes
        body.extend_from_slice(&crc32(data).to_le_bytes());
        vint(0, &mut body); // compression info: version 0, method store
        vint(1, &mut body); // host OS = Unix
        vint(name.len() as u64, &mut body);
        body.extend_from_slice(name.as_bytes());
        out.extend(header(2, 0x0002, &body, data));
    }
    let mut end_body = Vec::new();
    vint(0, &mut end_body); // end flags
    out.extend(header(5, 0, &end_body, &[]));
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

#[test]
#[ignore = "requires system unrar or bsdtar"]
fn generated_rar4_rar5_fixtures_extract_when_tool_available() {
    let page = jpeg_bytes(16, 16);
    for (label, bytes) in [
        (
            "rar4",
            build_rar4_store(&[("001.jpg", &page), ("002.jpg", &page)]),
        ),
        (
            "rar5",
            build_rar5_store(&[("001.jpg", &page), ("002.jpg", &page)]),
        ),
    ] {
        assert!(bytes.starts_with(b"Rar!"), "{label} magic");
        let dir = TempDir::new().unwrap();
        let path = dir.path().join(format!("{label}.cbr"));
        std::fs::write(&path, &bytes).unwrap();
        let has_tool = ["unrar", "bsdtar"].iter().any(|bin| {
            std::process::Command::new(bin)
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok()
        });
        if has_tool {
            let entries = read_comic_entries(&path)
                .unwrap_or_else(|e| panic!("{label} extraction failed: {e:#}"));
            assert_eq!(entries.len(), 2, "{label}");
            assert_eq!(entries[0].1, page, "{label} page bytes");
        }
    }
}

#[test]
fn parse_bsdtar_listing_only_flags_links_by_mode() {
    let listing = "\
-rw-r--r--  0 user  group       100 Jan  1  2020 vol1 -> vol2.jpg
-rw-r--r--  0 user  group       200 Jan  1  2020 a link to b.jpg
lrwxrwxrwx  0 user  group         0 Jan  1  2020 sym.jpg -> /etc/passwd
hrw-r--r--  0 user  group         0 Jan  1  2020 hard.jpg link to target.jpg
";
    let listed = parse_bsdtar_listing(listing);
    assert_eq!(listed.len(), 4, "{listed:?}");
    assert!(!listed[0].is_link);
    assert_eq!(listed[0].name, "vol1 -> vol2.jpg");
    assert!(!listed[1].is_link);
    assert_eq!(listed[1].name, "a link to b.jpg");
    assert!(listed[2].is_link);
    assert_eq!(listed[2].name, "sym.jpg");
    assert!(listed[3].is_link);
    assert_eq!(listed[3].name, "hard.jpg");
}

#[test]
fn image_header_scanners_handle_overflowing_chunk_lengths() {
    // PNG with u32::MAX chunk length (must not overflow pos + len + 12).
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&u32::MAX.to_be_bytes());
    png.extend_from_slice(b"XXXX");
    assert!(!is_animated_image(&png));

    // WebP with u32::MAX chunk length (must not overflow len + (len % 2) + 8).
    let mut webp = b"RIFF\x10\0\0\0WEBPVP8X".to_vec();
    webp.extend_from_slice(&u32::MAX.to_le_bytes());
    webp.extend_from_slice(&[0u8; 8]);
    assert!(!is_animated_image(&webp));

    // TIFF with crafted huge IFD offset and huge entry count.
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&(u32::MAX - 1).to_le_bytes());
    assert_eq!(tiff_page_count(&tiff), 0);

    let mut tiff_huge_count = b"II*\0\x08\0\0\0".to_vec();
    tiff_huge_count.extend_from_slice(&u16::MAX.to_le_bytes());
    assert_eq!(tiff_page_count(&tiff_huge_count), 1);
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
fn dynamic_work_stealing_reports_monotonic_progress_on_mixed_sizes() {
    let mut entries: Vec<_> = (1..=6u32)
        .map(|i| (format!("00{i}.jpg"), jpeg_bytes(i * 12, i * 16), false))
        .collect();
    let seen = std::sync::Mutex::new(Vec::new());
    let report = |done: usize, total: usize| seen.lock().unwrap().push((done, total));
    let mut stats = Stats::default();
    convert_image_entries_with_progress(
        &mut entries,
        Settings::default(),
        &mut stats,
        Some(&AtomicBool::new(false)),
        Some(&report),
    )
    .unwrap();
    let progress = seen.into_inner().unwrap();
    assert_eq!(
        progress,
        vec![(1, 6), (2, 6), (3, 6), (4, 6), (5, 6), (6, 6)]
    );
    assert_eq!(stats.images, 6);
}
