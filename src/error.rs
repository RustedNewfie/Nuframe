//! Typed, localizable errors and warnings (NR-11).
//!
//! Core functions still return `anyhow::Result`, but every user-facing
//! failure they raise is a [`NuframeError`], so the GUI can downcast it and
//! render it in the selected language via [`NuframeError::localized`]
//! instead of showing English. `Display` renders the English text, which
//! keeps logs, tests, and non-GUI callers unchanged.

use crate::i18n::Language;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NuframeError {
    WidthNotNumber {
        min: u32,
        max: u32,
    },
    HeightNotNumber {
        min: u32,
        max: u32,
    },
    WidthOutOfRange {
        min: u32,
        max: u32,
    },
    HeightOutOfRange {
        min: u32,
        max: u32,
    },
    ArchiveEmpty {
        path: String,
    },
    NoConvertiblePages {
        path: String,
    },
    UnsafePath {
        name: String,
    },
    UnsafeLink {
        name: String,
    },
    DuplicateEntry {
        name: String,
    },
    EntryTooLarge {
        name: String,
        limit: u64,
    },
    ArchiveTooLarge {
        limit: u64,
    },
    TooManyEntries {
        count: usize,
        limit: usize,
    },
    RarExtractFailed {
        path: String,
        detail: String,
    },
    RarTimeout {
        path: String,
    },
    /// Warning: a corrupt/undecodable page was skipped (NR-05).
    PageSkipped {
        name: String,
    },
    /// Warning: skipped page with the underlying decode/encode reason
    /// kept for diagnosis (NR2-10). `detail` is the library/OS message.
    PageSkippedWithReason {
        name: String,
        detail: String,
    },
    /// Warning summary when per-archive warnings were capped (NR2-10).
    WarningsTruncated {
        count: usize,
    },
    /// Encrypted archive (no password support).
    EncryptedArchive {
        path: String,
    },
    /// Source path is not a regular file.
    SourceNotFile {
        path: String,
    },
    /// Output directory is not writable.
    OutputNotWritable {
        path: String,
        detail: String,
    },
    /// WebP dimension limit exceeded.
    WebpTooLarge {
        width: u32,
        height: u32,
        limit: u32,
    },
    /// WebP encoder produced no output.
    WebpEmpty {
        width: u32,
        height: u32,
    },
    /// Page conversion worker panicked.
    WorkerPanicked,
    /// Persisting the output archive failed.
    PersistFailed {
        path: String,
        detail: String,
    },
    /// Warning: animated image converted from its first frame (NR-07).
    AnimatedFirstFrame {
        name: String,
    },
    /// Warning: multi-page image converted from its first page (NR-07).
    MultiPageFirstPage {
        name: String,
    },
    /// Warning: embedded ICC profile dropped, pixels treated as sRGB (NR-07).
    IccProfileDropped {
        name: String,
    },
    SettingsLocationUnknown,
    Cancelled,
    /// Fallback for OS/library errors whose detail text cannot be localized.
    Generic {
        detail: String,
    },
}

impl NuframeError {
    /// Render in `lang` (all 44 languages), substituting template fields.
    pub fn localized(&self, lang: Language) -> String {
        let ex = lang.error_templates();
        let (template, subs): (&str, Vec<(&str, String)>) = match self {
            Self::WidthNotNumber { min, max } => (
                ex.err_width_number,
                vec![("{min}", min.to_string()), ("{max}", max.to_string())],
            ),
            Self::HeightNotNumber { min, max } => (
                ex.err_height_number,
                vec![("{min}", min.to_string()), ("{max}", max.to_string())],
            ),
            Self::WidthOutOfRange { min, max } => (
                ex.err_width_range,
                vec![("{min}", min.to_string()), ("{max}", max.to_string())],
            ),
            Self::HeightOutOfRange { min, max } => (
                ex.err_height_range,
                vec![("{min}", min.to_string()), ("{max}", max.to_string())],
            ),
            Self::ArchiveEmpty { path } => (ex.err_archive_empty, vec![("{path}", path.clone())]),
            Self::NoConvertiblePages { path } => (ex.err_no_pages, vec![("{path}", path.clone())]),
            Self::UnsafePath { name } => (ex.err_unsafe_path, vec![("{name}", name.clone())]),
            Self::UnsafeLink { name } => (ex.err_symlink, vec![("{name}", name.clone())]),
            Self::DuplicateEntry { name } => {
                (ex.err_duplicate_entry, vec![("{name}", name.clone())])
            }
            Self::EntryTooLarge { name, limit } => (
                ex.err_entry_too_large,
                vec![("{name}", name.clone()), ("{limit}", limit.to_string())],
            ),
            Self::ArchiveTooLarge { limit } => (
                ex.err_archive_too_large,
                vec![("{limit}", limit.to_string())],
            ),
            Self::TooManyEntries { count, limit } => (
                ex.err_too_many_entries,
                vec![
                    ("{count}", count.to_string()),
                    ("{limit}", limit.to_string()),
                ],
            ),
            Self::RarExtractFailed { path, detail } => (
                ex.err_rar_failed,
                vec![("{path}", path.clone()), ("{detail}", detail.clone())],
            ),
            Self::RarTimeout { path } => (ex.err_rar_timeout, vec![("{path}", path.clone())]),
            Self::PageSkipped { name } => (ex.err_page_skipped, vec![("{name}", name.clone())]),
            Self::PageSkippedWithReason { name, detail } => (
                ex.err_page_skipped_reason,
                vec![("{name}", name.clone()), ("{detail}", detail.clone())],
            ),
            Self::WarningsTruncated { count } => {
                (ex.err_warnings_more, vec![("{count}", count.to_string())])
            }
            // Typed variants below render through the localized generic
            // template with a structured detail (NR2-10): programmatic
            // matching works, headline stays localized x44.
            Self::EncryptedArchive { path } => (
                ex.err_generic,
                vec![(
                    "{detail}",
                    format!(
                        "{path} is an encrypted archive; password-protected comics are not supported"
                    ),
                )],
            ),
            Self::SourceNotFile { path } => (
                ex.err_generic,
                vec![(
                    "{detail}",
                    format!("Source path is not a regular file: {path}"),
                )],
            ),
            Self::OutputNotWritable { path, detail } => (
                ex.err_generic,
                vec![(
                    "{detail}",
                    format!("Output directory is not writable ({path}): {detail}"),
                )],
            ),
            Self::WebpTooLarge {
                width,
                height,
                limit,
            } => (
                ex.err_generic,
                vec![(
                    "{detail}",
                    format!("WebP dimensions {width}x{height} exceed format limit ({limit}x{limit})"),
                )],
            ),
            Self::WebpEmpty { width, height } => (
                ex.err_generic,
                vec![(
                    "{detail}",
                    format!("WebP encoder produced empty output for {width}x{height} image"),
                )],
            ),
            Self::WorkerPanicked => (
                ex.err_generic,
                vec![("{detail}", "Page conversion worker panicked".to_string())],
            ),
            Self::PersistFailed { path, detail } => (
                ex.err_generic,
                vec![("{detail}", format!("Persist archive {path}: {detail}"))],
            ),
            Self::AnimatedFirstFrame { name } => {
                (ex.err_animated_first_frame, vec![("{name}", name.clone())])
            }
            Self::MultiPageFirstPage { name } => {
                (ex.err_multipage_first_page, vec![("{name}", name.clone())])
            }
            Self::IccProfileDropped { name } => {
                (ex.err_icc_dropped, vec![("{name}", name.clone())])
            }
            Self::SettingsLocationUnknown => (ex.err_settings_location, Vec::new()),
            Self::Cancelled => (ex.err_cancelled, Vec::new()),
            Self::Generic { detail } => (ex.err_generic, vec![("{detail}", detail.clone())]),
        };
        let mut out = String::with_capacity(template.len());
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let after_open = &rest[open..];
            if let Some(close) = after_open.find('}') {
                let token = &after_open[..=close];
                if let Some((_, value)) = subs.iter().find(|(k, _)| *k == token) {
                    out.push_str(value);
                    rest = &after_open[close + 1..];
                    continue;
                }
            }
            out.push('{');
            rest = &after_open[1..];
        }
        out.push_str(rest);
        out
    }

    /// True for non-fatal warnings recorded in `Stats::warnings`.
    pub fn is_warning(&self) -> bool {
        matches!(
            self,
            Self::PageSkipped { .. }
                | Self::PageSkippedWithReason { .. }
                | Self::WarningsTruncated { .. }
                | Self::AnimatedFirstFrame { .. }
                | Self::MultiPageFirstPage { .. }
                | Self::IccProfileDropped { .. }
        )
    }
}

impl fmt::Display for NuframeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.localized(Language::En))
    }
}

impl std::error::Error for NuframeError {}

/// Localize any error produced by the core: typed errors render in `lang`;
/// anything else falls back to its (English/OS) message inside the
/// localized generic template.
pub fn localize_error(err: &anyhow::Error, lang: Language) -> String {
    if let Some(typed) = err.downcast_ref::<NuframeError>() {
        return typed.localized(lang);
    }
    NuframeError::Generic {
        detail: format!("{err:#}"),
    }
    .localized(lang)
}
