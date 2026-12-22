#[cfg(unix)]
use nuframe_comic_optimizer::archive::collect_dir_entries_with_limits;
use nuframe_comic_optimizer::{
    archive::{
        is_os_junk_entry, non_destructive_output_path, read_comic_entries,
        read_zip_entries_with_limits, scrub_and_flatten_entries, unique_root_name,
        write_comic_archive_noclobber, write_zip_max_compression,
    },
    types::ArchiveFormat,
};
use std::{collections::HashSet, io::Write};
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
    let (kept, os_junk, non_img, flattened) = scrub_and_flatten_entries(raw, true, true);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].0, "001.jpg");
    assert_eq!(kept[1].0, "001_1.jpg");
    assert_eq!(os_junk, 2);
    assert_eq!(non_img, 1);
    assert_eq!(flattened, 2);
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
