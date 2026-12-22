use crate::{
    archive::{
        non_destructive_output_path, read_comic_entries, scrub_and_flatten_entries,
        write_comic_archive,
    },
    imaging::convert_image_entries,
    types::{Settings, Stats},
};
use anyhow::{bail, Result};
use std::{fs, path::Path};
use tempfile::TempDir;

#[derive(Clone, Debug)]
pub struct ProcessResult {
    pub orig_bytes: u64,
    pub new_bytes: u64,
    pub output_path: std::path::PathBuf,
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

    let (mut entries, os_junk_removed, non_images_removed, flattened) = scrub_and_flatten_entries(
        raw_entries,
        settings.remove_os_junk,
        settings.flatten_to_root,
    );

    let mut stats = Stats {
        os_junk_removed,
        non_images_removed,
        flattened,
        ..Stats::default()
    };

    convert_image_entries(&mut entries, settings, &mut stats)?;
    if stats.images == 0 {
        stats.issues += 1;
        stats.add_detail("warning", "No convertible image pages found in archive");
    }

    let _temp_guard;
    let destination = if dry_run {
        let dir = TempDir::new()?;
        let path = non_destructive_output_path(dir.path(), source_path, settings.archive_format);
        _temp_guard = Some(dir);
        path
    } else {
        _temp_guard = None;
        let out_root = output_dir.unwrap_or_else(|| {
            source_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
        });
        non_destructive_output_path(out_root, source_path, settings.archive_format)
    };

    let used_fallback = write_comic_archive(&destination, &entries, settings.archive_format)?;
    stats.cbr_zip_fallback = used_fallback;
    if used_fallback {
        stats.add_detail("container", "ZIP DEFLATE-9 (.cbr extension, no system rar)");
    }
    let new_bytes = fs::metadata(&destination)?.len();

    Ok(ProcessResult {
        orig_bytes,
        new_bytes,
        output_path: destination,
        stats,
    })
}
