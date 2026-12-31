//! NR2-01..03 (2026-12-31 audit wave 1): RAR disk quota / unsized-listing
//! refusal / extraction mismatch, cancellation into ZIP/7z/tar readers and
//! writers, chunked page conversion.

use image::ImageEncoder;
#[cfg(unix)]
use nuframe_comic_optimizer::archive::read_rar_entries_with_bins;
use nuframe_comic_optimizer::{
    archive::{
        read_sevenz_entries_with_limits_filtered_cancellable,
        read_tar_entries_with_limits_filtered_cancellable,
        read_zip_entries_with_limits_filtered_cancellable, write_comic_archive,
        write_zip_max_compression_cancellable, MAX_ARCHIVE_BYTES, MAX_ENTRY_BYTES,
    },
    error::NuframeError,
    imaging::convert_image_entries,
    types::{ArchiveFormat, Settings, Stats},
};
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;

fn cancelled() -> AtomicBool {
    AtomicBool::new(true)
}

#[cfg(unix)]
fn fake_tool(dir: &std::path::Path, name: &str, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = dir.join(name);
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn unsized_unrar_listing_is_refused_and_bsdtar_fallback_runs() {
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    let extracted = dir.path().join("unrar-extracted");
    // unrar listing omits Size: entirely (NR2-01 bypass before the fix).
    let unrar = fake_tool(
        dir.path(),
        "unrar.sh",
        &format!(
            "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n'\n  exit 0\nfi\ntouch \"{}\"\nexit 0\n",
            extracted.display()
        ),
    );
    let bsdtar = fake_tool(
        dir.path(),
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
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    // Listing promises 10 bytes; extractor writes 24 MiB then sleeps.
    // The watchdog (listed total + 16 MiB slack) must kill it fast.
    let unrar = fake_tool(
        dir.path(),
        "unrar.sh",
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 10\\n'\n  exit 0\nfi\ndest=\"\"\nfor arg in \"$@\"; do dest=\"$arg\"; done\ndd if=/dev/zero of=\"${dest}001.jpg\" bs=1048576 count=24 2>/dev/null\nsleep 30\nexit 0\n",
    );
    let bsdtar = fake_tool(dir.path(), "bsdtar.sh", "#!/bin/sh\nexit 1\n");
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
    let dir = TempDir::new().unwrap();
    let archive = dir.path().join("x.cbr");
    std::fs::write(&archive, b"fake").unwrap();
    // Listing promises two files, extraction produces one (parser
    // differential, e.g. newline in a name).
    let unrar = fake_tool(
        dir.path(),
        "unrar.sh",
        "#!/bin/sh\nif [ \"$1\" = \"lt\" ]; then\n  printf '        Name: 001.jpg\\n        Type: File\\n        Size: 4\\n        Name: 002.jpg\\n        Type: File\\n        Size: 4\\n'\n  exit 0\nfi\ndest=\"\"\nfor arg in \"$@\"; do dest=\"$arg\"; done\nprintf 'good' > \"${dest}001.jpg\"\nexit 0\n",
    );
    let bsdtar = fake_tool(dir.path(), "bsdtar.sh", "#!/bin/sh\nexit 1\n");
    let err = read_rar_entries_with_bins(&archive, &unrar, &bsdtar).unwrap_err();
    assert!(
        format!("{err:#}").contains("mismatched"),
        "expected mismatch error, got {err:#}"
    );
}

#[test]
fn cancelled_readers_and_writers_stop_before_work() {
    let dir = TempDir::new().unwrap();
    let entries = vec![("001.jpg".to_string(), vec![1u8, 2, 3], false)];
    for format in [ArchiveFormat::Cbz, ArchiveFormat::Cb7, ArchiveFormat::Cbt] {
        let path = dir.path().join(format!("x.{}", format.extension()));
        write_comic_archive(&path, &entries, format).unwrap();
        let cancel = cancelled();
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
    let cancel = cancelled();
    let err = write_zip_max_compression_cancellable(&dest, &entries, Some(&cancel)).unwrap_err();
    assert!(matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::Cancelled)
    ));
    assert!(!dest.exists(), "cancelled write left an output file");
}

#[test]
fn chunked_conversion_many_pages_deterministic() {
    // 40 small JPEG pages cross several conversion chunks by count of
    // outcomes applied incrementally; order/names stay deterministic.
    let img = image::RgbImage::from_pixel(16, 16, image::Rgb([200, 30, 30]));
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 80)
        .write_image(img.as_raw(), 16, 16, image::ExtendedColorType::Rgb8)
        .unwrap();
    let mut entries: Vec<_> = (1..=40)
        .map(|i| (format!("{i:03}.jpg"), jpeg.clone(), false))
        .collect();
    let mut stats = Stats::default();
    convert_image_entries(&mut entries, Settings::default(), &mut stats).unwrap();
    assert_eq!(stats.images, 40);
    assert_eq!(entries.len(), 40);
    assert_eq!(entries[0].0, "001.jpg");
    assert_eq!(entries[39].0, "040.jpg");
}
