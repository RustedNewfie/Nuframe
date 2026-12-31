use crate::{
    archive::{
        read_comic_entries_filtered_cancellable, scrub_and_flatten_entries,
        write_comic_archive_noclobber_cancellable,
    },
    error::NuframeError,
    imaging::convert_image_entries_with_progress,
    types::{Settings, Stats},
};
use anyhow::Result;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug)]
pub struct ProcessResult {
    pub orig_bytes: u64,
    pub new_bytes: u64,
    /// Destination path of the written archive, or `None` when `dry_run` is true.
    pub output_path: Option<PathBuf>,
    /// True when `new_bytes` is a dry-run estimate, not a written
    /// archive's size (NR2-07).
    pub new_bytes_is_estimate: bool,
    pub stats: Stats,
}

/// Process a single comic book archive into `output_dir` (or a temporary directory when `dry_run` is true).
pub fn process_comic(
    source_path: &Path,
    output_dir: Option<&Path>,
    settings: Settings,
    dry_run: bool,
) -> Result<ProcessResult> {
    process_comic_with_progress(source_path, output_dir, settings, dry_run, None, None)
}

/// Like [`process_comic`], with per-page cancellation and progress (NR-08):
/// `cancel` is checked before every page, `progress(done, total)` fires
/// after every page. Corrupt pages are skipped and reported in
/// `stats.warnings`; the archive fails only when zero pages convert (NR-05).
pub fn process_comic_with_progress(
    source_path: &Path,
    output_dir: Option<&Path>,
    settings: Settings,
    dry_run: bool,
    cancel: Option<&AtomicBool>,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<ProcessResult> {
    process_comic_inner(
        source_path,
        output_dir,
        settings,
        dry_run,
        cancel,
        progress,
        true,
    )
}

/// Like [`process_comic_with_progress`] but skips the per-archive
/// output-directory writability probe (NR2-16): batch callers probe the
/// shared output directory once, then use this for every archive.
#[allow(clippy::too_many_arguments)]
pub fn process_comic_with_progress_preprobed(
    source_path: &Path,
    output_dir: Option<&Path>,
    settings: Settings,
    dry_run: bool,
    cancel: Option<&AtomicBool>,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
) -> Result<ProcessResult> {
    process_comic_inner(
        source_path,
        output_dir,
        settings,
        dry_run,
        cancel,
        progress,
        false,
    )
}

/// Probe an output directory once for a whole batch (NR2-16).
pub fn probe_output_dir(path: &Path) -> Result<()> {
    tempfile::NamedTempFile::new_in(path)
        .map(|_| ())
        .map_err(|err| {
            NuframeError::OutputNotWritable {
                path: path.display().to_string(),
                detail: err.to_string(),
            }
            .into()
        })
}

#[allow(clippy::too_many_arguments)]
fn process_comic_inner(
    source_path: &Path,
    output_dir: Option<&Path>,
    settings: Settings,
    dry_run: bool,
    cancel: Option<&AtomicBool>,
    progress: Option<&(dyn Fn(usize, usize) + Sync)>,
    probe_output: bool,
) -> Result<ProcessResult> {
    let meta = fs::metadata(source_path)?;
    if !meta.is_file() {
        return Err(NuframeError::SourceNotFile {
            path: source_path.display().to_string(),
        }
        .into());
    }
    let out_root = if dry_run {
        // NR2-07: dry-run estimates the output size from converted
        // entries instead of building/writing/deleting a whole archive.
        PathBuf::new()
    } else {
        let path = output_dir
            .unwrap_or_else(|| {
                source_path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."))
            })
            .to_path_buf();
        // Probe destination directory writability before decoding the
        // archive so read-only mounts fail immediately (skipped when
        // the batch already probed once, NR2-16).
        if probe_output {
            probe_output_dir(&path)?;
        }
        path
    };

    let orig_bytes = meta.len();
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(NuframeError::Cancelled.into());
    }
    let raw_entries =
        read_comic_entries_filtered_cancellable(source_path, settings.remove_os_junk, cancel)?;
    if raw_entries.is_empty() {
        return Err(NuframeError::ArchiveEmpty {
            path: source_path.display().to_string(),
        }
        .into());
    }
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(NuframeError::Cancelled.into());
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

    convert_image_entries_with_progress(&mut entries, settings, &mut stats, cancel, progress)?;
    if stats.images == 0 {
        return Err(NuframeError::NoConvertiblePages {
            path: source_path.display().to_string(),
        }
        .into());
    }
    if stats.comicinfo_preserved > 0 {
        stats.add_detail("ComicInfo.xml", "preserved");
    }

    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(NuframeError::Cancelled.into());
    }
    if dry_run {
        // Estimate: stored pages at face value + per-entry container
        // overhead. Text/XML would deflate, so this is an upper bound;
        // documented as an estimate in USER_GUIDE (NR2-07).
        let new_bytes =
            entries
                .iter()
                .filter(|(_, _, is_dir)| !*is_dir)
                .fold(0u64, |sum, (name, bytes, _)| {
                    sum.saturating_add(bytes.len() as u64)
                        .saturating_add(name.len() as u64)
                        .saturating_add(128)
                });
        return Ok(ProcessResult {
            orig_bytes,
            new_bytes,
            output_path: None,
            new_bytes_is_estimate: true,
            stats,
        });
    }
    let (written_path, used_fallback) = write_comic_archive_noclobber_cancellable(
        &out_root,
        source_path,
        &entries,
        settings.archive_format,
        cancel,
    )?;
    stats.cbr_zip_fallback = used_fallback;
    if used_fallback {
        stats.add_detail("container", "ZIP (.cbr extension, no system rar)");
    }
    let new_bytes = fs::metadata(&written_path)?.len();

    Ok(ProcessResult {
        orig_bytes,
        new_bytes,
        output_path: Some(written_path),
        new_bytes_is_estimate: false,
        stats,
    })
}
