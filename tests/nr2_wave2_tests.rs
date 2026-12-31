//! NR2-04..11 (2026-12-31 audit wave 2).

#[cfg(unix)]
use nuframe_comic_optimizer::archive::resolve_tool_in_path;
use nuframe_comic_optimizer::{
    archive::{read_comic_entries, write_comic_archive},
    error::NuframeError,
    i18n::Language,
    imaging::convert_image_entries,
    pipeline::process_comic,
    types::{ArchiveFormat, Settings, Stats, MAX_WARNINGS_PER_ARCHIVE},
};
use tempfile::TempDir;

#[test]
fn zip_symlink_entry_rejected() {
    // NR2-04: craft a ZIP whose entry carries Unix symlink mode.
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("link.cbz");
    {
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("001.jpg", zip::write::SimpleFileOptions::default())
            .unwrap();
        use std::io::Write;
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

#[cfg(unix)]
#[test]
fn resolve_tool_excludes_cwd_and_relative_path() {
    // NR2-05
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
fn dry_run_estimates_without_writing() {
    // NR2-07
    let dir = TempDir::new().unwrap();
    let src = dir.path().join("x.cbz");
    let img = image::RgbImage::from_pixel(64, 64, image::Rgb([200, 10, 10]));
    let mut jpeg = Vec::new();
    use image::ImageEncoder;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 64, 64, image::ExtendedColorType::Rgb8)
        .unwrap();
    write_comic_archive(
        &src,
        &[("001.jpg".to_string(), jpeg, false)],
        ArchiveFormat::Cbz,
    )
    .unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let res = process_comic(&src, Some(&out), Settings::default(), true).unwrap();
    assert!(res.output_path.is_none());
    assert!(res.new_bytes > 0);
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
    assert!(res.new_bytes_is_estimate);
}

#[test]
fn mislabeled_exr_page_is_skipped_not_decoded() {
    // NR2-08: EXR magic in a .jpg page; trimmed image features mean no
    // EXR decoder exists to run on it.
    let mut entries = vec![(
        "001.jpg".to_string(),
        vec![0x76, 0x2F, 0x31, 0x01, 0, 0, 0, 0],
        false,
    )];
    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([10, 10, 200]));
    let mut jpeg = Vec::new();
    use image::ImageEncoder;
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 8, 8, image::ExtendedColorType::Rgb8)
        .unwrap();
    entries.push(("002.jpg".to_string(), jpeg, false));
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(stats.images, 1);
    assert_eq!(stats.issues, 1);
}
