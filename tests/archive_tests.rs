use nuframe_comic_optimizer::{
    archive::{
        is_os_junk_entry, non_destructive_output_path, scrub_and_flatten_entries, unique_root_name,
    },
    types::ArchiveFormat,
};
use std::collections::HashSet;
use tempfile::TempDir;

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
