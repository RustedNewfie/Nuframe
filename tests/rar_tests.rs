//! RAR/CBR archive listing, pre-extraction safety caps, quota watchdog,
//! timeout kills, tool path hygiene, and generated RAR4/RAR5 fixture tests.

use nuframe_comic_optimizer::{
    archive::{
        enforce_listing_limits, enforce_listing_limits_filtered, parse_bsdtar_listing,
        parse_unrar_listing, read_comic_entries, ListedEntry, MAX_ARCHIVE_BYTES,
        MAX_ARCHIVE_ENTRIES, MAX_ENTRY_BYTES,
    },
    error::NuframeError,
};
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

#[cfg(unix)]
fn write_fake_bin(dir: &TempDir, name: &str, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.path().join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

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

#[cfg(unix)]
#[test]
fn unsized_unrar_listing_is_refused_and_bsdtar_fallback_runs() {
    use nuframe_comic_optimizer::archive::read_rar_entries_with_bins;
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    let extracted = dir.path().join("unrar-extracted");
    // unrar listing omits Size: entirely (NR2-01 bypass before the fix).
    let unrar = write_fake_bin(
        &dir,
        "unrar.sh",
        &format!(
            "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n'\n  exit 0\nfi\ntouch \"{}\"\nexit 0\n",
            extracted.display()
        ),
    );
    let bsdtar = write_fake_bin(
        &dir,
        "bsdtar.sh",
        "#!/bin/sh\nif [ \"$1\" = \"-t\" ]; then\n  printf -- '-rw-r--r--  0 user  group         4 Jan  1  2020 001.jpg\\n'\n  exit 0\nfi\ndest=\"\"; prev=\"\"\nfor arg in \"$@\"; do if [ \"$prev\" = \"-C\" ]; then dest=\"$arg\"; fi; prev=\"$arg\"; done\nprintf 'good' > \"$dest/001.jpg\"\nexit 0\n",
    );
    let entries = read_rar_entries_with_bins(&archive, &unrar, &bsdtar).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].1, b"good");
    assert!(!extracted.exists(), "unsized unrar listing extracted");
}

#[cfg(unix)]
#[test]
fn rar_extraction_over_quota_is_killed() {
    use nuframe_comic_optimizer::archive::read_rar_entries_with_bins;
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    // Listing promises 10 bytes; extractor writes 24 MiB then sleeps.
    // The watchdog (listed total + 16 MiB slack) must kill it fast.
    let unrar = write_fake_bin(
        &dir,
        "unrar.sh",
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 10\\n'\n  exit 0\nfi\ndest=\"\"\nfor arg in \"$@\"; do dest=\"$arg\"; done\ndd if=/dev/zero of=\"${dest}001.jpg\" bs=1048576 count=24 2>/dev/null\nsleep 30\nexit 0\n",
    );
    let bsdtar = write_fake_bin(&dir, "bsdtar.sh", "#!/bin/sh\nexit 1\n");
    let started = std::time::Instant::now();
    let err = read_rar_entries_with_bins(&archive, &unrar, &bsdtar).unwrap_err();
    assert!(
        started.elapsed() < std::time::Duration::from_secs(20),
        "quota watchdog too slow: {:?}",
        started.elapsed()
    );
    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::ArchiveTooLarge { .. })
        ),
        "expected ArchiveTooLarge, got {err:#}"
    );
}

#[cfg(unix)]
#[test]
fn rar_extraction_count_mismatch_is_rejected() {
    use nuframe_comic_optimizer::archive::read_rar_entries_with_bins;
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    // Listing promises two files, extraction produces one (parser
    // differential, e.g. newline in a name).
    let unrar = write_fake_bin(
        &dir,
        "unrar.sh",
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 4\\n        Name: 002.jpg\\n        Type: File\\n        Size: 4\\n'\n  exit 0\nfi\ndest=\"\"\nfor arg in \"$@\"; do dest=\"$arg\"; done\nprintf 'good' > \"${dest}001.jpg\"\nexit 0\n",
    );
    let bsdtar = write_fake_bin(&dir, "bsdtar.sh", "#!/bin/sh\nexit 1\n");
    let err = read_rar_entries_with_bins(&archive, &unrar, &bsdtar).unwrap_err();
    assert!(
        format!("{err:#}").contains("mismatched"),
        "expected mismatch error, got {err:#}"
    );
}

#[cfg(unix)]
#[test]
fn resolve_tool_excludes_cwd_and_relative_path() {
    use nuframe_comic_optimizer::archive::resolve_tool_in_path;
    use std::os::unix::fs::PermissionsExt;
    let dir = TempDir::new().unwrap();
    let cwd = dir.path().join("cwd");
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&cwd).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    for d in [&cwd, &bin] {
        let tool = d.join("unrar");
        std::fs::write(&tool, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path_var = std::env::join_paths([&cwd, &bin]).unwrap();
    let resolved = resolve_tool_in_path("unrar", Some(&path_var), &cwd).unwrap();
    assert_eq!(resolved, bin.join("unrar"));
    // Only cwd on PATH -> not found (planted binary refused).
    let only_cwd = std::env::join_paths([&cwd]).unwrap();
    assert!(resolve_tool_in_path("unrar", Some(&only_cwd), &cwd).is_none());
    // Relative PATH entry ignored.
    let rel = std::ffi::OsString::from("bin");
    assert!(resolve_tool_in_path("unrar", Some(&rel), &cwd).is_none());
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
fn listing_parsers_handle_links_bad_sizes_special_modes_and_entry_cap() {
    let unrar = "\
        Name: sym.jpg
        Type: Symbolic Link
        Size: not-a-number

        Name: ch1
        Type: Folder
        Size: 0
";
    let parsed_unrar = parse_unrar_listing(unrar);
    assert_eq!(parsed_unrar.len(), 2);
    assert!(parsed_unrar[0].is_link);
    assert_eq!(parsed_unrar[0].size, None);
    assert!(parsed_unrar[1].is_dir);
    assert!(!parsed_unrar[1].is_link);

    let bsdtar = "\
short
-rw-r--r-- few tokens
brw-r--r--  0 root  disk      0, 0 Jan  1  2020 dev_blk
srw-r--r--  0 root  root         0 Jan  1  2020 sock_entry
";
    let parsed_bsdtar = parse_bsdtar_listing(bsdtar);
    assert_eq!(parsed_bsdtar.len(), 2, "{parsed_bsdtar:?}");
    assert!(parsed_bsdtar[0].is_link);
    assert!(parsed_bsdtar[1].is_link);

    // Empty directory name is allowed, while exceeding MAX_ARCHIVE_ENTRIES fails.
    let empty_dir = vec![ListedEntry {
        name: String::new(),
        size: Some(0),
        is_dir: true,
        is_link: false,
    }];
    assert!(enforce_listing_limits_filtered(&empty_dir, true).is_ok());

    let too_many: Vec<ListedEntry> = (0..=MAX_ARCHIVE_ENTRIES)
        .map(|i| ListedEntry {
            name: format!("{i}.jpg"),
            size: Some(1),
            is_dir: false,
            is_link: false,
        })
        .collect();
    let err = enforce_listing_limits_filtered(&too_many, false).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::TooManyEntries { .. })
    ));
}

#[test]
fn parse_bsdtar_listing_preserves_trailing_spaces() {
    let listing = "-rw-r--r--  1 user  staff  123 Jan  1  2020 001.jpg   \r\n";
    let parsed = parse_bsdtar_listing(listing);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "001.jpg   ");
    let err = enforce_listing_limits(&parsed).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafePath { .. })
    ));
}

#[cfg(unix)]
#[test]
fn rar_extraction_output_overflow_fails_closed_without_fallback() {
    let dir = TempDir::new().unwrap();
    let cbr = dir.path().join("overflow.cbr");
    std::fs::write(&cbr, b"Rar!\x1a\x07\x00").unwrap();
    let marker = dir.path().join("bsdtar_ran");
    let fake_unrar = write_fake_bin(
        &dir,
        "fake-unrar",
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf 'Name: 001.jpg\\nType: File\\nSize: 4\\n'\n  exit 0\nfi\nhead -c 1200000 /dev/zero | tr '\\0' 'x' >&2\nexit 0\n",
    );
    let fake_bsdtar = write_fake_bin(
        &dir,
        "fake-bsdtar",
        &format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
    );
    let err = nuframe_comic_optimizer::archive::read_rar_entries_with_bins_and_timeouts_filtered(
        &cbr,
        &fake_unrar,
        &fake_bsdtar,
        std::time::Duration::from_secs(5),
        std::time::Duration::from_secs(5),
        false,
    )
    .unwrap_err();
    assert!(!marker.exists(), "fallback tool must not run on overflow");
    assert!(
        err.to_string().contains("pipe caps") || err.to_string().contains("overflow"),
        "{err:#}"
    );
}
