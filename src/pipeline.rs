use crate::{
    archive::{read_comic_entries, scrub_and_flatten_entries, write_comic_archive_noclobber},
    imaging::convert_image_entries,
    types::{Settings, Stats},
};
use anyhow::{bail, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

#[derive(Clone, Debug)]
pub struct ProcessResult {
    pub orig_bytes: u64,
    pub new_bytes: u64,
    /// Destination path of the written archive, or `None` when `dry_run` is true.
    pub output_path: Option<PathBuf>,
    pub stats: Stats,
}

/// Process a single comic book archive into `output_dir` (or a temporary directory when `dry_run` is true).
pub fn process_comic(
    source_path: &Path,
    output_dir: Option<&Path>,
    settings: Settings,
    dry_run: bool,
) -> Result<ProcessResult> {
    let orig_bytes = fs::metadata(source_path)?.len();
    let raw_entries = read_comic_entries(source_path)?;
    if raw_entries.is_empty() {
        bail!("Archive is empty: {}", source_path.display());
    }

    let (mut entries, os_junk_removed, non_images_removed, flattened, comicinfo_preserved) =
        scrub_and_flatten_entries(
            raw_entries,
            settings.remove_os_junk,
            settings.flatten_to_root,
        );

    let mut stats = Stats {
        os_junk_removed,
        non_images_removed,
        flattened,
        comicinfo_preserved,
        ..Stats::default()
    };

    convert_image_entries(&mut entries, settings, &mut stats)?;
    if stats.images == 0 {
        bail!(
            "No convertible image pages found in archive: {}",
            source_path.display()
        );
    }
    if stats.comicinfo_preserved > 0 {
        stats.add_detail("ComicInfo.xml", "preserved");
    }

    let (_temp_guard, out_root) = if dry_run {
        let dir = TempDir::new()?;
        let path = dir.path().to_path_buf();
        (Some(dir), path)
    } else {
        let path = output_dir
            .unwrap_or_else(|| {
                source_path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."))
            })
            .to_path_buf();
        (None, path)
    };

    let (written_path, used_fallback) =
        write_comic_archive_noclobber(&out_root, source_path, &entries, settings.archive_format)?;
    stats.cbr_zip_fallback = used_fallback;
    if used_fallback {
        stats.add_detail("container", "ZIP (.cbr extension, no system rar)");
    }
    let new_bytes = fs::metadata(&written_path)?.len();

    Ok(ProcessResult {
        orig_bytes,
        new_bytes,
        output_path: if dry_run { None } else { Some(written_path) },
        stats,
    })
}
