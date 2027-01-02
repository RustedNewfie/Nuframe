use crate::{
    error::NuframeError,
    imaging::is_convertible_image,
    types::{is_safe_archive_path, ArchiveFormat, Entry},
};
use anyhow::{Context, Result};
use std::{
    collections::HashSet,
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempDir};

pub use crate::archive_listing::{
    enforce_listing_limits, enforce_listing_limits_filtered, parse_bsdtar_listing,
    parse_unrar_listing, ListedEntry,
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

/// Maximum uncompressed size allowed for a single archive entry (128 MiB).
pub const MAX_ENTRY_BYTES: u64 = 128 * 1024 * 1024;
/// Maximum cumulative uncompressed size allowed for an entire comic archive (1 GiB).
pub const MAX_ARCHIVE_BYTES: u64 = 1024 * 1024 * 1024;
/// Maximum number of entries accepted from a single comic archive.
pub const MAX_ARCHIVE_ENTRIES: usize = 20_000;
const MAX_NOCLOBBER_ATTEMPTS: usize = 10_000;
/// Wall-clock bound for listing a RAR archive before extraction (NR-01).
pub const RAR_LIST_TIMEOUT: Duration = Duration::from_secs(60);
/// Wall-clock bound for extracting a RAR archive; the child is killed on
/// expiry so a hanging `unrar`/`bsdtar` cannot stall the batch (NR-01).
pub const RAR_EXTRACT_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_LISTING_BYTES: u64 = 32 * 1024 * 1024;
const MAX_STDERR_BYTES: u64 = 1024 * 1024;
const MAX_DIR_DEPTH: usize = 64;

/// Detect common macOS/Windows/Linux junk files inside comic archives.
pub fn is_os_junk_entry(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if lower.starts_with("__macosx/") || lower.contains("/__macosx/") {
        return true;
    }
    let file_name = lower.rsplit('/').next().unwrap_or(&lower);
    if file_name.starts_with("._") {
        return true;
    }
    matches!(
        file_name,
        ".ds_store"
            | "thumbs.db"
            | "desktop.ini"
            | "ehthumbs.db"
            | "ehthumbs_vista.db"
            | ".localized"
    )
}

/// Extract basename from an archive entry path, supporting POSIX and Windows separators.
pub fn entry_file_name(path: &str) -> String {
    path.replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .to_string()
}

/// Return true if the archive entry lives inside one or more subfolders.
pub fn is_in_subfolder(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    normalized.trim_start_matches('/').contains('/')
}

fn unique_name_with_prefix(
    prefix: &str,
    candidate: &str,
    used_lower: &mut HashSet<String>,
) -> String {
    let first = format!("{prefix}{candidate}");
    if used_lower.insert(first.to_ascii_lowercase()) {
        return first;
    }
    let (stem, ext) = match candidate.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (candidate, String::new()),
    };
    let mut counter = 1usize;
    loop {
        let next = format!("{prefix}{stem}_{counter}{ext}");
        if used_lower.insert(next.to_ascii_lowercase()) {
            return next;
        }
        let Some(next_counter) = counter.checked_add(1) else {
            return next;
        };
        counter = next_counter;
    }
}

/// Generate a collision-free filename in the archive root (case-insensitive).
pub fn unique_root_name(candidate: &str, used_lower: &mut HashSet<String>) -> String {
    unique_name_with_prefix("", candidate, used_lower)
}

/// Natural (numeric-aware) ordering for page names: `2.jpg` sorts before `10.jpg`,
/// and `001a.jpg` after `1.jpg` but before `2.jpg`. Text-chunk case folding is
/// ASCII-only (deterministic and allocation-free).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0usize, 0usize);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let (si, sj) = (i, j);
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let na = &a[si..i];
            let nb = &b[sj..j];
            fn trim_zeros(s: &[u8]) -> &[u8] {
                let first = s.iter().position(|&c| c != b'0').unwrap_or(s.len());
                &s[first..]
            }
            let ta = trim_zeros(na);
            let tb = trim_zeros(nb);
            // Compare by magnitude: more significant digits wins, then lexicographic.
            match ta.len().cmp(&tb.len()).then_with(|| ta.cmp(tb)) {
                Ordering::Equal => {}
                ord => return ord,
            }
            // Equal value: fewer leading zeros first (deterministic, `1` before `001`).
            match na.len().cmp(&nb.len()) {
                Ordering::Equal => {}
                ord => return ord,
            }
        } else {
            match a[i].to_ascii_lowercase().cmp(&b[j].to_ascii_lowercase()) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                ord => return ord,
            }
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}

/// Sort entries in natural page order (NR-03).
pub fn sort_entries_natural(entries: &mut [Entry]) {
    entries.sort_by(|a, b| natural_cmp(&a.0, &b.0));
}

/// True for a `ComicInfo.xml` metadata entry (any folder, case-insensitive).
pub fn is_comicinfo_entry(path: &str) -> bool {
    entry_file_name(path).eq_ignore_ascii_case("comicinfo.xml")
}

/// Collision-free path inside `dir` (case-insensitive), suffixing `_1`, `_2`, …
pub fn unique_path_in_dir(dir: &str, candidate: &str, used_lower: &mut HashSet<String>) -> String {
    let prefix = format!("{dir}/");
    unique_name_with_prefix(&prefix, candidate, used_lower)
}

fn output_path_candidate(
    output_dir: &Path,
    source_path: &Path,
    archive_format: ArchiveFormat,
    index: usize,
) -> PathBuf {
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("comic");
    let ext = archive_format.extension();
    if index == 0 {
        output_dir.join(format!("{stem}.{ext}"))
    } else {
        output_dir.join(format!("{stem}-{index}.{ext}"))
    }
}

/// Compute a non-destructive output path inside `output_dir`, never overwriting existing files.
/// Search is bounded to `MAX_NOCLOBBER_ATTEMPTS`; actual archive writers enforce atomic failure
/// if all candidate slots are already occupied.
pub fn non_destructive_output_path(
    output_dir: &Path,
    source_path: &Path,
    archive_format: ArchiveFormat,
) -> PathBuf {
    for index in 0..=MAX_NOCLOBBER_ATTEMPTS {
        let candidate = output_path_candidate(output_dir, source_path, archive_format, index);
        if !candidate.exists() {
            return candidate;
        }
    }
    output_path_candidate(
        output_dir,
        source_path,
        archive_format,
        MAX_NOCLOBBER_ATTEMPTS,
    )
}

fn absolutize_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    Ok(std::env::current_dir()
        .context("Resolve current working directory")?
        .join(path))
}

/// Return true if the file header begins with a ZIP magic signature.
#[deprecated(note = "unused internally (NR2-09); routing uses read_magic_header")]
pub fn is_zip_magic(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut sig = [0u8; 4];
    if f.read_exact(&mut sig).is_err() {
        return false;
    }
    matches!(&sig, b"PK\x03\x04" | b"PK\x05\x06" | b"PK\x07\x08")
}

/// Return true if the file header begins with a 7z magic signature.
pub fn is_sevenz_magic(path: &Path) -> bool {
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut sig = [0u8; 6];
    if f.read_exact(&mut sig).is_err() {
        return false;
    }
    sig == [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]
}

/// Return true if the file carries a tar `ustar` magic at offset 257
/// (POSIX ustar and GNU tar). Ancient v7 tars have no magic and are
/// routed by their `.cbt` extension instead.
pub fn is_tar_magic(path: &Path) -> bool {
    use std::io::Seek;
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    if f.seek(io::SeekFrom::Start(257)).is_err() {
        return false;
    }
    let mut sig = [0u8; 6];
    if f.read_exact(&mut sig).is_err() {
        return false;
    }
    &sig[..5] == b"ustar" && matches!(sig[5], 0 | b' ')
}

/// Read entries from a comic archive: `.cbz` (ZIP), `.cbr` (RAR or
/// ZIP-disguised), `.cb7` (7z), or `.cbt` (tar). The container is
/// detected by magic bytes first, then by extension.
pub fn read_comic_entries(path: &Path) -> Result<Vec<Entry>> {
    read_comic_entries_filtered(path, false)
}

/// Like [`read_comic_entries`]; when `filter_junk` is set, OS-junk and
/// non-image (non-`ComicInfo.xml`) entries are filtered by name *before*
/// their bytes are read (NR-06), so a huge junk payload never enters RAM
/// or counts against the archive cap. Filtered entries are returned as
/// empty placeholders so scrub statistics still count them.
fn read_magic_header(path: &Path) -> io::Result<[u8; 263]> {
    let mut buf = [0u8; 263];
    let mut f = File::open(path)?;
    let mut filled = 0usize;
    while filled < buf.len() {
        match f.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(buf)
}

fn is_cancelled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|c| c.load(Ordering::Relaxed))
}

fn read_comic_entries_filtered_inner(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    if is_cancelled(cancel) {
        return Err(NuframeError::Cancelled.into());
    }
    let header = read_magic_header(path).with_context(|| format!("Open {}", path.display()))?;
    if matches!(&header[..4], b"PK\x03\x04" | b"PK\x05\x06" | b"PK\x07\x08") {
        return read_zip_entries_filtered_cancellable(path, filter_junk, cancel);
    }
    if header[..6] == [0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C] {
        return read_sevenz_entries_filtered_cancellable(path, filter_junk, cancel);
    }
    if &header[257..262] == b"ustar" && matches!(header[262], 0 | b' ') {
        return read_tar_entries_filtered_cancellable(path, filter_junk, cancel);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "cbr" => read_rar_entries_filtered_cancellable(path, filter_junk, cancel),
        "cb7" => read_sevenz_entries_filtered_cancellable(path, filter_junk, cancel),
        // Extension fallback also covers v7 tars without ustar magic.
        "cbt" => read_tar_entries_filtered_cancellable(path, filter_junk, cancel),
        _ => read_zip_entries_filtered_cancellable(path, filter_junk, cancel),
    }
}

pub fn read_comic_entries_filtered(path: &Path, filter_junk: bool) -> Result<Vec<Entry>> {
    read_comic_entries_filtered_inner(path, filter_junk, None)
}

/// Like [`read_comic_entries_filtered`], propagating cancellation during archive
/// dispatch and external RAR listing/extraction.
pub fn read_comic_entries_filtered_cancellable(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    read_comic_entries_filtered_inner(path, filter_junk, cancel)
}

/// True when an entry would be scrubbed by name alone (NR-06 pre-read filter).
pub fn is_name_filtered_entry(name: &str) -> bool {
    is_os_junk_entry(name) || (!is_convertible_image(name) && !is_comicinfo_entry(name))
}

fn read_zip_entries_filtered_cancellable(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    read_zip_entries_with_limits_filtered_cancellable(
        path,
        MAX_ENTRY_BYTES,
        MAX_ARCHIVE_BYTES,
        filter_junk,
        cancel,
    )
}

/// Read ZIP archive entries while enforcing per-entry, total, and entry-count caps.
pub fn read_zip_entries_with_limits(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
) -> Result<Vec<Entry>> {
    read_zip_entries_with_limits_filtered(path, max_entry_bytes, max_total_bytes, false)
}

/// [`read_zip_entries_with_limits`] with optional NR-06 name pre-filter:
/// filtered entries keep an empty placeholder and skip both the read and
/// the size caps (their declared size is never trusted or materialized).
pub fn read_zip_entries_with_limits_filtered(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
) -> Result<Vec<Entry>> {
    read_zip_entries_with_limits_filtered_cancellable(
        path,
        max_entry_bytes,
        max_total_bytes,
        filter_junk,
        None,
    )
}

/// [`read_zip_entries_with_limits_filtered`] checking `cancel` before every
/// entry (NR2-02). A single entry's decompression is not interruptible.
pub fn read_zip_entries_with_limits_filtered_cancellable(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    let mut archive =
        ZipArchive::new(file).with_context(|| format!("Read ZIP {}", path.display()))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(NuframeError::TooManyEntries {
            count: archive.len(),
            limit: MAX_ARCHIVE_ENTRIES,
        }
        .into());
    }
    let mut entries = Vec::with_capacity(archive.len().min(4096));
    let mut total_bytes = 0u64;
    for i in 0..archive.len() {
        if is_cancelled(cancel) {
            return Err(NuframeError::Cancelled.into());
        }
        let entry = archive
            .by_index(i)
            .map_err(|err| zip_read_error(path, err))?;
        // NR2-04: uniform non-UTF8 policy across containers: typed
        // UnsafePath rejection (tar mirrors this below; 7z names are
        // already String). Duplicate names keep the documented
        // deterministic-rename policy in scrub_and_flatten_entries.
        // Validate the raw bytes ourselves: `entry.name()` silently
        // CP437-decodes legacy names without the UTF-8 flag, which
        // would let non-UTF8 names through (zip_non_utf8_name_rejected).
        let raw_name = match std::str::from_utf8(entry.name_raw()) {
            Ok(name) => name.to_owned(),
            Err(_) => {
                return Err(NuframeError::UnsafePath {
                    name: String::from_utf8_lossy(entry.name_raw()).into_owned(),
                }
                .into())
            }
        };
        // NR2-04: reject ZIP symlink entries like 7z/tar/RAR do, so a
        // link payload is never materialized as a regular page/metadata.
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170_000 == 0o120_000)
        {
            return Err(NuframeError::UnsafeLink { name: raw_name }.into());
        }
        if !is_safe_archive_path(&raw_name) {
            return Err(NuframeError::UnsafePath { name: raw_name }.into());
        }
        let is_dir = entry.is_dir() || raw_name.ends_with('/');
        let mut bytes = Vec::new();
        if !(is_dir || filter_junk && is_name_filtered_entry(&raw_name)) {
            entry
                .take(max_entry_bytes.saturating_add(1))
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > max_entry_bytes {
                return Err(NuframeError::EntryTooLarge {
                    name: raw_name,
                    limit: max_entry_bytes,
                }
                .into());
            }
            total_bytes = total_bytes
                .checked_add(bytes.len() as u64)
                .context("Archive size overflow")?;
            if total_bytes > max_total_bytes {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: max_total_bytes,
                }
                .into());
            }
        }
        entries.push((raw_name, bytes, is_dir));
    }
    Ok(entries)
}

fn zip_read_error(path: &Path, err: zip::result::ZipError) -> anyhow::Error {
    let lower = err.to_string().to_ascii_lowercase();
    if lower.contains("password") || lower.contains("encrypt") {
        NuframeError::EncryptedArchive {
            path: path.display().to_string(),
        }
        .into()
    } else {
        anyhow::Error::new(err)
    }
}

fn read_sevenz_entries_filtered_cancellable(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    read_sevenz_entries_with_limits_filtered_cancellable(
        path,
        MAX_ENTRY_BYTES,
        MAX_ARCHIVE_BYTES,
        filter_junk,
        cancel,
    )
}

/// Read 7z (`.cb7`) archive entries while enforcing per-entry, total, and
/// entry-count caps. Header metadata is validated before any entry is
/// decoded; encrypted archives fail cleanly (no password support).
pub fn read_sevenz_entries_with_limits(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
) -> Result<Vec<Entry>> {
    read_sevenz_entries_with_limits_filtered(path, max_entry_bytes, max_total_bytes, false)
}

/// [`read_sevenz_entries_with_limits`] with optional NR-06 name pre-filter:
/// filtered entries keep an empty placeholder and drain their decoded bytes
/// to `io::sink()` under the skipped-bytes cap (guarding against forged
/// header sizes in solid blocks).
pub fn read_sevenz_entries_with_limits_filtered(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
) -> Result<Vec<Entry>> {
    read_sevenz_entries_with_limits_filtered_cancellable(
        path,
        max_entry_bytes,
        max_total_bytes,
        filter_junk,
        None,
    )
}

/// [`read_sevenz_entries_with_limits_filtered`] checking `cancel` before
/// every decoded entry (NR2-02); the solid-block decode of one entry is
/// not interruptible, but the callback stops before the next entry.
pub fn read_sevenz_entries_with_limits_filtered_cancellable(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    let mut reader = sevenz_rust2::ArchiveReader::new(file, sevenz_rust2::Password::empty())
        .map_err(|err| sevenz_read_error(path, err))?;

    // Validate the header listing before decoding anything, mirroring the
    // RAR pre-listing enforcement (NR-01).
    let listed = &reader.archive().files;
    if listed.len() > MAX_ARCHIVE_ENTRIES {
        return Err(NuframeError::TooManyEntries {
            count: listed.len(),
            limit: MAX_ARCHIVE_ENTRIES,
        }
        .into());
    }
    let mut declared_total = 0u64;
    let mut declared_skipped_total = 0u64;
    let skipped_limit = max_total_bytes.saturating_mul(4);
    for entry in listed {
        if entry.is_anti_item {
            continue;
        }
        if !is_safe_archive_path(&entry.name) {
            return Err(NuframeError::UnsafePath {
                name: entry.name.clone(),
            }
            .into());
        }
        // Unix symlink stored 7-Zip style: st_mode in the high 16 bits of
        // the Windows attributes, flagged by 0x8000.
        if entry.has_windows_attributes
            && entry.windows_attributes & 0x8000 != 0
            && (entry.windows_attributes >> 16) & 0o170_000 == 0o120_000
        {
            return Err(NuframeError::UnsafeLink {
                name: entry.name.clone(),
            }
            .into());
        }
        if entry.is_directory {
            continue;
        }
        if filter_junk && is_name_filtered_entry(&entry.name) {
            // Solid 7z blocks still require decoding skipped entries, so cap
            // declared skipped bytes at a secondary multiple of max_total_bytes
            // to limit CPU/I/O DoS before decoding begins.
            declared_skipped_total = declared_skipped_total.checked_add(entry.size).ok_or(
                NuframeError::ArchiveTooLarge {
                    limit: skipped_limit,
                },
            )?;
            if declared_skipped_total > skipped_limit {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: skipped_limit,
                }
                .into());
            }
            continue;
        }
        if entry.size > max_entry_bytes {
            return Err(NuframeError::EntryTooLarge {
                name: entry.name.clone(),
                limit: max_entry_bytes,
            }
            .into());
        }
        declared_total = declared_total
            .checked_add(entry.size)
            .context("Archive size overflow")?;
        if declared_total > max_total_bytes {
            return Err(NuframeError::ArchiveTooLarge {
                limit: max_total_bytes,
            }
            .into());
        }
    }

    let mut entries: Vec<Entry> = Vec::with_capacity(listed.len().min(4096));
    let mut total_bytes = 0u64;
    let mut skipped_actual = 0u64;
    let mut failure: Option<anyhow::Error> = None;
    let decode_result = reader.for_each_entries_with_decision(|entry, data| {
        if is_cancelled(cancel) {
            failure = Some(NuframeError::Cancelled.into());
            return Ok(sevenz_rust2::EntryDecision::Stop);
        }
        if entry.is_anti_item {
            return Ok(sevenz_rust2::EntryDecision::Continue);
        }
        let name = entry.name.clone();
        if entry.is_directory {
            entries.push((name, Vec::new(), true));
            return Ok(sevenz_rust2::EntryDecision::Continue);
        }
        if filter_junk && is_name_filtered_entry(&name) {
            let remaining = skipped_limit.saturating_sub(skipped_actual);
            let drained =
                match io::copy(&mut data.take(remaining.saturating_add(1)), &mut io::sink()) {
                    Ok(n) => n,
                    Err(err) => {
                        failure = Some(err.into());
                        return Ok(sevenz_rust2::EntryDecision::Stop);
                    }
                };
            let Some(next_skipped) = skipped_actual.checked_add(drained) else {
                failure = Some(
                    NuframeError::ArchiveTooLarge {
                        limit: skipped_limit,
                    }
                    .into(),
                );
                return Ok(sevenz_rust2::EntryDecision::Stop);
            };
            skipped_actual = next_skipped;
            if skipped_actual > skipped_limit {
                failure = Some(
                    NuframeError::ArchiveTooLarge {
                        limit: skipped_limit,
                    }
                    .into(),
                );
                return Ok(sevenz_rust2::EntryDecision::Stop);
            }
            entries.push((name, Vec::new(), false));
            return Ok(sevenz_rust2::EntryDecision::Continue);
        }
        let mut bytes = Vec::new();
        if let Err(err) = data
            .take(max_entry_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
        {
            failure = Some(err.into());
            return Ok(sevenz_rust2::EntryDecision::Stop);
        }
        if bytes.len() as u64 > max_entry_bytes {
            failure = Some(
                NuframeError::EntryTooLarge {
                    name,
                    limit: max_entry_bytes,
                }
                .into(),
            );
            return Ok(sevenz_rust2::EntryDecision::Stop);
        }
        let Some(next_total) = total_bytes.checked_add(bytes.len() as u64) else {
            failure = Some(
                NuframeError::ArchiveTooLarge {
                    limit: max_total_bytes,
                }
                .into(),
            );
            return Ok(sevenz_rust2::EntryDecision::Stop);
        };
        total_bytes = next_total;
        if total_bytes > max_total_bytes {
            failure = Some(
                NuframeError::ArchiveTooLarge {
                    limit: max_total_bytes,
                }
                .into(),
            );
            return Ok(sevenz_rust2::EntryDecision::Stop);
        }
        entries.push((name, bytes, false));
        Ok(sevenz_rust2::EntryDecision::Continue)
    });
    if let Some(err) = failure {
        return Err(err);
    }
    decode_result.map_err(|err| sevenz_read_error(path, err))?;
    Ok(entries)
}

fn sevenz_read_error(path: &Path, err: sevenz_rust2::Error) -> anyhow::Error {
    match err {
        sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_) => {
            NuframeError::EncryptedArchive {
                path: path.display().to_string(),
            }
            .into()
        }
        other => anyhow::Error::new(other).context(format!("Read 7z {}", path.display())),
    }
}

fn read_tar_entries_filtered_cancellable(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    read_tar_entries_with_limits_filtered_cancellable(
        path,
        MAX_ENTRY_BYTES,
        MAX_ARCHIVE_BYTES,
        filter_junk,
        cancel,
    )
}

/// Read tar (`.cbt`) archive entries while enforcing per-entry, total,
/// and entry-count caps. Link and device entries are rejected.
pub fn read_tar_entries_with_limits(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
) -> Result<Vec<Entry>> {
    read_tar_entries_with_limits_filtered(path, max_entry_bytes, max_total_bytes, false)
}

/// [`read_tar_entries_with_limits`] with optional NR-06 name pre-filter:
/// filtered entries keep an empty placeholder and skip both the read and
/// the size caps (their payload is skipped by the tar iterator).
pub fn read_tar_entries_with_limits_filtered(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
) -> Result<Vec<Entry>> {
    read_tar_entries_with_limits_filtered_cancellable(
        path,
        max_entry_bytes,
        max_total_bytes,
        filter_junk,
        None,
    )
}

/// [`read_tar_entries_with_limits_filtered`] checking `cancel` before every
/// entry (NR2-02).
pub fn read_tar_entries_with_limits_filtered_cancellable(
    path: &Path,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    let mut archive = tar::Archive::new(file);
    let mut entries = Vec::new();
    let mut total_bytes = 0u64;
    for item in archive
        .entries()
        .with_context(|| format!("Read tar {}", path.display()))?
    {
        if is_cancelled(cancel) {
            return Err(NuframeError::Cancelled.into());
        }
        let mut entry = item.with_context(|| format!("Read tar {}", path.display()))?;
        if entries.len() >= MAX_ARCHIVE_ENTRIES {
            return Err(NuframeError::TooManyEntries {
                count: entries.len() + 1,
                limit: MAX_ARCHIVE_ENTRIES,
            }
            .into());
        }
        // NR2-04: reject non-UTF8 tar names instead of lossy-mangling
        // them into possible collisions (mirrors the ZIP policy).
        let raw_name = match std::str::from_utf8(entry.path_bytes().as_ref()) {
            Ok(name) => name.replace('\\', "/"),
            Err(_) => {
                return Err(NuframeError::UnsafePath {
                    name: String::from_utf8_lossy(&entry.path_bytes()).into_owned(),
                }
                .into())
            }
        };
        // GNU tar marks directories with a trailing slash; normalize for
        // the path-safety check the same way ZIP entries are checked.
        let is_dir = entry.header().entry_type().is_dir() || raw_name.ends_with('/');
        if !is_safe_archive_path(&raw_name) {
            return Err(NuframeError::UnsafePath { name: raw_name }.into());
        }
        let kind = entry.header().entry_type();
        if kind.is_symlink()
            || kind.is_hard_link()
            || kind.is_character_special()
            || kind.is_block_special()
            || kind.is_fifo()
        {
            return Err(NuframeError::UnsafeLink { name: raw_name }.into());
        }
        let mut bytes = Vec::new();
        if !(is_dir || filter_junk && is_name_filtered_entry(&raw_name)) {
            let declared_size = entry
                .header()
                .size()
                .with_context(|| format!("Read tar entry size for {raw_name}"))?;
            if declared_size > max_entry_bytes {
                return Err(NuframeError::EntryTooLarge {
                    name: raw_name,
                    limit: max_entry_bytes,
                }
                .into());
            }
            entry
                .by_ref()
                .take(max_entry_bytes.saturating_add(1))
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > max_entry_bytes {
                return Err(NuframeError::EntryTooLarge {
                    name: raw_name,
                    limit: max_entry_bytes,
                }
                .into());
            }
            total_bytes = total_bytes
                .checked_add(bytes.len() as u64)
                .context("Archive size overflow")?;
            if total_bytes > max_total_bytes {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: max_total_bytes,
                }
                .into());
            }
        }
        entries.push((raw_name, bytes, is_dir));
    }
    Ok(entries)
}

/// Ensure a directory argument passed to `unrar` ends with the platform path separator.
pub fn ensure_trailing_separator(path: &Path) -> OsString {
    let mut out = path.as_os_str().to_os_string();
    let sep = std::path::MAIN_SEPARATOR;
    let ends_with_sep = path.as_os_str().to_string_lossy().ends_with(['/', '\\']);
    if !ends_with_sep {
        let mut buf = [0u8; 4];
        out.push(sep.encode_utf8(&mut buf));
    }
    out
}

/// Resolve an external tool by bare name against `path_var`, excluding
/// empty/relative entries and the current directory (NR2-05): a planted
/// `unrar.exe`/`rar.exe` next to a comic must never be picked up.
/// Returns an absolute path, or `None` when not found.
pub fn resolve_tool_in_path(
    name: &str,
    path_var: Option<&std::ffi::OsStr>,
    cwd: &Path,
) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
        vec![format!("{name}.exe"), name.to_string()]
    } else {
        vec![name.to_string()]
    };
    let cwd_canon = fs::canonicalize(cwd).unwrap_or_else(|_| cwd.to_path_buf());
    for dir in std::env::split_paths(path_var?) {
        if !dir.is_absolute() {
            continue;
        }
        if fs::canonicalize(&dir).is_ok_and(|d| d == cwd_canon) {
            continue;
        }
        for candidate_name in &names {
            let candidate = dir.join(candidate_name);
            let Ok(meta) = fs::metadata(&candidate) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if meta.permissions().mode() & 0o111 == 0 {
                    continue;
                }
            }
            return Some(candidate);
        }
    }
    None
}

/// Whitelisted child environment (NR2-05): no inherited `RAR`-style
/// config vars; C locale everywhere so listings stay parseable and tool
/// messages are stable. `PATH` is kept for the tools' own helpers.
fn apply_tool_env(command: &mut Command) {
    command.env_clear();
    for var in [
        "PATH",
        "SystemRoot",
        "WINDIR",
        "TEMP",
        "TMP",
        "TMPDIR",
        "HOME",
        "USERPROFILE",
    ] {
        if let Some(value) = std::env::var_os(var) {
            command.env(var, value);
        }
    }
    command.env("LC_ALL", "C").env("LANG", "C");
}

fn read_rar_entries_filtered_cancellable(
    path: &Path,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    read_rar_entries_with_bins_and_timeouts_filtered_cancellable(
        path,
        Path::new("unrar"),
        Path::new("bsdtar"),
        RAR_LIST_TIMEOUT,
        RAR_EXTRACT_TIMEOUT,
        filter_junk,
        cancel,
    )
}

struct TimedOutput {
    success: bool,
    status: String,
    stdout: Vec<u8>,
    stdout_truncated: bool,
    output_incomplete: bool,
    stderr: Vec<u8>,
    timed_out: bool,
    cancelled: bool,
    quota_exceeded: bool,
    output_overflow: bool,
}

/// Total size of regular files under `dir` (no symlink following), stopping
/// early once `limit` is exceeded. Errors are ignored: a file being written
/// concurrently may vanish between listing and stat (NR2-01 watchdog).
fn dir_size_bytes_capped(dir: &Path, limit: u64) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(read) = fs::read_dir(&current) else {
            continue;
        };
        for item in read.flatten() {
            let Ok(meta) = fs::symlink_metadata(item.path()) else {
                continue;
            };
            if meta.is_dir() {
                stack.push(item.path());
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
                if total > limit {
                    return total;
                }
            }
        }
    }
    total
}

fn kill_child_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        const SIGKILL: i32 = 9;
        if let Ok(pid) = i32::try_from(child.id()) {
            if pid > 0 {
                // SAFETY: `child` owns its own process group (`process_group(0)`),
                // and `pid > 0` ensures we never signal group 0 or -1.
                unsafe {
                    let _ = kill(-pid, SIGKILL);
                }
            }
        }
    }
    let _ = child.kill();
}

/// Run a child with piped, byte-capped output, cancellation polling, and a
/// wall-clock timeout. On expiry or cancellation the child (and on Unix its
/// own process group) is killed and reaped (NR-01).
fn run_with_timeout_cancellable(
    command: Command,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
) -> io::Result<TimedOutput> {
    run_with_timeout_cancellable_quota(command, timeout, cancel, None)
}

/// Like [`run_with_timeout_cancellable`], plus an optional disk quota:
/// `quota = (dir, max_bytes)` polls the extraction directory while the
/// child runs and kills it once the quota is exceeded (NR2-01), so a
/// lying listing cannot fill the disk before post-collection caps run.
/// Pipe-cap overflow also kills the child immediately instead of letting
/// it block on a full pipe until the deadline (NR2-06).
fn run_with_timeout_cancellable_quota(
    mut command: Command,
    timeout: Duration,
    cancel: Option<&AtomicBool>,
    quota: Option<(&Path, u64)>,
) -> io::Result<TimedOutput> {
    let deadline = Instant::now()
        .checked_add(timeout)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "timeout duration overflow"))?;
    // Own process group on Unix so a timeout/cancel kill also reaches any
    // grandchildren holding the output pipes open.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut out_pipe = child.stdout.take().expect("stdout piped");
    let mut err_pipe = child.stderr.take().expect("stderr piped");
    let (out_tx, out_rx) = std::sync::mpsc::channel();
    let (err_tx, err_rx) = std::sync::mpsc::channel();
    let overflow = std::sync::Arc::new(AtomicBool::new(false));
    let out_overflow = std::sync::Arc::clone(&overflow);
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = out_pipe
            .by_ref()
            .take(MAX_LISTING_BYTES.saturating_add(1))
            .read_to_end(&mut buf);
        let truncated = (buf.len() as u64) > MAX_LISTING_BYTES;
        if truncated {
            out_overflow.store(true, Ordering::Relaxed);
            buf.truncate(MAX_LISTING_BYTES as usize);
        }
        let _ = out_tx.send((buf, truncated));
    });
    let err_overflow = std::sync::Arc::clone(&overflow);
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = err_pipe
            .by_ref()
            .take(MAX_STDERR_BYTES.saturating_add(1))
            .read_to_end(&mut buf);
        if (buf.len() as u64) > MAX_STDERR_BYTES {
            err_overflow.store(true, Ordering::Relaxed);
            buf.truncate(MAX_STDERR_BYTES as usize);
        }
        let _ = err_tx.send(buf);
    });
    const QUOTA_POLL_INTERVAL: Duration = Duration::from_millis(250);
    let mut last_quota_check = Instant::now()
        .checked_sub(QUOTA_POLL_INTERVAL)
        .unwrap_or_else(Instant::now);
    let mut quota_exceeded = false;
    let mut output_overflow = false;
    let (status, timed_out, cancelled) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status, false, false),
            Ok(None) if is_cancelled(cancel) => {
                kill_child_tree(&mut child);
                break (child.wait()?, false, true);
            }
            Ok(None) if overflow.load(Ordering::Relaxed) => {
                output_overflow = true;
                kill_child_tree(&mut child);
                break (child.wait()?, false, false);
            }
            Ok(None) if Instant::now() >= deadline => {
                kill_child_tree(&mut child);
                break (child.wait()?, true, false);
            }
            Ok(None) if quota.is_some() && last_quota_check.elapsed() >= QUOTA_POLL_INTERVAL => {
                last_quota_check = Instant::now();
                if let Some((dir, limit)) = quota {
                    if dir_size_bytes_capped(dir, limit) > limit {
                        quota_exceeded = true;
                        kill_child_tree(&mut child);
                        break (child.wait()?, false, false);
                    }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                kill_child_tree(&mut child);
                let _ = child.wait();
                if out_rx.recv_timeout(Duration::from_millis(200)).is_ok() {
                    let _ = out_handle.join();
                }
                if err_rx.recv_timeout(Duration::from_millis(200)).is_ok() {
                    let _ = err_handle.join();
                }
                return Err(err);
            }
        }
    };
    // Bounded wait for pipe readers: a surviving grandchild must not
    // stall the caller after the child itself is dead. Join only once the
    // channel has delivered so the thread finishes immediately without blocking.
    let collect_out = |rx: std::sync::mpsc::Receiver<(Vec<u8>, bool)>,
                       handle: std::thread::JoinHandle<()>| {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok((buf, truncated)) => {
                let _ = handle.join();
                (buf, truncated, false)
            }
            Err(_) => (Vec::new(), false, true),
        }
    };
    let collect_err = |rx: std::sync::mpsc::Receiver<Vec<u8>>,
                       handle: std::thread::JoinHandle<()>| {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(buf) => {
                let _ = handle.join();
                buf
            }
            Err(_) => Vec::new(),
        }
    };
    let (stdout, stdout_truncated, output_incomplete) = collect_out(out_rx, out_handle);
    let stderr = collect_err(err_rx, err_handle);
    // The child can exit before the poll loop observes the pipe-cap
    // overflow flag (e.g. a fast extractor flooding stderr past
    // MAX_STDERR_BYTES and exiting 0); re-check after collecting the
    // readers so overflow still fails closed instead of looking like
    // a successful extraction with a mismatched file count.
    let output_overflow = output_overflow || overflow.load(Ordering::Relaxed);
    Ok(TimedOutput {
        success: status.success()
            && !timed_out
            && !cancelled
            && !quota_exceeded
            && !output_overflow,
        status: status.to_string(),
        stdout,
        stdout_truncated,
        output_incomplete,
        stderr,
        timed_out,
        cancelled,
        quota_exceeded,
        output_overflow,
    })
}

fn stderr_detail(out: &TimedOutput) -> String {
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if stderr.is_empty() {
        out.status.clone()
    } else {
        format!("{}: {stderr}", out.status)
    }
}

/// Extract a RAR-based `.cbr` archive using explicit `unrar` and `bsdtar`
/// binaries. Each tool first *lists* the archive; count/size/path/link
/// caps are enforced on the listing before extraction (NR-01). Listing and
/// extraction run under wall-clock timeouts with kill-on-expiry, `unrar`
/// gets `-p-`, and each attempt uses a fresh temporary directory so
/// partial files from a failed run are never collected.
pub fn read_rar_entries_with_bins(
    path: &Path,
    unrar_bin: &Path,
    bsdtar_bin: &Path,
) -> Result<Vec<Entry>> {
    read_rar_entries_with_bins_filtered(path, unrar_bin, bsdtar_bin, false)
}

pub fn read_rar_entries_with_bins_filtered(
    path: &Path,
    unrar_bin: &Path,
    bsdtar_bin: &Path,
    filter_junk: bool,
) -> Result<Vec<Entry>> {
    read_rar_entries_with_bins_and_timeouts_filtered(
        path,
        unrar_bin,
        bsdtar_bin,
        RAR_LIST_TIMEOUT,
        RAR_EXTRACT_TIMEOUT,
        filter_junk,
    )
}

pub fn read_rar_entries_with_bins_and_timeouts(
    path: &Path,
    unrar_bin: &Path,
    bsdtar_bin: &Path,
    list_timeout: Duration,
    extract_timeout: Duration,
) -> Result<Vec<Entry>> {
    read_rar_entries_with_bins_and_timeouts_filtered(
        path,
        unrar_bin,
        bsdtar_bin,
        list_timeout,
        extract_timeout,
        false,
    )
}

pub fn read_rar_entries_with_bins_and_timeouts_filtered(
    path: &Path,
    unrar_bin: &Path,
    bsdtar_bin: &Path,
    list_timeout: Duration,
    extract_timeout: Duration,
    filter_junk: bool,
) -> Result<Vec<Entry>> {
    read_rar_entries_with_bins_and_timeouts_filtered_cancellable(
        path,
        unrar_bin,
        bsdtar_bin,
        list_timeout,
        extract_timeout,
        filter_junk,
        None,
    )
}

/// Like [`read_rar_entries_with_bins_and_timeouts_filtered`], killing the
/// running extractor immediately when `cancel` is set.
pub fn read_rar_entries_with_bins_and_timeouts_filtered_cancellable(
    path: &Path,
    unrar_bin: &Path,
    bsdtar_bin: &Path,
    list_timeout: Duration,
    extract_timeout: Duration,
    filter_junk: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<Entry>> {
    let abs_path = absolutize_path(path)?;
    let mut errors = Vec::new();

    for tool in ["unrar", "bsdtar"] {
        if is_cancelled(cancel) {
            return Err(NuframeError::Cancelled.into());
        }
        let bin_owned;
        let bin = {
            let requested = if tool == "unrar" {
                unrar_bin
            } else {
                bsdtar_bin
            };
            if requested.parent().is_none_or(|p| p.as_os_str().is_empty()) {
                // Bare name: resolve to an absolute PATH entry excluding
                // the current directory (NR2-05) or refuse to run it.
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                match resolve_tool_in_path(
                    &requested.to_string_lossy(),
                    std::env::var_os("PATH").as_deref(),
                    &cwd,
                ) {
                    Some(resolved) => {
                        bin_owned = resolved;
                        &bin_owned
                    }
                    None => {
                        errors.push(format!("{tool}: not found in PATH"));
                        continue;
                    }
                }
            } else {
                requested
            }
        };
        // --- Pre-list and enforce caps before extracting anything. ---
        let mut list_cmd = Command::new(bin);
        apply_tool_env(&mut list_cmd);
        if tool == "unrar" {
            list_cmd.arg("lt").arg("-p-").arg("--").arg(&abs_path);
        } else {
            // `-f` takes `&abs_path` directly as its operand (never parsed as a flag).
            list_cmd.arg("-t").arg("-v").arg("-f").arg(&abs_path);
        }
        let listed = match run_with_timeout_cancellable(list_cmd, list_timeout, cancel) {
            Ok(out) if out.cancelled => {
                return Err(NuframeError::Cancelled.into());
            }
            Ok(out) if out.stdout_truncated => {
                return Err(NuframeError::Generic {
                    detail: format!(
                        "{tool} archive listing exceeded {MAX_LISTING_BYTES} bytes and was rejected"
                    ),
                }
                .into());
            }
            Ok(out) if out.output_overflow => {
                return Err(NuframeError::Generic {
                    detail: format!(
                        "{tool} archive listing output exceeded pipe caps and was rejected"
                    ),
                }
                .into());
            }
            Ok(out) if out.output_incomplete => {
                return Err(NuframeError::Generic {
                    detail: format!("{tool} archive listing output did not finish in time"),
                }
                .into());
            }
            Ok(out) if out.success => {
                let text = String::from_utf8_lossy(&out.stdout);
                if tool == "unrar" {
                    parse_unrar_listing(&text)
                } else {
                    parse_bsdtar_listing(&text)
                }
            }
            Ok(out) if out.timed_out => {
                errors.push(format!("{tool} list timed out"));
                continue;
            }
            Ok(out) => {
                errors.push(format!("{tool} list exited with {}", stderr_detail(&out)));
                continue;
            }
            Err(err) => {
                errors.push(format!("{tool}: {err}"));
                continue;
            }
        };
        if listed.is_empty() {
            errors.push(format!("{tool} list returned no entries"));
            continue;
        }
        // A listing that violates caps is definitive for this archive:
        // do not fall through to the other extractor.
        enforce_listing_limits_filtered(&listed, filter_junk)?;
        // NR2-01: refuse unsized listings for BOTH tools (previously only
        // bsdtar): a missing/unparseable `Size:` must not bypass caps.
        // Fall through to the other extractor instead of failing outright.
        if listed.iter().any(|e| {
            !(e.is_dir
                || e.is_link
                || e.size.is_some()
                || filter_junk && is_name_filtered_entry(&e.name))
        }) {
            errors.push(format!(
                "{tool} list omitted entry sizes; refusing blind extraction"
            ));
            continue;
        }
        if is_cancelled(cancel) {
            return Err(NuframeError::Cancelled.into());
        }

        // --- Extract into a fresh temp dir under timeout. ---
        let tmp = TempDir::new().context("Create temp extraction directory")?;
        let mut extract_cmd = Command::new(bin);
        apply_tool_env(&mut extract_cmd);
        if tool == "unrar" {
            let dest = ensure_trailing_separator(tmp.path());
            extract_cmd
                .arg("x")
                .arg("-o+")
                .arg("-y")
                .arg("-p-")
                .arg("--")
                .arg(&abs_path)
                .arg(&dest);
        } else {
            extract_cmd
                .arg("-x")
                .arg("--no-same-owner")
                .arg("--no-same-permissions")
                .arg("-C")
                .arg(tmp.path())
                .arg("-f")
                .arg(&abs_path);
        }
        // Disk quota (NR2-01): listed total (incl. name-filtered entries
        // the extractor still writes) + 16 MiB slack, capped at the
        // archive cap + slack. A lying extractor is watchdog-killed
        // past it instead of filling the disk until post-collection.
        let listed_total = listed
            .iter()
            .filter(|e| !e.is_dir)
            .fold(0u64, |sum, e| sum.saturating_add(e.size.unwrap_or(0)));
        let quota = listed_total
            .saturating_add(16 * 1024 * 1024)
            .min(MAX_ARCHIVE_BYTES.saturating_add(16 * 1024 * 1024));
        match run_with_timeout_cancellable_quota(
            extract_cmd,
            extract_timeout,
            cancel,
            Some((tmp.path(), quota)),
        ) {
            Ok(out) if out.cancelled => {
                return Err(NuframeError::Cancelled.into());
            }
            Ok(out) if out.quota_exceeded => {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: MAX_ARCHIVE_BYTES,
                }
                .into());
            }
            Ok(out) if out.stdout_truncated => {
                return Err(NuframeError::Generic {
                    detail: format!(
                        "{tool} extraction output exceeded {MAX_LISTING_BYTES} bytes and was rejected"
                    ),
                }
                .into());
            }
            Ok(out) if out.output_overflow => {
                return Err(NuframeError::Generic {
                    detail: format!("{tool} extraction output exceeded pipe caps and was rejected"),
                }
                .into());
            }
            Ok(out) if out.output_incomplete => {
                return Err(NuframeError::Generic {
                    detail: format!("{tool} extraction output did not finish in time"),
                }
                .into());
            }
            Ok(out) if out.success => {
                let mut entries = Vec::new();
                let mut total_bytes = 0u64;
                collect_dir_entries_with_limits_filtered(
                    tmp.path(),
                    tmp.path(),
                    &mut entries,
                    &mut total_bytes,
                    MAX_ENTRY_BYTES,
                    MAX_ARCHIVE_BYTES,
                    filter_junk,
                )?;
                // Parser-differential guard (NR2-01): what was extracted
                // must match the pre-listing file count (e.g. a newline in
                // a name desyncing the listing parser fails here).
                let listed_files = listed.iter().filter(|e| !e.is_dir).count();
                if entries.len() != listed_files {
                    return Err(NuframeError::Generic {
                        detail: format!(
                            "{tool} extraction produced {} file(s) but listing promised {listed_files}; refusing mismatched archive",
                            entries.len()
                        ),
                    }
                    .into());
                }
                sort_entries_natural(&mut entries);
                return Ok(entries);
            }
            Ok(out) if out.timed_out => {
                return Err(NuframeError::RarTimeout {
                    path: path.display().to_string(),
                }
                .into());
            }
            Ok(out) => {
                errors.push(format!("{tool} exited with {}", stderr_detail(&out)));
            }
            Err(err) => {
                errors.push(format!("{tool}: {err}"));
            }
        }
    }

    Err(NuframeError::RarExtractFailed {
        path: path.display().to_string(),
        detail: errors.join("; "),
    }
    .into())
}

/// Recursively collect extracted archive files while rejecting symlinks, unsafe paths, and oversized files.
pub fn collect_dir_entries_with_limits(
    root: &Path,
    dir: &Path,
    out: &mut Vec<Entry>,
    total_bytes: &mut u64,
    max_entry_bytes: u64,
    max_total_bytes: u64,
) -> Result<()> {
    collect_dir_entries_with_limits_filtered(
        root,
        dir,
        out,
        total_bytes,
        max_entry_bytes,
        max_total_bytes,
        false,
    )
}

/// [`collect_dir_entries_with_limits`] with NR-06 name pre-filter: junk /
/// non-image files become empty placeholders without being read into RAM.
/// Safety checks (symlink, hard-link, canonical escape) still run first.
pub fn collect_dir_entries_with_limits_filtered(
    root: &Path,
    dir: &Path,
    out: &mut Vec<Entry>,
    total_bytes: &mut u64,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
) -> Result<()> {
    // Canonical root for escape verification (NR-01): fail closed if the
    // extraction root cannot be canonicalized.
    let canonical_root = fs::canonicalize(root)
        .with_context(|| format!("Canonicalize extraction root {}", root.display()))?;
    let mut entry_count = out.len();
    let mut ctx = CollectCtx {
        root,
        canonical_root: &canonical_root,
        entry_count: &mut entry_count,
        out,
        total_bytes,
        max_entry_bytes,
        max_total_bytes,
        filter_junk,
    };
    collect_dir_entries_inner(&mut ctx, dir, 0)
}

struct CollectCtx<'a> {
    root: &'a Path,
    canonical_root: &'a Path,
    entry_count: &'a mut usize,
    out: &'a mut Vec<Entry>,
    total_bytes: &'a mut u64,
    max_entry_bytes: u64,
    max_total_bytes: u64,
    filter_junk: bool,
}

fn collect_dir_entries_inner(ctx: &mut CollectCtx<'_>, dir: &Path, depth: usize) -> Result<()> {
    if depth > MAX_DIR_DEPTH {
        let rel = dir
            .strip_prefix(ctx.root)
            .unwrap_or(dir)
            .to_string_lossy()
            .replace('\\', "/");
        return Err(NuframeError::UnsafePath { name: rel }.into());
    }
    for item in fs::read_dir(dir)? {
        let item = item?;
        let p = item.path();
        let rel = p
            .strip_prefix(ctx.root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        if !is_safe_archive_path(&rel) {
            return Err(NuframeError::UnsafePath { name: rel }.into());
        }
        let meta = fs::symlink_metadata(&p)?;
        if meta.file_type().is_symlink() {
            return Err(NuframeError::UnsafeLink { name: rel }.into());
        }
        #[cfg(unix)]
        if meta.is_file() {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() > 1 {
                // Extracted hard link: could alias a file outside the
                // extraction directory (NR-01).
                return Err(NuframeError::UnsafeLink { name: rel }.into());
            }
        }
        let canonical =
            fs::canonicalize(&p).with_context(|| format!("Canonicalize extracted entry {rel}"))?;
        if !canonical.starts_with(ctx.canonical_root) {
            return Err(NuframeError::UnsafePath { name: rel }.into());
        }
        if meta.is_dir() {
            *ctx.entry_count += 1;
            if *ctx.entry_count > MAX_ARCHIVE_ENTRIES {
                return Err(NuframeError::TooManyEntries {
                    count: *ctx.entry_count,
                    limit: MAX_ARCHIVE_ENTRIES,
                }
                .into());
            }
            collect_dir_entries_inner(ctx, &p, depth + 1)?;
        } else if meta.is_file() {
            *ctx.entry_count += 1;
            if *ctx.entry_count > MAX_ARCHIVE_ENTRIES {
                return Err(NuframeError::TooManyEntries {
                    count: *ctx.entry_count,
                    limit: MAX_ARCHIVE_ENTRIES,
                }
                .into());
            }
            if ctx.filter_junk && is_name_filtered_entry(&rel) {
                ctx.out.push((rel, Vec::new(), false));
                continue;
            }
            if meta.len() > ctx.max_entry_bytes {
                return Err(NuframeError::EntryTooLarge {
                    name: rel,
                    limit: ctx.max_entry_bytes,
                }
                .into());
            }
            let mut bytes = Vec::new();
            File::open(&p)?
                .take(ctx.max_entry_bytes.saturating_add(1))
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 > ctx.max_entry_bytes {
                return Err(NuframeError::EntryTooLarge {
                    name: rel,
                    limit: ctx.max_entry_bytes,
                }
                .into());
            }
            *ctx.total_bytes = ctx
                .total_bytes
                .checked_add(bytes.len() as u64)
                .context("Archive size overflow")?;
            if *ctx.total_bytes > ctx.max_total_bytes {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: ctx.max_total_bytes,
                }
                .into());
            }
            ctx.out.push((rel, bytes, false));
        } else {
            return Err(NuframeError::UnsafeLink { name: rel }.into());
        }
    }
    Ok(())
}

/// Write comic archive (Stored for already-compressed pages, DEFLATE-9 for the rest).
/// When `.cbr` is requested and the system `rar` binary is available, builds a native RAR archive;
/// otherwise writes a ZIP archive with the `.cbr` extension and
/// returns `used_zip_fallback = true`. `.cb7` writes a real 7z archive and
/// `.cbt` a real tar archive; neither has a fallback.
pub fn write_comic_archive(dest: &Path, entries: &[Entry], format: ArchiveFormat) -> Result<bool> {
    if format == ArchiveFormat::Cbr {
        let abs_dest = absolutize_path(dest)?;
        let parent = abs_dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        if let Some(staged) = stage_rar_archive(parent, entries)? {
            persist_exact_noclobber(staged.path(), &abs_dest)?;
            return Ok(false);
        }
        write_zip_max_compression(dest, entries)?;
        return Ok(true);
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = build_archive_tempfile(parent, entries, format)?;
    tmp.persist_noclobber(dest)
        .map_err(|e| NuframeError::PersistFailed {
            path: dest.display().to_string(),
            detail: e.error.to_string(),
        })?;
    sync_parent_dir(dest);
    Ok(false)
}

/// Atomically write a comic archive into `output_dir` without ever overwriting an existing file.
/// Returns `(final_output_path, used_zip_fallback)`.
pub fn write_comic_archive_noclobber(
    output_dir: &Path,
    source_path: &Path,
    entries: &[Entry],
    format: ArchiveFormat,
) -> Result<(PathBuf, bool)> {
    write_comic_archive_noclobber_cancellable(output_dir, source_path, entries, format, None)
}

/// Like [`write_comic_archive_noclobber`], checking `cancel` before staging and
/// before persisting the final output archive.
pub fn write_comic_archive_noclobber_cancellable(
    output_dir: &Path,
    source_path: &Path,
    entries: &[Entry],
    format: ArchiveFormat,
    cancel: Option<&AtomicBool>,
) -> Result<(PathBuf, bool)> {
    if is_cancelled(cancel) {
        return Err(NuframeError::Cancelled.into());
    }
    fs::create_dir_all(output_dir)?;
    let abs_out_dir = absolutize_path(output_dir)?;
    if format == ArchiveFormat::Cbr {
        if let Some(staged) = stage_rar_archive_cancellable(&abs_out_dir, entries, cancel)? {
            if is_cancelled(cancel) {
                return Err(NuframeError::Cancelled.into());
            }
            let final_path =
                persist_file_noclobber(staged.path(), &abs_out_dir, source_path, format)?;
            return Ok((final_path, false));
        }
    }
    if is_cancelled(cancel) {
        return Err(NuframeError::Cancelled.into());
    }
    let tmp = build_archive_tempfile_cancellable(&abs_out_dir, entries, format, cancel)?;
    if is_cancelled(cancel) {
        return Err(NuframeError::Cancelled.into());
    }
    let final_path = persist_tempfile_noclobber(tmp, &abs_out_dir, source_path, format)?;
    Ok((final_path, format == ArchiveFormat::Cbr))
}

pub fn write_zip_max_compression(dest: &Path, entries: &[Entry]) -> Result<()> {
    write_zip_max_compression_cancellable(dest, entries, None)
}

/// [`write_zip_max_compression`] checking `cancel` before every entry (NR2-02).
pub fn write_zip_max_compression_cancellable(
    dest: &Path,
    entries: &[Entry],
    cancel: Option<&AtomicBool>,
) -> Result<()> {
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = build_zip_tempfile_cancellable(parent, entries, cancel)?;
    tmp.persist_noclobber(dest)
        .map_err(|e| NuframeError::PersistFailed {
            path: dest.display().to_string(),
            detail: e.error.to_string(),
        })?;
    sync_parent_dir(dest);
    Ok(())
}

/// File entries validated for writing: unsafe paths and case-insensitive
/// duplicates are rejected identically for every output container.
fn validated_file_entries(entries: &[Entry]) -> Result<Vec<(&str, &[u8])>> {
    let mut seen_lower = HashSet::new();
    let mut files = Vec::new();
    for (name, bytes, is_dir) in entries {
        if *is_dir {
            continue;
        }
        if !is_safe_archive_path(name) {
            return Err(NuframeError::UnsafePath { name: name.clone() }.into());
        }
        if !seen_lower.insert(name.replace('\\', "/").to_ascii_lowercase()) {
            return Err(NuframeError::DuplicateEntry { name: name.clone() }.into());
        }
        files.push((name.as_str(), bytes.as_slice()));
    }
    Ok(files)
}

fn build_archive_tempfile(
    parent: &Path,
    entries: &[Entry],
    format: ArchiveFormat,
) -> Result<NamedTempFile> {
    build_archive_tempfile_cancellable(parent, entries, format, None)
}

fn build_archive_tempfile_cancellable(
    parent: &Path,
    entries: &[Entry],
    format: ArchiveFormat,
    cancel: Option<&AtomicBool>,
) -> Result<NamedTempFile> {
    match format {
        ArchiveFormat::Cb7 => build_sevenz_tempfile_cancellable(parent, entries, cancel),
        ArchiveFormat::Cbt => build_tar_tempfile_cancellable(parent, entries, cancel),
        // Cbr without system rar falls back to ZIP bytes (see callers).
        ArchiveFormat::Cbz | ArchiveFormat::Cbr => {
            build_zip_tempfile_cancellable(parent, entries, cancel)
        }
    }
}

fn build_sevenz_tempfile_cancellable(
    parent: &Path,
    entries: &[Entry],
    cancel: Option<&AtomicBool>,
) -> Result<NamedTempFile> {
    let files = validated_file_entries(entries)?;
    let tmp = NamedTempFile::new_in(parent).context("Create temporary output file")?;
    {
        let mut writer = sevenz_rust2::ArchiveWriter::new(tmp.as_file())
            .map_err(|err| anyhow::Error::new(err).context("Create 7z archive"))?;
        for (name, bytes) in files {
            if is_cancelled(cancel) {
                return Err(NuframeError::Cancelled.into());
            }
            let entry = sevenz_rust2::ArchiveEntry::new_file(&name.replace('\\', "/"));
            writer
                .push_archive_entry(entry, Some(io::Cursor::new(bytes)))
                .map_err(|err| anyhow::Error::new(err).context(format!("Write 7z entry {name}")))?;
        }
        writer
            .finish()
            .map_err(|err| anyhow::Error::new(err).context("Finish 7z archive"))?;
    }
    tmp.as_file()
        .sync_all()
        .context("Sync temporary archive file")?;
    Ok(tmp)
}

fn build_tar_tempfile_cancellable(
    parent: &Path,
    entries: &[Entry],
    cancel: Option<&AtomicBool>,
) -> Result<NamedTempFile> {
    let files = validated_file_entries(entries)?;
    let tmp = NamedTempFile::new_in(parent).context("Create temporary output file")?;
    {
        let mut builder = tar::Builder::new(tmp.as_file());
        for (name, bytes) in files {
            if is_cancelled(cancel) {
                return Err(NuframeError::Cancelled.into());
            }
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            header.set_mtime(0);
            header.set_entry_type(tar::EntryType::Regular);
            builder
                .append_data(&mut header, name.replace('\\', "/"), io::Cursor::new(bytes))
                .with_context(|| format!("Write tar entry {name}"))?;
        }
        builder.finish().context("Finish tar archive")?;
    }
    tmp.as_file()
        .sync_all()
        .context("Sync temporary archive file")?;
    Ok(tmp)
}

fn build_zip_tempfile_cancellable(
    parent: &Path,
    entries: &[Entry],
    cancel: Option<&AtomicBool>,
) -> Result<NamedTempFile> {
    let files = validated_file_entries(entries)?;
    let tmp = NamedTempFile::new_in(parent).context("Create temporary output file")?;
    {
        let mut writer = ZipWriter::new(tmp.as_file());
        for (name, bytes) in files {
            if is_cancelled(cancel) {
                return Err(NuframeError::Cancelled.into());
            }
            let normalized = name.replace('\\', "/");
            // Already-compressed pages are Stored; text/XML still gets DEFLATE-9.
            let ext = Path::new(&normalized)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            // NR2-13: fixed 1980-01-01 timestamp (like tar mtime 0) so
            // identical inputs produce identical CBZ bytes.
            let epoch = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).unwrap_or_default();
            let opts = if matches!(ext.as_str(), "jpg" | "jpeg" | "webp" | "png") {
                SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Stored)
                    .last_modified_time(epoch)
            } else {
                SimpleFileOptions::default()
                    .compression_method(CompressionMethod::Deflated)
                    .compression_level(Some(9))
                    .last_modified_time(epoch)
            };
            writer.start_file(normalized, opts)?;
            writer.write_all(bytes)?;
        }
        writer.finish()?;
    }
    tmp.as_file()
        .sync_all()
        .context("Sync temporary archive file")?;
    Ok(tmp)
}

/// Best-effort parent-directory sync after persist (NR2-13), mirroring
/// `save_prefs`: a crash must not lose the directory entry of a
/// successfully written archive.
fn sync_parent_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Ok(dir) = fs::File::open(parent) {
            let _ = dir.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

fn persist_tempfile_noclobber(
    mut tmp: NamedTempFile,
    output_dir: &Path,
    source_path: &Path,
    archive_format: ArchiveFormat,
) -> Result<PathBuf> {
    let mut index = 0usize;
    loop {
        let candidate = output_path_candidate(output_dir, source_path, archive_format, index);
        match tmp.persist_noclobber(&candidate) {
            Ok(_) => {
                sync_parent_dir(&candidate);
                return Ok(candidate);
            }
            Err(err)
                if err.error.kind() == io::ErrorKind::AlreadyExists
                    && index < MAX_NOCLOBBER_ATTEMPTS =>
            {
                tmp = err.file;
                index += 1;
            }
            Err(err) => {
                return Err(NuframeError::PersistFailed {
                    path: candidate.display().to_string(),
                    detail: err.error.to_string(),
                }
                .into());
            }
        }
    }
}

/// Copy `src_path` to a brand-new `dest` file without clobbering, syncing contents to disk and
/// removing any partial `dest` file if opening the source, copying, or syncing fails.
pub fn copy_file_noclobber(src_path: &Path, dest: &Path) -> io::Result<()> {
    let mut out = OpenOptions::new().write(true).create_new(true).open(dest)?;
    let res = (|| -> io::Result<()> {
        let mut src = File::open(src_path)?;
        io::copy(&mut src, &mut out)?;
        out.sync_all()?;
        Ok(())
    })();
    if let Err(err) = res {
        drop(out);
        let _ = fs::remove_file(dest);
        return Err(err);
    }
    Ok(())
}

fn persist_exact_noclobber(staged_path: &Path, candidate: &Path) -> Result<()> {
    match fs::hard_link(staged_path, candidate) {
        Ok(()) => Ok(()),
        Err(err)
            if matches!(
                err.kind(),
                io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound
            ) =>
        {
            Err(err.into())
        }
        Err(link_err) => {
            // Fallback for filesystems without hard-link support (e.g., exFAT/FAT32).
            match copy_file_noclobber(staged_path, candidate) {
                Ok(()) => Ok(()),
                Err(copy_err) if copy_err.kind() == io::ErrorKind::AlreadyExists => {
                    Err(copy_err.into())
                }
                Err(copy_err) => Err(anyhow::Error::new(copy_err)
                    .context(format!("hard link fallback after: {link_err}"))),
            }
        }
    }
}

fn persist_file_noclobber(
    staged_path: &Path,
    output_dir: &Path,
    source_path: &Path,
    archive_format: ArchiveFormat,
) -> Result<PathBuf> {
    let mut index = 0usize;
    loop {
        let candidate = output_path_candidate(output_dir, source_path, archive_format, index);
        match persist_exact_noclobber(staged_path, &candidate) {
            Ok(()) => {
                sync_parent_dir(&candidate);
                return Ok(candidate);
            }
            Err(err)
                if err
                    .downcast_ref::<io::Error>()
                    .is_some_and(|io_err| io_err.kind() == io::ErrorKind::AlreadyExists)
                    && index < MAX_NOCLOBBER_ATTEMPTS =>
            {
                index += 1;
            }
            Err(err) => {
                return Err(err.context(format!("Persist archive {}", candidate.display())));
            }
        }
    }
}

struct StagedRar {
    _dir: TempDir,
    archive_path: PathBuf,
}

impl StagedRar {
    fn path(&self) -> &Path {
        &self.archive_path
    }
}

/// Validate and normalize entries before writing a RAR `@listfile` staging directory.
/// Rejects unsafe paths, duplicates, file/directory prefix collisions, newlines,
/// leading `-` / `@` switch/list prefixes, and `@listfile` wildcard/comment
/// characters (`[`, `]`, `#`, `;`).
pub fn prepare_rar_staging_entries(entries: &[Entry]) -> Result<Vec<(String, &[u8])>> {
    let files = validated_file_entries(entries)?;
    let mut staged = Vec::with_capacity(files.len());
    let mut file_keys = HashSet::with_capacity(files.len());
    let mut dir_keys = HashSet::new();
    for (name, bytes) in files {
        let normalized = name.replace('\\', "/");
        if normalized.contains('\n')
            || normalized.contains('\r')
            || normalized.starts_with('-')
            || normalized.starts_with('@')
            || normalized.contains(['[', ']', '#', ';'])
        {
            return Err(NuframeError::UnsafePath {
                name: name.to_string(),
            }
            .into());
        }
        let lower = normalized.to_ascii_lowercase();
        if dir_keys.contains(&lower) {
            return Err(NuframeError::DuplicateEntry {
                name: name.to_string(),
            }
            .into());
        }
        for (idx, ch) in lower.char_indices() {
            if ch == '/' {
                let prefix = &lower[..idx];
                if file_keys.contains(prefix) {
                    return Err(NuframeError::DuplicateEntry {
                        name: name.to_string(),
                    }
                    .into());
                }
                dir_keys.insert(prefix.to_string());
            }
        }
        file_keys.insert(lower);
        staged.push((normalized, bytes));
    }
    Ok(staged)
}

fn resolve_rar_cli() -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    resolve_tool_in_path("rar", std::env::var_os("PATH").as_deref(), &cwd)
}

fn stage_rar_archive(output_parent: &Path, entries: &[Entry]) -> Result<Option<StagedRar>> {
    stage_rar_archive_cancellable(output_parent, entries, None)
}

fn stage_rar_archive_cancellable(
    output_parent: &Path,
    entries: &[Entry],
    cancel: Option<&AtomicBool>,
) -> Result<Option<StagedRar>> {
    if is_cancelled(cancel) {
        return Err(NuframeError::Cancelled.into());
    }
    let staged_entries = prepare_rar_staging_entries(entries)?;
    if staged_entries.is_empty() {
        return Ok(None);
    }
    let Some(rar_bin) = resolve_rar_cli() else {
        return Ok(None);
    };

    let all_compressed = staged_entries.iter().all(|(name, _)| {
        matches!(
            Path::new(name)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "jpg" | "jpeg" | "webp" | "png"
        )
    });
    let compression_flag = if all_compressed { "-m0" } else { "-m5" };

    let payload_dir = TempDir::new().context("Create temporary RAR staging directory")?;
    let list_dir = TempDir::new().context("Create temporary RAR listfile directory")?;
    let stage_dir =
        TempDir::new_in(output_parent).context("Create temporary RAR output directory")?;
    let stage_rar = stage_dir.path().join("archive.rar");

    let mut list_content = String::new();
    for (name, bytes) in staged_entries {
        if is_cancelled(cancel) {
            return Err(NuframeError::Cancelled.into());
        }
        let target = payload_dir.path().join(&name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, bytes)?;
        list_content.push_str(&name);
        list_content.push('\n');
    }

    let list_path = list_dir.path().join("files.lst");
    fs::write(&list_path, list_content).context("Write RAR listfile")?;
    let list_arg = format!("@{}", list_path.display());

    let mut rar_cmd = Command::new(&rar_bin);
    apply_tool_env(&mut rar_cmd);
    rar_cmd
        .arg("a")
        .arg("-ep1")
        .arg(compression_flag)
        .arg("-o-")
        .arg("--")
        .arg(&stage_rar)
        .arg(&list_arg)
        .current_dir(payload_dir.path());
    let output = match run_with_timeout_cancellable(rar_cmd, RAR_EXTRACT_TIMEOUT, cancel) {
        Ok(out) => out,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(err) => {
            return Err(err).context("Run system `rar` command");
        }
    };
    if output.cancelled {
        return Err(NuframeError::Cancelled.into());
    }
    if output.timed_out {
        return Err(NuframeError::RarTimeout {
            path: stage_rar.display().to_string(),
        }
        .into());
    }
    if !output.success {
        return Err(NuframeError::Generic {
            detail: format!("rar exited with {}", stderr_detail(&output)),
        }
        .into());
    }
    // NR2-13: sync staged RAR bytes before hard-linking into place.
    // Open for writing (without truncating): `sync_all` on a read-only
    // handle fails on Windows (FlushFileBuffers needs write access),
    // while Unix `fsync` accepts it.
    fs::OpenOptions::new()
        .write(true)
        .open(&stage_rar)
        .with_context(|| format!("Open staged RAR {}", stage_rar.display()))?
        .sync_all()
        .with_context(|| format!("Sync staged RAR {}", stage_rar.display()))?;
    Ok(Some(StagedRar {
        _dir: stage_dir,
        archive_path: stage_rar,
    }))
}

/// Filter OS junk and optional non-image trash files, and flatten nested subfolders to root.
/// `ComicInfo.xml` metadata is always preserved (moved to the root when flattening).
/// Returns `(kept, os_junk_removed, non_images_removed, flattened, comicinfo_preserved)`.
pub fn scrub_and_flatten_entries(
    raw: Vec<Entry>,
    remove_os_junk: bool,
    flatten_to_root: bool,
) -> (Vec<Entry>, usize, usize, usize, usize) {
    let mut kept = Vec::new();
    let mut os_junk_removed = 0usize;
    let mut non_images_removed = 0usize;
    let mut flattened = 0usize;
    let mut comicinfo_preserved = 0usize;
    let mut used_lower = HashSet::new();

    for (name, bytes, is_dir) in raw {
        if is_dir {
            continue;
        }
        let comicinfo = is_comicinfo_entry(&name);
        if is_os_junk_entry(&name) {
            if remove_os_junk {
                os_junk_removed += 1;
                continue;
            }
        } else if remove_os_junk && !is_convertible_image(&name) && !comicinfo {
            non_images_removed += 1;
            continue;
        }
        if comicinfo {
            comicinfo_preserved += 1;
        }

        let target_name = if flatten_to_root {
            if is_in_subfolder(&name) {
                flattened += 1;
            }
            unique_root_name(&entry_file_name(&name), &mut used_lower)
        } else {
            // Dedupe case-insensitively even without flattening (NR-15).
            let normalized = name.replace('\\', "/");
            match normalized.rsplit_once('/') {
                Some((dir, file)) => unique_path_in_dir(dir, file, &mut used_lower),
                None => unique_root_name(&normalized, &mut used_lower),
            }
        };
        kept.push((target_name, bytes, false));
    }
    sort_entries_natural(&mut kept);
    (
        kept,
        os_junk_removed,
        non_images_removed,
        flattened,
        comicinfo_preserved,
    )
}
