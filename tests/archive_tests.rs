#[cfg(unix)]
use nuframe_comic_optimizer::archive::{
    collect_dir_entries_with_limits, read_rar_entries_with_bins,
    read_rar_entries_with_bins_and_timeouts_filtered_cancellable,
};
use nuframe_comic_optimizer::{
    archive::{
        copy_file_noclobber, enforce_listing_limits, enforce_listing_limits_filtered,
        ensure_trailing_separator, entry_file_name, is_comicinfo_entry, is_name_filtered_entry,
        is_os_junk_entry, is_sevenz_magic, is_tar_magic, non_destructive_output_path,
        parse_bsdtar_listing, prepare_rar_staging_entries, read_comic_entries,
        read_sevenz_entries_with_limits_filtered_cancellable, read_tar_entries_with_limits,
        read_tar_entries_with_limits_filtered_cancellable, read_zip_entries_with_limits,
        read_zip_entries_with_limits_filtered, read_zip_entries_with_limits_filtered_cancellable,
        scrub_and_flatten_entries, sort_entries_natural, unique_path_in_dir, unique_root_name,
        write_comic_archive, write_comic_archive_noclobber, write_zip_max_compression,
        write_zip_max_compression_cancellable, ListedEntry, MAX_ARCHIVE_BYTES, MAX_ENTRY_BYTES,
    },
    error::NuframeError,
    types::ArchiveFormat,
};
#[cfg(unix)]
use std::path::Path;
use std::{collections::HashSet, io::Write, sync::atomic::AtomicBool};
use tempfile::TempDir;
use zip::{write::SimpleFileOptions, ZipWriter};

#[test]
fn detects_common_os_junk_entries() {
    assert!(is_os_junk_entry("__MACOSX/._001.jpg"));
    assert!(is_os_junk_entry("ch1/.DS_Store"));
    assert!(is_os_junk_entry("Thumbs.db"));
    assert!(is_os_junk_entry("desktop.ini"));
    assert!(!is_os_junk_entry("ch1/001.jpg"));
}

#[test]
fn scrubs_junk_and_flattens_nested_subfolders_without_collisions() {
    let raw = vec![
        ("vol1/ch1/001.jpg".into(), vec![1], false),
        ("vol1/ch2/001.jpg".into(), vec![2], false),
        ("__MACOSX/._001.jpg".into(), vec![3], false),
        ("vol1/ComicInfo.xml".into(), vec![4], false),
        ("vol1/.DS_Store".into(), vec![5], false),
    ];
    let (kept, os_junk, non_img, flattened, comicinfo) = scrub_and_flatten_entries(raw, true, true);
    // NR-04: ComicInfo.xml is preserved at the root by default.
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[0].0, "001.jpg");
    assert_eq!(kept[1].0, "001_1.jpg");
    assert_eq!(kept[2].0, "ComicInfo.xml");
    assert_eq!(os_junk, 2);
    assert_eq!(non_img, 0);
    assert_eq!(flattened, 3);
    assert_eq!(comicinfo, 1);
}

#[test]
fn unique_root_name_is_case_insensitive() {
    let mut used = HashSet::new();
    assert_eq!(unique_root_name("Page.png", &mut used), "Page.png");
    assert_eq!(unique_root_name("page.png", &mut used), "page_1.png");
}

#[test]
fn output_path_never_overwrites_existing_files() {
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("issue.cbz");
    std::fs::write(&src, b"dummy").unwrap();
    let next = non_destructive_output_path(dir.path(), &src, ArchiveFormat::Cbz);
    assert_eq!(next.file_name().unwrap(), "issue-1.cbz");
}

#[test]
fn write_zip_max_compression_refuses_to_overwrite_existing_file() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("existing.cbz");
    std::fs::write(&target, b"original-bytes").unwrap();
    let err = write_zip_max_compression(&target, &[("001.jpg".into(), vec![1, 2, 3], false)]);
    assert!(err.is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"original-bytes");
}

#[test]
fn noclobber_writer_assigns_sequential_suffixes() {
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("series.cbz");
    let entries = vec![("001.txt".into(), b"hello".to_vec(), false)];

    let (first, fallback1) =
        write_comic_archive_noclobber(dir.path(), &src, &entries, ArchiveFormat::Cbz).unwrap();
    let (second, fallback2) =
        write_comic_archive_noclobber(dir.path(), &src, &entries, ArchiveFormat::Cbz).unwrap();
    let (third, fallback3) =
        write_comic_archive_noclobber(dir.path(), &src, &entries, ArchiveFormat::Cbz).unwrap();

    assert!(!fallback1 && !fallback2 && !fallback3);
    assert_eq!(first.file_name().unwrap(), "series.cbz");
    assert_eq!(second.file_name().unwrap(), "series-1.cbz");
    assert_eq!(third.file_name().unwrap(), "series-2.cbz");
}

#[test]
fn zip_reader_rejects_path_traversal_and_enforces_size_limits() {
    let dir = TempDir::new().unwrap();
    let traversal = dir.path().join("traversal.cbz");
    {
        let file = std::fs::File::create(&traversal).unwrap();
        let mut writer = ZipWriter::new(file);
        writer
            .start_file("../evil.jpg", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"evil").unwrap();
        writer.finish().unwrap();
    }
    assert!(read_comic_entries(&traversal).is_err());

    let limited = dir.path().join("limited.cbz");
    write_zip_max_compression(
        &limited,
        &[
            ("a.bin".into(), vec![0u8; 64], false),
            ("b.bin".into(), vec![0u8; 64], false),
        ],
    )
    .unwrap();
    assert!(read_zip_entries_with_limits(&limited, 32, 1024).is_err());
    assert!(read_zip_entries_with_limits(&limited, 128, 100).is_err());
    assert_eq!(
        read_zip_entries_with_limits(&limited, 128, 128)
            .unwrap()
            .len(),
        2
    );
}

#[cfg(unix)]
#[test]
fn collect_dir_entries_rejects_symlinks() {
    let root = TempDir::new().unwrap();
    let secret = TempDir::new().unwrap();
    let secret_file = secret.path().join("secret.txt");
    std::fs::write(&secret_file, b"secret").unwrap();
    std::os::unix::fs::symlink(&secret_file, root.path().join("link.txt")).unwrap();

    let mut out = Vec::new();
    let mut total = 0u64;
    assert!(collect_dir_entries_with_limits(
        root.path(),
        root.path(),
        &mut out,
        &mut total,
        1024,
        4096
    )
    .is_err());
}

#[test]
fn ensure_trailing_separator_appends_only_when_missing() {
    let dir = TempDir::new().unwrap();
    let sep = std::path::MAIN_SEPARATOR;
    let appended = ensure_trailing_separator(dir.path());
    assert!(appended.to_string_lossy().ends_with(sep));

    let mut already = dir.path().as_os_str().to_os_string();
    already.push(sep.to_string());
    let preserved = ensure_trailing_separator(std::path::Path::new(&already));
    assert_eq!(preserved, already);
}

#[test]
fn copy_file_noclobber_cleans_up_on_error_and_preserves_existing() {
    let dir = TempDir::new().unwrap();
    let missing_src = dir.path().join("missing.rar");
    let failed_dest = dir.path().join("partial.cbr");
    assert!(copy_file_noclobber(&missing_src, &failed_dest).is_err());
    assert!(
        !failed_dest.exists(),
        "failed noclobber copy must remove newly created destination"
    );

    let existing = dir.path().join("existing.cbr");
    std::fs::write(&existing, b"keep-me").unwrap();
    let src = dir.path().join("source.rar");
    std::fs::write(&src, b"new-bytes").unwrap();
    let err = copy_file_noclobber(&src, &existing).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read(&existing).unwrap(), b"keep-me");

    let copied = dir.path().join("copied.cbr");
    copy_file_noclobber(&src, &copied).unwrap();
    assert_eq!(std::fs::read(&copied).unwrap(), b"new-bytes");
}

#[cfg(unix)]
#[test]
fn unrar_failure_falls_back_to_fresh_tempdir_for_bsdtar() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let fake_archive = dir.path().join("sample.cbr");
    std::fs::write(&fake_archive, b"not-a-real-rar").unwrap();
    let arg_log = dir.path().join("unrar-args.txt");

    // Fake unrar: lists fine (NR-01 pre-list), then fails extraction after
    // dropping a partial file into its destination.
    let fake_unrar = dir.path().join("fake-unrar.sh");
    let unrar_script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: partial.jpg\\n        Type: File\\n        Size: 7\\n'\n  exit 0\nfi\nprintf '%s\\n' \"$@\" > \"{}\"\ndest=\"\"\nfor arg in \"$@\"; do dest=\"$arg\"; done\nprintf 'partial' > \"${{dest}}partial.jpg\"\nexit 1\n",
        arg_log.display()
    );
    std::fs::write(&fake_unrar, unrar_script).unwrap();
    std::fs::set_permissions(&fake_unrar, std::fs::Permissions::from_mode(0o755)).unwrap();

    // Fake bsdtar: lists one page, extracts it into the -C directory.
    let fake_bsdtar = dir.path().join("fake-bsdtar.sh");
    let bsdtar_script = "#!/bin/sh\nif [ \"$1\" = \"-t\" ]; then\n  printf -- '-rw-r--r--  0 user  group         4 Jan  1  2020 001.jpg\\n'\n  exit 0\nfi\ndest=\"\"\nprev=\"\"\nfor arg in \"$@\"; do\n  if [ \"$prev\" = \"-C\" ]; then dest=\"$arg\"; fi\n  prev=\"$arg\"\ndone\nprintf 'good' > \"$dest/001.jpg\"\nexit 0\n";
    std::fs::write(&fake_bsdtar, bsdtar_script).unwrap();
    std::fs::set_permissions(&fake_bsdtar, std::fs::Permissions::from_mode(0o755)).unwrap();

    let entries = read_rar_entries_with_bins(&fake_archive, &fake_unrar, &fake_bsdtar).unwrap();
    assert_eq!(entries.len(), 1, "partial unrar output leaked: {entries:?}");
    assert_eq!(entries[0].0, "001.jpg");
    assert_eq!(entries[0].1, b"good");

    let logged = std::fs::read_to_string(&arg_log).unwrap();
    let args: Vec<&str> = logged.lines().collect();
    assert!(args.contains(&"-p-"), "unrar missing -p-: {args:?}");
    let last_arg = args.last().copied().unwrap_or("");
    assert!(
        last_arg.ends_with(std::path::MAIN_SEPARATOR),
        "unrar destination missing trailing separator: {last_arg:?}"
    );
    assert!(Path::new(last_arg).is_absolute());
}

#[test]
fn natural_sort_orders_pages_numerically() {
    // NR-03
    use nuframe_comic_optimizer::archive::natural_cmp;
    let mut names = vec![
        "10.jpg",
        "2.jpg",
        "001a.jpg",
        "1.jpg",
        "Page3.jpg",
        "page20.jpg",
    ];
    names.sort_by(|a, b| natural_cmp(a, b));
    assert_eq!(
        names,
        vec![
            "1.jpg",
            "001a.jpg",
            "2.jpg",
            "10.jpg",
            "Page3.jpg",
            "page20.jpg"
        ]
    );
}

#[test]
fn dedupe_case_insensitive_without_flatten_and_duplicate_write_rejected() {
    // NR-15
    let raw = vec![
        ("ch1/Page.jpg".into(), vec![1], false),
        ("ch1/page.jpg".into(), vec![2], false),
        ("PAGE.jpg".into(), vec![3], false),
        ("page.jpg".into(), vec![4], false),
    ];
    let (kept, ..) = scrub_and_flatten_entries(raw, true, false);
    let names: Vec<&str> = kept.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names.len(), 4);
    let mut lower: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    lower.sort();
    lower.dedup();
    assert_eq!(lower.len(), 4, "no case-insensitive duplicates: {names:?}");

    let dir = TempDir::new().unwrap();
    let dup = vec![
        ("001.jpg".into(), vec![1], false),
        ("001.JPG".into(), vec![2], false),
    ];
    assert!(write_zip_max_compression(&dir.path().join("dup.cbz"), &dup).is_err());
}

#[test]
fn zip_stores_compressed_pages_and_deflates_text() {
    // NR-09
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("methods.cbz");
    let entries = vec![
        ("001.jpg".into(), vec![7u8; 4096], false),
        ("002.png".into(), vec![8u8; 4096], false),
        ("ComicInfo.xml".into(), b"<ComicInfo/>".repeat(512), false),
    ];
    write_zip_max_compression(&target, &entries).unwrap();
    let file = std::fs::File::open(&target).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    for i in 0..zip.len() {
        let e = zip.by_index(i).unwrap();
        let name = e.name().unwrap().into_owned();
        let expected = if name.ends_with(".xml") {
            zip::CompressionMethod::Deflated
        } else {
            zip::CompressionMethod::Stored
        };
        assert_eq!(e.compression(), expected, "{name}");
    }
}

#[cfg(unix)]
#[test]
fn collect_dir_entries_rejects_excessive_nesting() {
    // AUD-03
    let root = TempDir::new().unwrap();
    let mut nested = root.path().to_path_buf();
    for i in 0..66 {
        nested = nested.join(format!("d{i}"));
    }
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(nested.join("001.jpg"), b"x").unwrap();

    let mut out = Vec::new();
    let mut total = 0u64;
    assert!(collect_dir_entries_with_limits(
        root.path(),
        root.path(),
        &mut out,
        &mut total,
        1024,
        4096
    )
    .is_err());
}

#[test]
fn enforce_listing_limits_rejects_empty_non_dir_overflow_and_honors_filter_junk() {
    // AUD-09
    let empty_file = vec![ListedEntry {
        name: String::new(),
        size: Some(1),
        is_dir: false,
        is_link: false,
    }];
    assert!(enforce_listing_limits(&empty_file).is_err());

    let overflow = vec![
        ListedEntry {
            name: "a.jpg".into(),
            size: Some(MAX_ENTRY_BYTES),
            is_dir: false,
            is_link: false,
        },
        ListedEntry {
            name: "b.jpg".into(),
            size: Some(u64::MAX),
            is_dir: false,
            is_link: false,
        },
    ];
    assert!(enforce_listing_limits(&overflow).is_err());

    let junk_heavy = vec![
        ListedEntry {
            name: "001.jpg".into(),
            size: Some(1024),
            is_dir: false,
            is_link: false,
        },
        ListedEntry {
            name: "notes.txt".into(),
            size: Some(MAX_ARCHIVE_BYTES + 1),
            is_dir: false,
            is_link: false,
        },
    ];
    assert!(enforce_listing_limits_filtered(&junk_heavy, false).is_err());
    assert!(enforce_listing_limits_filtered(&junk_heavy, true).is_ok());
}

#[test]
fn prepare_rar_staging_entries_validates_switches_listfiles_and_normalizes() {
    // AUD-10
    assert!(prepare_rar_staging_entries(&[]).unwrap().is_empty());

    let entries = [("ch1\\001.jpg".into(), vec![1, 2], false)];
    let norm = prepare_rar_staging_entries(&entries).unwrap();
    assert_eq!(norm.len(), 1);
    assert_eq!(norm[0].0, "ch1/001.jpg");

    for bad in [
        "-switch.jpg",
        "@list.jpg",
        "a\nb.jpg",
        "a\rb.jpg",
        "../x.jpg",
    ] {
        let entries = [(bad.into(), vec![1], false)];
        let err = prepare_rar_staging_entries(&entries);
        assert!(err.is_err(), "expected rejection for {bad:?}");
    }
}

#[cfg(unix)]
#[test]
fn truncated_rar_listing_is_rejected_without_extracting() {
    // AUD-02
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let fake_archive = dir.path().join("bomb.cbr");
    std::fs::write(&fake_archive, b"fake").unwrap();
    let extracted_flag = dir.path().join("extracted");

    let fake_unrar = dir.path().join("huge-list-unrar.sh");
    let unrar_script = format!(
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  head -c 33554433 /dev/zero | tr '\\0' 'A'\n  exit 0\nfi\ntouch \"{}\"\nexit 0\n",
        extracted_flag.display()
    );
    std::fs::write(&fake_unrar, unrar_script).unwrap();
    std::fs::set_permissions(&fake_unrar, std::fs::Permissions::from_mode(0o755)).unwrap();

    let fake_bsdtar = dir.path().join("unused-bsdtar.sh");
    std::fs::write(&fake_bsdtar, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&fake_bsdtar, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(read_rar_entries_with_bins(&fake_archive, &fake_unrar, &fake_bsdtar).is_err());
    assert!(
        !extracted_flag.exists(),
        "truncated listing must never proceed to extraction"
    );
}

#[test]
fn parse_bsdtar_listing_handles_utf8_and_rejects_leading_space() {
    // RV-02: multibyte UTF-8 spanning byte index 10 must not panic,
    // and lines beginning with a space must not be treated as mode strings.
    let utf8_line = "éééééééééééé";
    assert!(parse_bsdtar_listing(utf8_line).is_empty());

    let space_prefixed = " -rw-r--r-- 0 0 123 2026-01-01 00:00 page.jpg";
    assert!(parse_bsdtar_listing(space_prefixed).is_empty());

    let valid_gnu = "-rw-r--r-- u/g 123 2026-01-01 00:00 ch 1/page 01.jpg";
    let parsed = parse_bsdtar_listing(valid_gnu);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].name, "ch 1/page 01.jpg");
    assert_eq!(parsed[0].size, Some(123));
}

#[test]
fn prepare_rar_staging_entries_rejects_file_dir_collisions() {
    // RV-08: reject case-insensitive file/directory prefix collisions in either order.
    let file_first = [
        ("sub".into(), vec![1], false),
        ("SUB/001.jpg".into(), vec![2], false),
    ];
    assert!(prepare_rar_staging_entries(&file_first).is_err());

    let dir_first = [
        ("sub/001.jpg".into(), vec![2], false),
        ("SUB".into(), vec![1], false),
    ];
    assert!(prepare_rar_staging_entries(&dir_first).is_err());
}

#[test]
fn read_comic_entries_errors_on_missing_file_with_open_context() {
    // RV-15: read_magic_header propagates File::open errors cleanly instead of zero-filling.
    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("missing.cbz");
    let err = read_comic_entries(&missing).unwrap_err();
    assert!(
        format!("{err:#}").contains("Open"),
        "expected Open context, got: {err:#}"
    );
}

#[test]
fn zip_normalizes_backslashes_and_flags_bsdtar_special_entries() {
    let dir = TempDir::new().unwrap();
    let target = dir.path().join("slashes.cbz");
    let entries = vec![
        ("ch1\\001.jpg".into(), vec![7u8; 64], false),
        ("ch1\\ComicInfo.xml".into(), b"<ComicInfo/>".to_vec(), false),
    ];
    write_zip_max_compression(&target, &entries).unwrap();
    let file = std::fs::File::open(&target).unwrap();
    let mut zip = zip::ZipArchive::new(file).unwrap();
    assert_eq!(zip.len(), 2);
    {
        let e0 = zip.by_index(0).unwrap();
        assert_eq!(e0.name().unwrap(), "ch1/001.jpg");
        assert_eq!(e0.compression(), zip::CompressionMethod::Stored);
    }
    {
        let e1 = zip.by_index(1).unwrap();
        assert_eq!(e1.name().unwrap(), "ch1/ComicInfo.xml");
        assert_eq!(e1.compression(), zip::CompressionMethod::Deflated);
    }

    let fifo_line = "prw-r--r--  0 user  group         0 Jan  1  2020 pipe_entry";
    let char_line = "crw-r--r--  0 user  group         0 Jan  1  2020 dev_entry";
    let parsed_fifo = parse_bsdtar_listing(fifo_line);
    let parsed_char = parse_bsdtar_listing(char_line);
    assert_eq!(parsed_fifo.len(), 1);
    assert!(parsed_fifo[0].is_link);
    assert_eq!(parsed_char.len(), 1);
    assert!(parsed_char[0].is_link);
    assert!(enforce_listing_limits(&parsed_fifo)
        .unwrap_err()
        .downcast_ref::<NuframeError>()
        .is_some_and(|e| matches!(e, NuframeError::UnsafeLink { .. })));
    assert!(enforce_listing_limits(&parsed_char).is_err());
}

#[cfg(unix)]
#[test]
fn collect_dir_entries_rejects_fifos() {
    let root = TempDir::new().unwrap();
    let fifo = root.path().join("named_pipe");
    let status = std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo should run on unix");
    assert!(status.success(), "mkfifo failed with {status}");

    let mut out = Vec::new();
    let mut total = 0u64;
    let err =
        collect_dir_entries_with_limits(root.path(), root.path(), &mut out, &mut total, 1024, 4096)
            .unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::UnsafeLink { name }) if name == "named_pipe"
    ));
}

#[test]
fn parse_unrar_listing_preserves_trailing_spaces_so_safety_check_catches_them() {
    use nuframe_comic_optimizer::archive::parse_unrar_listing;
    let output = "        Name: page.jpg \n        Type: File\n        Size: 12\n";
    let listed = parse_unrar_listing(output);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "page.jpg ");
    assert!(enforce_listing_limits(&listed).is_err());

    let crlf = "        Name: clean.jpg\r\n        Type: File\r\n        Size: 12\r\n";
    let listed_crlf = parse_unrar_listing(crlf);
    assert_eq!(listed_crlf[0].name, "clean.jpg");
    assert!(enforce_listing_limits(&listed_crlf).is_ok());
}

#[cfg(unix)]
#[test]
fn rar_loader_refuses_empty_or_unsized_bsdtar_listing_without_extracting() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let fake_archive = dir.path().join("opaque.cbr");
    std::fs::write(&fake_archive, b"fake").unwrap();
    let extracted_flag = dir.path().join("extracted");

    let fake_unrar = dir.path().join("empty-unrar.sh");
    std::fs::write(
        &fake_unrar,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then exit 0; fi\ntouch \"{}\"\nexit 0\n",
            extracted_flag.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake_unrar, std::fs::Permissions::from_mode(0o755)).unwrap();

    let fake_bsdtar = dir.path().join("unsized-bsdtar.sh");
    std::fs::write(
        &fake_bsdtar,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"-t\" ]; then\n  printf -- '-rw-r--r-- foo bar baz qux quux page.jpg\\n'\n  exit 0\nfi\ntouch \"{}\"\nexit 0\n",
            extracted_flag.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake_bsdtar, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert!(read_rar_entries_with_bins(&fake_archive, &fake_unrar, &fake_bsdtar).is_err());
    assert!(
        !extracted_flag.exists(),
        "empty unrar or unsized bsdtar listing must not proceed to extraction"
    );
}

#[cfg(unix)]
#[test]
fn rar_loader_cancels_sleeping_extractor() {
    use std::os::unix::fs::PermissionsExt;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    use std::time::{Duration, Instant};

    let dir = TempDir::new().unwrap();
    let fake_archive = dir.path().join("slow.cbr");
    std::fs::write(&fake_archive, b"fake").unwrap();

    let fake_unrar = dir.path().join("slow-unrar.sh");
    std::fs::write(
        &fake_unrar,
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 10\\n'\n  exit 0\nfi\nsleep 10\nexit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&fake_unrar, std::fs::Permissions::from_mode(0o755)).unwrap();

    let fake_bsdtar = dir.path().join("missing-bsdtar");
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_trigger = Arc::clone(&cancel);
    let handle = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(120));
        cancel_trigger.store(true, Ordering::Relaxed);
    });

    let started = Instant::now();
    let err = read_rar_entries_with_bins_and_timeouts_filtered_cancellable(
        &fake_archive,
        &fake_unrar,
        &fake_bsdtar,
        Duration::from_secs(5),
        Duration::from_secs(15),
        false,
        Some(&cancel),
    )
    .expect_err("sleeping extractor must abort on cancel");
    handle.join().unwrap();

    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::Cancelled)
        ),
        "expected Cancelled, got: {err}"
    );
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "cancellation took too long: {:?}",
        started.elapsed()
    );
}

#[test]
fn tar_reader_propagates_invalid_header_size() {
    let dir = TempDir::new().unwrap();
    let bad_tar = dir.path().join("bad_size.cbt");
    let mut header = [0u8; 512];
    header[..8].copy_from_slice(b"page.jpg");
    header[100..108].copy_from_slice(b"0000644\0");
    header[108..116].copy_from_slice(b"0000000\0");
    header[116..124].copy_from_slice(b"0000000\0");
    header[124..136].copy_from_slice(b"ZZZZZZZZZZZZ"); // invalid octal size
    header[148..156].copy_from_slice(b"        ");
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    header[263..265].copy_from_slice(b"00");
    let checksum: u32 = header.iter().map(|&b| b as u32).sum();
    let cksum_field = format!("{checksum:06o}\0 ");
    header[148..156].copy_from_slice(cksum_field.as_bytes());

    let mut data = Vec::with_capacity(1536);
    data.extend_from_slice(&header);
    data.extend_from_slice(&[0u8; 1024]);
    std::fs::write(&bad_tar, data).unwrap();

    let err = read_tar_entries_with_limits(&bad_tar, MAX_ENTRY_BYTES, MAX_ARCHIVE_BYTES)
        .expect_err("invalid tar entry size must return an error");
    assert!(
        err.to_string().contains("size") || err.to_string().contains("Read tar"),
        "unexpected error: {err}"
    );
}

#[test]
fn nr06_junk_filtered_by_name_before_read_and_caps() {
    use image::ImageEncoder;

    fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = ZipWriter::new(file);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for (name, bytes) in entries {
            writer.start_file(*name, opts).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn png_page(seed: u8) -> Vec<u8> {
        let img = image::RgbImage::from_fn(16, 16, |x, y| {
            image::Rgb([seed.wrapping_add(x as u8), seed.wrapping_add(y as u8), seed])
        });
        let mut out = Vec::new();
        image::codecs::png::PngEncoder::new(&mut out)
            .write_image(img.as_raw(), 16, 16, image::ExtendedColorType::Rgb8)
            .unwrap();
        out
    }

    assert!(is_name_filtered_entry("__MACOSX/._page1.jpg"));
    assert!(is_name_filtered_entry("notes.txt"));
    assert!(!is_name_filtered_entry("page1.jpg"));
    assert!(!is_name_filtered_entry("ComicInfo.xml"));

    let dir = TempDir::new().unwrap();
    let path = dir.path().join("book.cbz");
    let page = png_page(7);
    let junk = vec![0u8; 4096];
    write_zip(
        &path,
        &[
            ("__MACOSX/._page1.png", &junk),
            ("readme.txt", &junk),
            ("page1.png", &page),
            ("ComicInfo.xml", b"<ComicInfo/>"),
        ],
    );
    // Total cap below junk size: unfiltered read must fail, filtered passes
    // and junk placeholders carry no bytes (memory ceiling, NR-06).
    assert!(read_zip_entries_with_limits_filtered(&path, 8192, 2048, false).is_err());
    let entries = read_zip_entries_with_limits_filtered(&path, 8192, 2048, true).unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries[0].1.is_empty() && entries[1].1.is_empty());
    assert_eq!(entries[2].1, page);
    // Scrub still counts the filtered placeholders.
    let (kept, junk_removed, non_images, _, comicinfo) =
        scrub_and_flatten_entries(entries, true, true);
    assert_eq!(kept.len(), 2);
    assert_eq!((junk_removed, non_images, comicinfo), (1, 1, 1));
}

#[test]
fn cancelled_readers_and_writers_stop_before_work() {
    let dir = TempDir::new().unwrap();
    let entries = vec![("001.jpg".to_string(), vec![1u8, 2, 3], false)];
    for format in [ArchiveFormat::Cbz, ArchiveFormat::Cb7, ArchiveFormat::Cbt] {
        let path = dir.path().join(format!("x.{}", format.extension()));
        write_comic_archive(&path, &entries, format).unwrap();
        let cancel = AtomicBool::new(true);
        let err = match format {
            ArchiveFormat::Cbz => read_zip_entries_with_limits_filtered_cancellable(
                &path,
                MAX_ENTRY_BYTES,
                MAX_ARCHIVE_BYTES,
                false,
                Some(&cancel),
            )
            .unwrap_err(),
            ArchiveFormat::Cb7 => read_sevenz_entries_with_limits_filtered_cancellable(
                &path,
                MAX_ENTRY_BYTES,
                MAX_ARCHIVE_BYTES,
                false,
                Some(&cancel),
            )
            .unwrap_err(),
            _ => read_tar_entries_with_limits_filtered_cancellable(
                &path,
                MAX_ENTRY_BYTES,
                MAX_ARCHIVE_BYTES,
                false,
                Some(&cancel),
            )
            .unwrap_err(),
        };
        assert!(
            matches!(
                err.downcast_ref::<NuframeError>(),
                Some(NuframeError::Cancelled)
            ),
            "{format:?}: {err:#}"
        );
    }
    let dest = dir.path().join("out.cbz");
    let cancel = AtomicBool::new(true);
    let err = write_zip_max_compression_cancellable(&dest, &entries, Some(&cancel)).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::Cancelled)
    ));
    assert!(!dest.exists(), "cancelled write left an output file");
}

#[test]
fn zip_symlink_entry_rejected() {
    // NR2-04: craft a ZIP whose entry carries Unix symlink mode.
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("link.cbz");
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        writer
            .start_file("001.jpg", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"/etc/passwd").unwrap();
        writer.finish().unwrap();
    }
    // Patch central directory: version-made-by = Unix, external
    // attributes = symlink mode (0o120777) in the high 16 bits, as
    // produced by `zip -y` on a symlink. (zip crate's writer masks
    // file-type bits, so craft it at the byte level.)
    let mut bytes = std::fs::read(&path).unwrap();
    let cd = bytes
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .expect("central directory");
    bytes[cd + 5] = 3; // version made by: Unix
    bytes[cd + 38..cd + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
    std::fs::write(&path, bytes).unwrap();
    let err = read_comic_entries(&path).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::UnsafeLink { .. })
        ),
        "{err:#}"
    );
}

#[test]
fn tar_non_utf8_name_rejected() {
    // NR2-04: tar header with invalid UTF-8 in the name field.
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("bad.cbt");
    let mut header = [0u8; 512];
    header[..4].copy_from_slice(&[0xFF, 0xFE, b'.', b'j']);
    header[100..108].copy_from_slice(b"0000644\0");
    header[124..136].copy_from_slice(b"00000000001\0");
    header[148..156].copy_from_slice(b"        ");
    header[156] = b'0';
    header[257..263].copy_from_slice(b"ustar\0");
    // checksum
    let sum: u32 = header.iter().map(|b| *b as u32).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut data = header.to_vec();
    data.extend_from_slice(&[7u8; 512]);
    data.extend_from_slice(&[0u8; 1024]);
    std::fs::write(&path, data).unwrap();
    let err = read_comic_entries(&path).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::UnsafePath { .. })
        ),
        "{err:#}"
    );
}

#[test]
fn zip_output_is_reproducible() {
    // NR2-13: fixed ZIP timestamp -> identical bytes for identical input.
    let dir = TempDir::new().unwrap();
    let entries = vec![
        ("001.jpg".to_string(), vec![1u8, 2, 3, 4], false),
        ("ComicInfo.xml".to_string(), b"<ComicInfo/>".to_vec(), false),
    ];
    let a = dir.path().join("a.cbz");
    let b = dir.path().join("b.cbz");
    write_zip_max_compression(&a, &entries).unwrap();
    write_zip_max_compression(&b, &entries).unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
}

#[test]
fn zip_non_utf8_name_rejected() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("bad_utf8.cbz");
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        writer
            .start_file("xxxx.jpg", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"page").unwrap();
        writer.finish().unwrap();
    }
    let mut bytes = std::fs::read(&path).unwrap();
    let lfh = bytes
        .windows(4)
        .position(|w| w == b"PK\x03\x04")
        .expect("local file header");
    let cd = bytes
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .expect("central directory");
    assert_eq!(&bytes[lfh + 30..lfh + 38], b"xxxx.jpg");
    assert_eq!(&bytes[cd + 46..cd + 54], b"xxxx.jpg");
    let bad = [0xFF, 0xFE, b'a', b'b'];
    bytes[lfh + 30..lfh + 34].copy_from_slice(&bad);
    bytes[cd + 46..cd + 50].copy_from_slice(&bad);
    std::fs::write(&path, bytes).unwrap();
    let err = read_comic_entries(&path).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::UnsafePath { .. })
        ),
        "{err:#}"
    );
}

#[test]
fn duplicate_entry_returns_typed_error_for_cbz_cb7_cbt() {
    let dir = TempDir::new().unwrap();
    let dup = vec![
        ("001.jpg".to_string(), vec![1u8], false),
        ("001.JPG".to_string(), vec![2u8], false),
    ];
    for format in [ArchiveFormat::Cbz, ArchiveFormat::Cb7, ArchiveFormat::Cbt] {
        let dest = dir.path().join(format!("dup.{}", format.extension()));
        let err = write_comic_archive(&dest, &dup, format).unwrap_err();
        assert!(
            matches!(
                err.downcast_ref::<NuframeError>(),
                Some(NuframeError::DuplicateEntry { .. })
            ),
            "{format:?}: {err:#}"
        );
    }
}

#[test]
fn entry_helpers_and_magic_detection_edge_cases() {
    assert_eq!(entry_file_name("ch1\\sub\\001.jpg"), "001.jpg");
    assert_eq!(entry_file_name("001.jpg"), "001.jpg");
    assert!(is_comicinfo_entry("meta/comicinfo.XML"));
    assert!(is_comicinfo_entry("ComicInfo.xml"));
    assert!(!is_comicinfo_entry("notes.xml"));

    let mut entries = vec![
        ("10.jpg".to_string(), vec![], false),
        ("2.jpg".to_string(), vec![], false),
        ("1.jpg".to_string(), vec![], false),
    ];
    sort_entries_natural(&mut entries);
    let names: Vec<&str> = entries.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(names, vec!["1.jpg", "2.jpg", "10.jpg"]);

    let mut used = HashSet::new();
    assert_eq!(
        unique_path_in_dir("ch1", "Page.jpg", &mut used),
        "ch1/Page.jpg"
    );
    assert_eq!(
        unique_path_in_dir("ch1", "page.jpg", &mut used),
        "ch1/page_1.jpg"
    );
    assert_eq!(
        unique_path_in_dir("ch1", "PAGE.jpg", &mut used),
        "ch1/PAGE_2.jpg"
    );

    let dir = TempDir::new().unwrap();
    let missing = dir.path().join("nope.bin");
    assert!(!is_sevenz_magic(&missing));
    assert!(!is_tar_magic(&missing));

    let short = dir.path().join("short.bin");
    std::fs::write(&short, b"123").unwrap();
    assert!(!is_sevenz_magic(&short));
    assert!(!is_tar_magic(&short));

    // GNU tar magic has trailing space at byte 262 ("ustar ").
    let gnu_tar = dir.path().join("gnu.cbt");
    let mut header = [0u8; 512];
    header[257..263].copy_from_slice(b"ustar ");
    std::fs::write(&gnu_tar, header).unwrap();
    assert!(is_tar_magic(&gnu_tar));
    assert!(!is_sevenz_magic(&gnu_tar));
}

#[test]
fn encrypted_zip_entry_returns_encrypted_archive_error() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("encrypted.cbz");
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = ZipWriter::new(file);
        writer
            .start_file("001.jpg", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"secret").unwrap();
        writer.finish().unwrap();
    }
    let mut bytes = std::fs::read(&path).unwrap();
    let lfh = bytes
        .windows(4)
        .position(|w| w == b"PK\x03\x04")
        .expect("local file header");
    let cd = bytes
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .expect("central directory");
    bytes[lfh + 6] |= 0x01;
    bytes[cd + 8] |= 0x01;
    std::fs::write(&path, bytes).unwrap();
    let err = read_comic_entries(&path).unwrap_err();
    assert!(
        matches!(
            err.downcast_ref::<NuframeError>(),
            Some(NuframeError::EncryptedArchive { .. })
        ),
        "{err:#}"
    );
}

#[test]
fn prepare_rar_staging_rejects_listfile_metacharacters() {
    for bad in ["page[1].jpg", "page]1.jpg", "cover#1.jpg", "page;1.jpg"] {
        let entries = vec![(bad.to_string(), vec![1u8], false)];
        let err = prepare_rar_staging_entries(&entries).unwrap_err();
        assert!(
            matches!(
                err.downcast_ref::<NuframeError>(),
                Some(NuframeError::UnsafePath { .. })
            ),
            "{bad}: {err:#}"
        );
    }
}

#[test]
fn unique_root_name_and_dir_share_collision_rules() {
    let mut used = HashSet::new();
    assert_eq!(unique_root_name("Cover.jpg", &mut used), "Cover.jpg");
    assert_eq!(unique_root_name("cover.jpg", &mut used), "cover_1.jpg");
    assert_eq!(
        unique_path_in_dir("sub", "Cover.jpg", &mut used),
        "sub/Cover.jpg"
    );
    assert_eq!(
        unique_path_in_dir("sub", "cover.jpg", &mut used),
        "sub/cover_1.jpg"
    );
}
