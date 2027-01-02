//! RAR pre-extraction listing parsing and cap enforcement (NR-01,
//! split out of `archive.rs` in NR2-09). Re-exported from
//! [`crate::archive`] for compatibility.

use crate::{
    archive::{is_name_filtered_entry, MAX_ARCHIVE_BYTES, MAX_ARCHIVE_ENTRIES, MAX_ENTRY_BYTES},
    error::NuframeError,
    types::is_safe_archive_path,
};
use anyhow::Result;

/// One entry from a pre-extraction RAR listing (NR-01).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedEntry {
    pub name: String,
    pub size: Option<u64>,
    pub is_dir: bool,
    pub is_link: bool,
}

/// Parse `unrar lt` (technical list) output. Blocks carry `Name:`, `Type:`
/// and `Size:` fields; unknown fields are ignored.
pub fn parse_unrar_listing(text: &str) -> Vec<ListedEntry> {
    let mut out = Vec::new();
    let mut current: Option<ListedEntry> = None;
    for line in text.lines() {
        let line = line.trim_start();
        if let Some(name) = line.strip_prefix("Name: ") {
            if let Some(done) = current.take() {
                out.push(done);
            }
            current = Some(ListedEntry {
                name: name.trim_end_matches(['\r', '\n']).to_string(),
                size: None,
                is_dir: false,
                is_link: false,
            });
        } else if let Some(entry) = current.as_mut() {
            if let Some(kind) = line.strip_prefix("Type: ") {
                let kind = kind.trim().to_ascii_lowercase();
                entry.is_dir = kind.contains("directory") || kind.contains("folder");
                entry.is_link = kind.contains("link");
            } else if let Some(size) = line.strip_prefix("Size: ") {
                entry.size = size.trim().parse::<u64>().ok();
            }
        }
    }
    if let Some(done) = current.take() {
        out.push(done);
    }
    out
}

/// Parse `bsdtar -tvf` output (both libarchive and GNU-style columns).
/// Size/name extraction is heuristic across tool versions; entry count,
/// unsafe names, and link markers are always recovered, and the
/// post-extraction collection caps remain the hard backstop.
pub fn parse_bsdtar_listing(text: &str) -> Vec<ListedEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches(['\r', '\n']);
        if line.len() < 11 || !line.is_char_boundary(10) {
            continue;
        }
        let mode = &line[..10];
        if !mode.chars().next().is_some_and(|c| "-dlhbcps".contains(c)) {
            continue;
        }
        // Tokenize with byte offsets so the name (which may contain
        // spaces) can be recovered verbatim from its first token.
        let mut tokens: Vec<(usize, &str)> = Vec::new();
        let mut rest = line;
        let mut offset = 0usize;
        while !rest.is_empty() {
            let trimmed = rest.trim_start();
            offset += rest.len() - trimmed.len();
            if trimmed.is_empty() {
                break;
            }
            let tok_len = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
            tokens.push((offset, &trimmed[..tok_len]));
            offset += tok_len;
            rest = &trimmed[tok_len..];
        }
        if tokens.len() < 6 {
            continue;
        }
        let (size, name_start) = if tokens[1].1.contains('/')
            && tokens[2].1.chars().all(|c| c.is_ascii_digit())
            && tokens[3].1.contains('-')
        {
            // GNU tar: mode owner/group size YYYY-MM-DD HH:MM name
            (tokens[2].1.parse::<u64>().ok(), tokens.get(5).map(|t| t.0))
        } else if tokens.len() >= 9 && tokens[4].1.chars().all(|c| c.is_ascii_digit()) {
            // bsdtar: mode links owner group size Mon DD YYYY|HH:MM name
            (tokens[4].1.parse::<u64>().ok(), tokens.get(8).map(|t| t.0))
        } else {
            (None, tokens.last().map(|t| t.0))
        };
        let Some(name_start) = name_start else {
            continue;
        };
        let raw_name = line[name_start..].trim_end_matches(['\r', '\n']);
        let mode_is_link = mode.starts_with('l') || mode.starts_with('h');
        let mode_is_special = mode.starts_with(['b', 'c', 'p', 's']);
        let name = if mode_is_link {
            match raw_name.split_once(" -> ") {
                Some((n, _)) => n,
                None => match raw_name.split_once(" link to ") {
                    Some((n, _)) => n,
                    None => raw_name,
                },
            }
        } else {
            raw_name
        };
        out.push(ListedEntry {
            name: name.to_string(),
            size,
            is_dir: mode.starts_with('d') || name.ends_with('/'),
            is_link: mode_is_link || mode_is_special,
        });
    }
    out
}

/// Enforce archive caps on a pre-extraction listing (NR-01): entry count,
/// per-entry and total uncompressed size, unsafe paths, and link entries
/// are all rejected before a single byte is extracted, so a RAR bomb or a
/// symlink-redirect archive never reaches the filesystem.
pub fn enforce_listing_limits(listed: &[ListedEntry]) -> Result<()> {
    enforce_listing_limits_filtered(listed, false)
}

/// [`enforce_listing_limits`] with optional NR-06 name pre-filter: filtered
/// entries still undergo link and path-safety validation, while their declared
/// sizes are skipped so junk entries never cause false bomb rejections.
pub fn enforce_listing_limits_filtered(listed: &[ListedEntry], filter_junk: bool) -> Result<()> {
    if listed.len() > MAX_ARCHIVE_ENTRIES {
        return Err(NuframeError::TooManyEntries {
            count: listed.len(),
            limit: MAX_ARCHIVE_ENTRIES,
        }
        .into());
    }
    let mut total = 0u64;
    for entry in listed {
        if entry.is_link {
            return Err(NuframeError::UnsafeLink {
                name: entry.name.clone(),
            }
            .into());
        }
        if entry.name.is_empty() && !entry.is_dir {
            return Err(NuframeError::UnsafePath {
                name: entry.name.clone(),
            }
            .into());
        }
        if !entry.name.is_empty() && !is_safe_archive_path(&entry.name) {
            return Err(NuframeError::UnsafePath {
                name: entry.name.clone(),
            }
            .into());
        }
        if entry.is_dir || (filter_junk && is_name_filtered_entry(&entry.name)) {
            continue;
        }
        if let Some(size) = entry.size {
            if size > MAX_ENTRY_BYTES {
                return Err(NuframeError::EntryTooLarge {
                    name: entry.name.clone(),
                    limit: MAX_ENTRY_BYTES,
                }
                .into());
            }
            total = total
                .checked_add(size)
                .ok_or(NuframeError::ArchiveTooLarge {
                    limit: MAX_ARCHIVE_BYTES,
                })?;
            if total > MAX_ARCHIVE_BYTES {
                return Err(NuframeError::ArchiveTooLarge {
                    limit: MAX_ARCHIVE_BYTES,
                }
                .into());
            }
        }
    }
    Ok(())
}
