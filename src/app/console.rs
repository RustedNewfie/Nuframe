use crate::{
    i18n,
    types::{OutputFormat, Stats},
};
use eframe::egui;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LogKind {
    Info,
    Success,
    Error,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LogLine {
    pub kind: LogKind,
    pub text: String,
    pub bold_range: Option<std::ops::Range<usize>>,
}

pub fn display_file_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn format_compact_log_lines(
    display_path: &Path,
    orig_bytes: Option<u64>,
    new_bytes: Option<u64>,
    s: &Stats,
    format: OutputFormat,
    lang: i18n::Language,
) -> Vec<LogLine> {
    let tr = lang.tr();
    let name = display_file_name(display_path);
    let mut text = format!("✓ {name}: ");
    let bold_range = match (orig_bytes, new_bytes) {
        (Some(a), Some(b)) => {
            let pct = if a > 0 {
                100.0 * (a as f64 - b as f64) / a as f64
            } else {
                0.0
            };
            let span = format!(
                "{:.2}→{:.2} MB ({pct:+.1}%)",
                a as f64 / 1e6,
                b as f64 / 1e6
            );
            let start = text.len();
            text.push_str(&span);
            let end = text.len();
            text.push_str(" · ");
            Some(start..end)
        }
        _ => None,
    };

    let mut parts = vec![format!(
        "{} {} ({})",
        s.images,
        tr.log_images,
        format.label()
    )];
    if s.resized > 0 {
        parts.push(format!("{} {}", s.resized, tr.log_resized));
    }
    if s.flattened > 0 {
        parts.push(format!("{} {}", s.flattened, tr.log_flattened));
    }
    if s.total_scrubbed() > 0 {
        parts.push(format!("{} {}", s.total_scrubbed(), tr.log_junk_removed));
    }
    if s.grayscale > 0 {
        parts.push(format!("{} {}", s.grayscale, tr.log_grayscale));
    }
    if s.issues > 0 {
        parts.push(format!("{} {}", s.issues, tr.log_issues));
    }
    text.push_str(&parts.join(", "));

    let mut lines = vec![LogLine {
        kind: LogKind::Success,
        text,
        bold_range,
    }];
    if !s.details.is_empty() {
        let details = s
            .details
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(LogLine {
            kind: LogKind::Info,
            text: format!("  {details}"),
            bold_range: None,
        });
    }
    lines
}

pub fn format_summary_log_line(
    success_count: usize,
    total_count: usize,
    total_orig_bytes: u64,
    total_new_bytes: u64,
    lang: i18n::Language,
) -> LogLine {
    let saved_bytes = total_orig_bytes as f64 - total_new_bytes as f64;
    let saved_mb = saved_bytes / 1e6;
    let pct = if total_orig_bytes > 0 {
        100.0 * saved_bytes / total_orig_bytes as f64
    } else {
        0.0
    };
    let (prefix, bold_span) = lang.format_batch_summary(success_count, total_count, saved_mb, pct);
    let start = prefix.len();
    let text = format!("{prefix}{bold_span}");
    let end = text.len();
    LogLine {
        kind: if success_count > 0 {
            LogKind::Success
        } else {
            LogKind::Error
        },
        text,
        bold_range: Some(start..end),
    }
}

pub fn log_line_color(kind: LogKind, is_dark: bool) -> egui::Color32 {
    match (kind, is_dark) {
        (LogKind::Success, true) => egui::Color32::from_rgb(74, 222, 128),
        (LogKind::Success, false) => egui::Color32::from_rgb(22, 163, 74),
        (LogKind::Error, true) => egui::Color32::from_rgb(248, 113, 113),
        (LogKind::Error, false) => egui::Color32::from_rgb(220, 38, 38),
        (LogKind::Info, true) => egui::Color32::WHITE,
        (LogKind::Info, false) => egui::Color32::BLACK,
    }
}
