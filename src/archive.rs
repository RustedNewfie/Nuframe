use crate::{
    imaging::is_convertible_image,
    types::{is_safe_archive_path, ArchiveFormat, Entry},
};
use anyhow::{bail, Context, Result};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::{NamedTempFile, TempDir};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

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

/// Generate a collision-free filename in the archive root (case-insensitive).
pub fn unique_root_name(candidate: &str, used_lower: &mut HashSet<String>) -> String {
    let key = candidate.to_ascii_lowercase();
    if used_lower.insert(key) {
        return candidate.to_string();
    }
    let (stem, ext) = match candidate.rsplit_once('.') {
        Some((s, e)) => (s, format!(".{e}")),
        None => (candidate, String::new()),
    };
    let mut counter = 1usize;
    loop {
        let next = format!("{stem}_{counter}{ext}");
        let next_key = next.to_ascii_lowercase();
        if used_lower.insert(next_key) {
            return next;
        }
        counter += 1;
    }
}

/// Compute a non-destructive output path inside `output_dir`, never overwriting existing files.
pub fn non_destructive_output_path(
    output_dir: &Path,
    source_path: &Path,
    archive_format: ArchiveFormat,
) -> PathBuf {
    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("comic");
    let ext = archive_format.extension();
    let candidate = output_dir.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    let mut index = 1usize;
    loop {
        let alt = output_dir.join(format!("{stem}-{index}.{ext}"));
        if !alt.exists() {
            return alt;
        }
        index += 1;
    }
}

/// Return true if the file header begins with a ZIP magic signature.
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

/// Read entries from a `.cbz` (ZIP) or `.cbr` (RAR or ZIP-disguised-as-CBR) comic archive.
pub fn read_comic_entries(path: &Path) -> Result<Vec<Entry>> {
    if is_zip_magic(path) {
        return read_zip_entries(path);
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "cbr" {
        return read_rar_entries(path);
    }
    read_zip_entries(path)
}

fn read_zip_entries(path: &Path) -> Result<Vec<Entry>> {
    let file = File::open(path).with_context(|| format!("Open {}", path.display()))?;
    let mut archive =
        ZipArchive::new(file).with_context(|| format!("Read ZIP {}", path.display()))?;
    let mut entries = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let raw_name = entry.name()?.into_owned();
        if !is_safe_archive_path(&raw_name) {
            bail!("Unsafe archive path rejected: {raw_name}");
        }
        let is_dir = entry.is_dir() || raw_name.ends_with('/');
        let mut bytes = Vec::new();
        if !is_dir {
            entry.read_to_end(&mut bytes)?;
        }
        entries.push((raw_name, bytes, is_dir));
    }
    Ok(entries)
}

fn read_rar_entries(path: &Path) -> Result<Vec<Entry>> {
    let tmp = TempDir::new().context("Create temp extraction directory")?;
    let status_unrar = Command::new("unrar")
        .arg("x")
        .arg("-o+")
        .arg("-y")
        .arg(path)
        .arg(tmp.path())
        .status();
    let extracted = match status_unrar {
        Ok(s) if s.success() => true,
        _ => Command::new("bsdtar")
            .arg("-xf")
            .arg(path)
            .arg("-C")
            .arg(tmp.path())
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
    };
    if !extracted {
        bail!(
            "Cannot extract RAR-based .cbr archive ({}): install `unrar` or `bsdtar`.",
            path.display()
        );
    }
    let mut entries = Vec::new();
    collect_dir_entries(tmp.path(), tmp.path(), &mut entries)?;
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

fn collect_dir_entries(root: &Path, dir: &Path, out: &mut Vec<Entry>) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let p = item.path();
        let rel = p
            .strip_prefix(root)
            .unwrap_or(&p)
            .to_string_lossy()
            .replace('\\', "/");
        if p.is_dir() {
            collect_dir_entries(root, &p, out)?;
        } else {
            let bytes = fs::read(&p)?;
            out.push((rel, bytes, false));
        }
    }
    Ok(())
}

/// Write comic archive with maximum DEFLATE level 9 compression.
/// When `.cbr` is requested and the system `rar` binary is available, builds a native RAR archive;
/// otherwise writes a maximum-compression ZIP-Deflate-9 archive with the `.cbr` extension and
/// returns `used_zip_fallback = true`.
pub fn write_comic_archive(dest: &Path, entries: &[Entry], format: ArchiveFormat) -> Result<bool> {
    if format == ArchiveFormat::Cbr && try_write_rar_archive(dest, entries).is_ok() {
        return Ok(false);
    }
    write_zip_max_compression(dest, entries)?;
    Ok(format == ArchiveFormat::Cbr)
}

pub fn write_zip_max_compression(dest: &Path, entries: &[Entry]) -> Result<()> {
    let parent = dest.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp = NamedTempFile::new_in(parent).context("Create temporary output file")?;
    {
        let mut writer = ZipWriter::new(tmp.as_file());
        let opts = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(9));
        for (name, bytes, is_dir) in entries {
            if *is_dir {
                continue;
            }
            writer.start_file(name, opts)?;
            writer.write_all(bytes)?;
        }
        writer.finish()?;
    }
    tmp.persist(dest)
        .map_err(|e| anyhow::anyhow!("Persist archive {}: {}", dest.display(), e.error))?;
    Ok(())
}

fn try_write_rar_archive(dest: &Path, entries: &[Entry]) -> Result<()> {
    let tmp = TempDir::new()?;
    let mut names = Vec::new();
    for (name, bytes, is_dir) in entries {
        if *is_dir {
            continue;
        }
        let target = tmp.path().join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, bytes)?;
        names.push(name.clone());
    }
    let status = Command::new("rar")
        .arg("a")
        .arg("-ep1")
        .arg("-m5")
        .arg(dest)
        .args(&names)
        .current_dir(tmp.path())
        .status()?;
    if !status.success() {
        bail!("rar exited with status {status}");
    }
    Ok(())
}

/// Filter OS junk and optional non-image trash files, and flatten nested subfolders to root.
pub fn scrub_and_flatten_entries(
    raw: Vec<Entry>,
    remove_os_junk: bool,
    flatten_to_root: bool,
) -> (Vec<Entry>, usize, usize, usize) {
    let mut kept = Vec::new();
    let mut os_junk_removed = 0usize;
    let mut non_images_removed = 0usize;
    let mut flattened = 0usize;
    let mut used_lower = HashSet::new();

    for (name, bytes, is_dir) in raw {
        if is_dir {
            continue;
        }
        if is_os_junk_entry(&name) {
            if remove_os_junk {
                os_junk_removed += 1;
                continue;
            }
        } else if remove_os_junk && !is_convertible_image(&name) {
            non_images_removed += 1;
            continue;
        }

        let target_name = if flatten_to_root {
            if is_in_subfolder(&name) {
                flattened += 1;
            }
            unique_root_name(&entry_file_name(&name), &mut used_lower)
        } else {
            name.replace('\\', "/")
        };
        kept.push((target_name, bytes, false));
    }
    kept.sort_by_key(|a| a.0.to_ascii_lowercase());
    (kept, os_junk_removed, non_images_removed, flattened)
}
