//! Background batch worker (split out of `app/mod.rs` in NR2-09):
//! start/poll/cancel/run plus per-item log appending. Deterministic
//! log order is preserved: items are reported in queue order.

use super::{apply_monotonic_page_progress, console, is_cancelled_error, NuframeApp};
use crate::{
    app::console::{format_compact_log_lines, format_summary_log_line, LogLine},
    error::localize_error,
    i18n::Language,
    pipeline::{
        probe_output_dir, process_comic, process_comic_with_progress,
        process_comic_with_progress_preprobed, ProcessResult,
    },
    types::OutputFormat,
};
use eframe::egui;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) enum BatchEvent {
    PageProgress {
        path: PathBuf,
        done: usize,
        total: usize,
    },
    ItemDone {
        path: PathBuf,
        result: Result<ProcessResult, String>,
        completed: usize,
        total: usize,
    },
    BatchError(String),
    Finished {
        ok_count: usize,
        total_count: usize,
        total_orig: u64,
        total_new: u64,
        cancelled: bool,
    },
}

pub(crate) struct BatchJob {
    pub(crate) rx: mpsc::Receiver<BatchEvent>,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) completed: usize,
    pub(crate) total: usize,
    pub(crate) page_done: usize,
    pub(crate) page_total: usize,
    pub(crate) current: String,
    pub(crate) lang: Language,
    pub(crate) format: OutputFormat,
    pub(crate) handle: Option<thread::JoinHandle<()>>,
}

impl NuframeApp {
    fn append_item_result(
        log_lines: &mut Vec<LogLine>,
        path: &Path,
        result: Result<ProcessResult, String>,
        format: OutputFormat,
        lang: Language,
    ) -> Option<(u64, u64)> {
        match result {
            Ok(res) => {
                // NR2-10: warnings are already capped in Stats; the log
                // push itself is bounded by trim_log_lines afterwards.
                for warning in &res.stats.warnings {
                    log_lines.push(LogLine {
                        kind: console::LogKind::Warning,
                        text: format!(
                            "⚠ {}: {}",
                            console::display_file_name(path),
                            warning.localized(lang)
                        ),
                        bold_range: None,
                    });
                }
                log_lines.extend(format_compact_log_lines(
                    path,
                    Some(res.orig_bytes),
                    Some(res.new_bytes),
                    &res.stats,
                    format,
                    lang,
                ));
                Some((res.orig_bytes, res.new_bytes))
            }
            Err(err) => {
                log_lines.push(LogLine {
                    kind: console::LogKind::Error,
                    text: format!("✗ {}: {err}", console::display_file_name(path)),
                    bold_range: None,
                });
                None
            }
        }
    }

    pub fn is_batch_running(&self) -> bool {
        self.active_job.is_some()
    }

    pub fn cancel_batch(&self) {
        if let Some(job) = &self.active_job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn start_batch(&mut self, dry_run: bool, ctx: egui::Context) {
        if self.active_job.is_some() || self.queue.is_empty() {
            return;
        }
        self.refresh_queue_file_sizes();
        let Some(settings) = self.build_settings() else {
            return;
        };
        let paths = self.queue.clone();
        let total = paths.len();
        let output_dir = self.output_dir.clone();
        let lang = self.lang;
        let format = settings.format;
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();

        let handle = thread::spawn(move || {
            let mut ok_count = 0usize;
            let mut total_orig = 0u64;
            let mut total_new = 0u64;
            let mut cancelled = false;
            // NR2-16: probe the shared output directory once per batch.
            let probe_error = if dry_run {
                None
            } else {
                output_dir
                    .as_deref()
                    .and_then(|dir| probe_output_dir(dir).err())
                    .map(|err| localize_error(&err, lang))
            };

            if let Some(err) = probe_error {
                if cancel_worker.load(Ordering::Relaxed) {
                    cancelled = true;
                } else {
                    let _ = tx.send(BatchEvent::BatchError(err));
                }
                let _ = tx.send(BatchEvent::Finished {
                    ok_count: 0,
                    total_count: total,
                    total_orig: 0,
                    total_new: 0,
                    cancelled,
                });
                ctx.request_repaint();
                return;
            }

            for (idx, path) in paths.into_iter().enumerate() {
                if cancel_worker.load(Ordering::Relaxed) {
                    cancelled = true;
                    break;
                }
                let progress_tx = tx.clone();
                let progress_path = path.clone();
                let progress_ctx = ctx.clone();
                let progress_interval = Duration::from_millis(50);
                let last_repaint = Mutex::new((
                    Instant::now()
                        .checked_sub(progress_interval)
                        .unwrap_or_else(Instant::now),
                    0usize,
                ));
                let report = move |done: usize, total: usize| {
                    let should_send = {
                        let mut guard = last_repaint
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if done < guard.1 {
                            false
                        } else if done <= 1
                            || done >= total
                            || guard.0.elapsed() >= progress_interval
                        {
                            guard.0 = Instant::now();
                            guard.1 = done;
                            true
                        } else {
                            false
                        }
                    };
                    if should_send {
                        let _ = progress_tx.send(BatchEvent::PageProgress {
                            path: progress_path.clone(),
                            done,
                            total,
                        });
                        progress_ctx.request_repaint();
                    }
                };
                let _ = tx.send(BatchEvent::PageProgress {
                    path: path.clone(),
                    done: 0,
                    total: 0,
                });
                ctx.request_repaint();
                let raw_result = if output_dir.is_some() && !dry_run {
                    process_comic_with_progress_preprobed(
                        &path,
                        output_dir.as_deref(),
                        settings,
                        dry_run,
                        Some(&cancel_worker),
                        Some(&report),
                    )
                } else {
                    process_comic_with_progress(
                        &path,
                        output_dir.as_deref(),
                        settings,
                        dry_run,
                        Some(&cancel_worker),
                        Some(&report),
                    )
                };
                let result = match raw_result {
                    Ok(res) => {
                        ok_count += 1;
                        total_orig = total_orig.saturating_add(res.orig_bytes);
                        total_new = total_new.saturating_add(res.new_bytes);
                        Ok(res)
                    }
                    Err(err) if is_cancelled_error(&err) => {
                        cancelled = true;
                        break;
                    }
                    Err(err) => Err(localize_error(&err, lang)),
                };
                if tx
                    .send(BatchEvent::ItemDone {
                        path,
                        result,
                        completed: idx + 1,
                        total,
                    })
                    .is_err()
                {
                    return;
                }
                ctx.request_repaint();
            }

            let _ = tx.send(BatchEvent::Finished {
                ok_count,
                total_count: total,
                total_orig,
                total_new,
                cancelled,
            });
            ctx.request_repaint();
        });

        self.active_job = Some(BatchJob {
            rx,
            cancel,
            completed: 0,
            total,
            page_done: 0,
            page_total: 0,
            current: String::new(),
            lang,
            format,
            handle: Some(handle),
        });
    }

    pub(crate) fn poll_batch(&mut self) {
        let mut finished = false;
        let mut worker_disconnected_lang = None;
        let mut log_mutated = false;
        if let Some(job) = self.active_job.as_mut() {
            loop {
                match job.rx.try_recv() {
                    Ok(BatchEvent::PageProgress { path, done, total }) => {
                        apply_monotonic_page_progress(
                            &mut job.current,
                            &mut job.page_done,
                            &mut job.page_total,
                            &path,
                            done,
                            total,
                        );
                    }
                    Ok(BatchEvent::ItemDone {
                        path,
                        result,
                        completed,
                        total,
                    }) => {
                        job.completed = completed;
                        job.total = total;
                        job.page_done = 0;
                        job.page_total = 0;
                        job.current.clear();
                        Self::append_item_result(
                            &mut self.log_lines,
                            &path,
                            result,
                            job.format,
                            job.lang,
                        );
                        log_mutated = true;
                    }
                    Ok(BatchEvent::BatchError(err)) => {
                        self.log_lines.push(LogLine {
                            kind: console::LogKind::Error,
                            text: format!("✗ {err}"),
                            bold_range: None,
                        });
                        log_mutated = true;
                    }
                    Ok(BatchEvent::Finished {
                        ok_count,
                        total_count,
                        total_orig,
                        total_new,
                        cancelled,
                    }) => {
                        if cancelled {
                            self.log_lines.push(LogLine {
                                kind: console::LogKind::Info,
                                text: job.lang.batch_cancelled().to_string(),
                                bold_range: None,
                            });
                        }
                        let mut summary = format_summary_log_line(
                            ok_count,
                            total_count,
                            total_orig,
                            total_new,
                            job.lang,
                        );
                        if cancelled && ok_count == 0 {
                            summary.kind = console::LogKind::Info;
                        }
                        self.log_lines.push(summary);
                        log_mutated = true;
                        finished = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        worker_disconnected_lang = Some(job.lang);
                        finished = true;
                        break;
                    }
                }
            }
        }
        if let Some(lang) = worker_disconnected_lang {
            self.log_lines.push(LogLine {
                kind: console::LogKind::Error,
                text: format!("✗ {}", lang.batch_worker_stopped()),
                bold_range: None,
            });
            log_mutated = true;
        }
        if log_mutated {
            console::trim_log_lines(&mut self.log_lines);
            self.log_revision = self.log_revision.wrapping_add(1);
        }
        if finished {
            // Join the worker instead of detaching it (NR-08).
            if let Some(mut job) = self.active_job.take() {
                if let Some(handle) = job.handle.take() {
                    let _ = handle.join();
                }
            }
        }
    }

    pub fn run_batch(&mut self, dry_run: bool) {
        self.refresh_queue_file_sizes();
        let Some(settings) = self.build_settings() else {
            return;
        };
        let mut ok_count = 0usize;
        let mut total_orig = 0u64;
        let mut total_new = 0u64;
        let mut log_mutated = false;
        for path in &self.queue {
            let result = process_comic(path, self.output_dir.as_deref(), settings, dry_run)
                .map_err(|err| localize_error(&err, self.lang));
            if let Some((orig, new)) = Self::append_item_result(
                &mut self.log_lines,
                path,
                result,
                settings.format,
                self.lang,
            ) {
                ok_count += 1;
                total_orig = total_orig.saturating_add(orig);
                total_new = total_new.saturating_add(new);
            }
            log_mutated = true;
        }
        if !self.queue.is_empty() {
            self.log_lines.push(format_summary_log_line(
                ok_count,
                self.queue.len(),
                total_orig,
                total_new,
                self.lang,
            ));
            log_mutated = true;
        }
        if log_mutated {
            console::trim_log_lines(&mut self.log_lines);
            self.log_revision = self.log_revision.wrapping_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_error_logs_once_without_fake_filename_prefix() {
        let mut app = NuframeApp::default();
        let (tx, rx) = mpsc::channel();
        let msg = "output directory is not writable".to_string();
        tx.send(BatchEvent::BatchError(msg.clone())).unwrap();
        tx.send(BatchEvent::Finished {
            ok_count: 0,
            total_count: 3,
            total_orig: 0,
            total_new: 0,
            cancelled: false,
        })
        .unwrap();
        app.active_job = Some(BatchJob {
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            completed: 0,
            total: 3,
            page_done: 0,
            page_total: 0,
            current: String::new(),
            lang: Language::En,
            format: OutputFormat::Jpeg,
            handle: None,
        });
        app.poll_batch();
        assert!(app.active_job.is_none());
        let error_lines: Vec<&LogLine> = app
            .log_lines
            .iter()
            .filter(|l| l.kind == console::LogKind::Error)
            .collect();
        assert!(!error_lines.is_empty());
        assert_eq!(error_lines[0].text, format!("✗ {msg}"));
    }
}
