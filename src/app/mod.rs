pub mod console;
pub mod dialogs;
pub mod flags;
pub mod theme;

use crate::{
    app::{
        console::{
            build_console_layout_job, format_compact_log_lines, format_summary_log_line, LogLine,
        },
        theme::{
            draw_icon, eink_panel_card_frame, eink_visuals, format_file_size,
            icon_texture_from_data, load_app_fonts, load_window_icon, muted_text_color,
            option_segment_button, paint_dashed_rect, paint_hairline_divider, primary_icon_button,
            secondary_icon_button, use_two_column_layout, AppIcons,
        },
    },
    error::{localize_error, NuframeError},
    i18n::Language,
    menu::{install_native_menu_localized, MenuAction, NativeMenu},
    pipeline::{process_comic, process_comic_with_progress, ProcessResult},
    types::{
        is_supported_comic, load_prefs, resolve_settings_path, save_prefs, validate_dimensions,
        AppTheme, ArchiveFormat, OutputFormat, Prefs, Settings, DEFAULT_MAX_HEIGHT,
        DEFAULT_MAX_WIDTH, DEFAULT_QUALITY,
    },
};
use eframe::egui;
use std::{
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

enum BatchEvent {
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
    Finished {
        ok_count: usize,
        total_count: usize,
        total_orig: u64,
        total_new: u64,
        cancelled: bool,
    },
}

struct BatchJob {
    rx: mpsc::Receiver<BatchEvent>,
    cancel: Arc<AtomicBool>,
    completed: usize,
    total: usize,
    page_done: usize,
    page_total: usize,
    current: String,
    lang: Language,
    format: OutputFormat,
    handle: Option<thread::JoinHandle<()>>,
}

pub struct NuframeApp {
    pub icons: Option<AppIcons>,
    pub app_icon_texture: Option<egui::TextureHandle>,
    pub queue: Vec<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub format: OutputFormat,
    pub archive_format: ArchiveFormat,
    pub quality: f32,
    pub lossless: bool,
    pub max_width: String,
    pub max_height: String,
    pub remove_os_junk: bool,
    pub flatten_to_root: bool,
    pub grayscale: bool,
    pub lang: Language,
    pub theme: AppTheme,
    pub log_lines: Vec<LogLine>,
    pub show_settings: bool,
    pub show_about: bool,
    pub settings_width: String,
    pub settings_height: String,
    pub settings_lang: Language,
    pub settings_theme: AppTheme,
    pub settings_status: Option<(bool, String)>,
    pub modal_drop_notice: Option<String>,
    saved_default_archive_format: ArchiveFormat,
    saved_default_format: OutputFormat,
    last_cleared_queue: Option<Vec<PathBuf>>,
    last_undo_was_single_remove: bool,
    pending_opened_with: Vec<PathBuf>,
    console_copied_at: Option<Instant>,
    active_job: Option<BatchJob>,
    native_menu: Option<NativeMenu>,
    menu_rx: Option<mpsc::Receiver<MenuAction>>,
    menu_lang: Language,
    title_lang: Language,
    log_revision: u64,
    cached_log_text: String,
    cached_log_rev: u64,
    cached_galley: Option<(u64, bool, u32, Arc<egui::Galley>)>,
    queue_file_sizes: HashMap<PathBuf, Option<u64>>,
}

impl Default for NuframeApp {
    fn default() -> Self {
        Self {
            icons: None,
            app_icon_texture: None,
            queue: Vec::new(),
            output_dir: None,
            format: OutputFormat::Jpeg,
            archive_format: ArchiveFormat::Cbz,
            quality: DEFAULT_QUALITY,
            lossless: false,
            max_width: DEFAULT_MAX_WIDTH.to_string(),
            max_height: DEFAULT_MAX_HEIGHT.to_string(),
            remove_os_junk: true,
            flatten_to_root: true,
            grayscale: false,
            lang: Language::En,
            theme: AppTheme::Light,
            log_lines: Vec::new(),
            show_settings: false,
            show_about: false,
            settings_width: DEFAULT_MAX_WIDTH.to_string(),
            settings_height: DEFAULT_MAX_HEIGHT.to_string(),
            settings_lang: Language::En,
            settings_theme: AppTheme::Light,
            settings_status: None,
            modal_drop_notice: None,
            saved_default_archive_format: ArchiveFormat::Cbz,
            saved_default_format: OutputFormat::Jpeg,
            last_cleared_queue: None,
            last_undo_was_single_remove: false,
            pending_opened_with: Vec::new(),
            console_copied_at: None,
            active_job: None,
            native_menu: None,
            menu_rx: None,
            menu_lang: Language::En,
            title_lang: Language::En,
            log_revision: 0,
            cached_log_text: String::new(),
            cached_log_rev: u64::MAX,
            cached_galley: None,
            queue_file_sizes: HashMap::new(),
        }
    }
}

impl Drop for NuframeApp {
    fn drop(&mut self) {
        self.native_menu = None;
        if let Some(mut job) = self.active_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            // NR2-02: detach instead of joining on the UI thread, so
            // closing the window never hangs behind a long decode/write.
            // The worker owns its inputs, checks `cancel` between stages,
            // writes only via noclobber tempfile persist, and exits on its
            // own; dropping the handle detaches it.
            let _ = job.handle.take();
        }
    }
}

impl NuframeApp {
    fn new(cc: &eframe::CreationContext<'_>, window_icon: Arc<egui::IconData>) -> Self {
        #[cfg(target_os = "macos")]
        {
            // Re-register the Open Documents handler: AppKit overwrites the
            // one installed before run_native during NSApplication launch,
            // which made Finder report "cannot open files in the ... format"
            // despite the correct Info.plist (same fix as Nufolio #52).
            crate::macos_open::install();
            crate::macos_open::set_repaint_ctx(cc.egui_ctx.clone());
        }
        load_app_fonts(&cc.egui_ctx);
        let prefs = resolve_settings_path()
            .map(|p| load_prefs(&p))
            .unwrap_or_default();
        cc.egui_ctx.set_visuals(eink_visuals(prefs.theme));
        let (menu_tx, menu_rx) = mpsc::channel();
        let menu_ctx = cc.egui_ctx.clone();
        let native_menu = install_native_menu_localized(prefs.language, move |action| {
            let _ = menu_tx.send(action);
            menu_ctx.request_repaint();
        });
        // Assign onto a default instance instead of `..Self::default()`:
        // struct-update syntax moves the remaining fields out of the base,
        // which is not allowed for a type implementing `Drop` (E0509).
        let mut app = Self::default();
        app.icons = Some(AppIcons::load(&cc.egui_ctx));
        app.app_icon_texture = Some(icon_texture_from_data(&cc.egui_ctx, &window_icon));
        app.format = prefs.default_image_format;
        app.archive_format = prefs.default_archive_format;
        app.saved_default_format = prefs.default_image_format;
        app.saved_default_archive_format = prefs.default_archive_format;
        app.max_width = prefs.max_width.to_string();
        app.max_height = prefs.max_height.to_string();
        app.settings_width = prefs.max_width.to_string();
        app.settings_height = prefs.max_height.to_string();
        app.lang = prefs.language;
        app.settings_lang = prefs.language;
        app.theme = prefs.theme;
        app.settings_theme = prefs.theme;
        app.native_menu = native_menu;
        app.menu_rx = Some(menu_rx);
        app.menu_lang = prefs.language;
        app.title_lang = prefs.language;
        // Files passed on the command line (Windows Explorer "Open With",
        // Linux file managers) start in the batch queue and report skips.
        let argv_paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        if !argv_paths.is_empty() {
            let (added, duplicates, unsupported) = app.add_paths_classified(argv_paths);
            app.log_drop_result(added, duplicates, unsupported);
        }
        cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Title(
            prefs.language.tr().app_title.to_owned(),
        ));
        app
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let _ = self.add_paths_counted(paths);
    }

    fn normalize_lexical(path: &Path) -> PathBuf {
        let mut out = PathBuf::new();
        let has_root = path.has_root();
        for comp in path.components() {
            match comp {
                Component::CurDir => {}
                Component::ParentDir => {
                    if out.file_name().is_some() {
                        out.pop();
                    } else if !has_root {
                        out.push(comp);
                    }
                }
                other => out.push(other),
            }
        }
        out
    }

    /// Add supported comic paths with canonical deduplication and return
    /// the count of unsupported paths that were skipped.
    pub fn add_paths_counted(&mut self, paths: Vec<PathBuf>) -> usize {
        let (_added, _duplicates, unsupported) = self.add_paths_classified(paths);
        unsupported
    }

    /// Add supported comic paths with canonical deduplication and return
    /// `(added, duplicates_skipped, unsupported_skipped)`.
    pub fn add_paths_classified(&mut self, paths: Vec<PathBuf>) -> (usize, usize, usize) {
        // Canonical dedup: the same file via relative/absolute/symlink paths
        // is queued once (NR-12).
        let canonical = |p: &Path| {
            std::fs::canonicalize(p).unwrap_or_else(|_| {
                let abs = if p.is_absolute() {
                    p.to_path_buf()
                } else {
                    std::env::current_dir()
                        .map(|cwd| cwd.join(p))
                        .unwrap_or_else(|_| p.to_path_buf())
                };
                Self::normalize_lexical(&abs)
            })
        };
        let mut seen: HashSet<PathBuf> = self.queue.iter().map(|p| canonical(p)).collect();
        let mut added = 0usize;
        let mut duplicates = 0usize;
        let mut unsupported = 0usize;
        for p in paths {
            if !is_supported_comic(&p) || !p.is_file() {
                unsupported += 1;
                continue;
            }
            let key = canonical(&p);
            if seen.insert(key) {
                let size = std::fs::metadata(&p).ok().map(|m| m.len());
                self.queue_file_sizes.insert(p.clone(), size);
                self.queue.push(p);
                added += 1;
            } else {
                duplicates += 1;
            }
        }
        if added > 0 {
            self.last_cleared_queue = None;
            self.last_undo_was_single_remove = false;
            let live: HashSet<&PathBuf> = self.queue.iter().collect();
            self.queue_file_sizes.retain(|k, _| live.contains(k));
        }
        (added, duplicates, unsupported)
    }

    /// Clear the queue while keeping a single-step Undo snapshot.
    pub fn clear_queue(&mut self) {
        if !self.queue.is_empty() {
            self.last_cleared_queue = Some(std::mem::take(&mut self.queue));
            self.queue_file_sizes.clear();
            self.last_undo_was_single_remove = false;
        }
    }

    /// Restore the most recently cleared queue snapshot, if present.
    pub fn undo_clear_queue(&mut self) -> bool {
        if let Some(prev) = self.last_cleared_queue.take() {
            for p in &prev {
                self.queue_file_sizes
                    .entry(p.clone())
                    .or_insert_with(|| std::fs::metadata(p).ok().map(|m| m.len()));
            }
            self.queue = prev;
            self.last_undo_was_single_remove = false;
            return true;
        }
        false
    }

    fn log_drop_result(&mut self, added: usize, duplicates: usize, unsupported: usize) {
        if unsupported > 0 {
            let warn_text = format!(
                "⚠ {}",
                self.lang
                    .batch_unsupported_drop()
                    .replace("{count}", &unsupported.to_string())
            );
            self.push_log_line(LogLine {
                kind: console::LogKind::Warning,
                text: warn_text,
                bold_range: None,
            });
        }
        if duplicates > 0 {
            let dup_msg = self
                .lang
                .batch_duplicate_drop()
                .replace("{count}", &duplicates.to_string());
            let info_text = if added > 0 {
                format!("ℹ +{added} · {dup_msg}")
            } else {
                format!("ℹ {dup_msg}")
            };
            self.push_log_line(LogLine {
                kind: console::LogKind::Info,
                text: info_text,
                bold_range: None,
            });
        }
    }

    /// Remove one queued comic by index (NR-12); snapshots queue for Undo, out-of-range is a no-op.
    pub fn remove_queue_item(&mut self, index: usize) {
        if index < self.queue.len() {
            self.last_cleared_queue = Some(self.queue.clone());
            self.last_undo_was_single_remove = true;
            let removed = self.queue.remove(index);
            self.queue_file_sizes.remove(&removed);
        }
    }

    /// Reset output destination to "next to source" (NR-12).
    pub fn reset_output_dir(&mut self) {
        self.output_dir = None;
    }

    pub fn sync_menu_language(&mut self) {
        if self.lang != self.menu_lang {
            if let Some(menu) = &self.native_menu {
                menu.update_language(self.lang);
            }
            self.menu_lang = self.lang;
        }
    }

    pub fn sync_window_title(&mut self, ctx: &egui::Context) {
        if self.lang != self.title_lang {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                self.lang.tr().app_title.to_owned(),
            ));
            self.title_lang = self.lang;
        }
    }

    fn open_comics_dialog(&mut self) {
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Comic Archives", &["cbz", "cbr", "cb7", "cbt"])
            .pick_files()
        {
            let (added, duplicates, unsupported) = self.add_paths_classified(files);
            self.log_drop_result(added, duplicates, unsupported);
        }
    }

    fn open_settings_dialog(&mut self) {
        self.settings_width = self.max_width.clone();
        self.settings_height = self.max_height.clone();
        self.settings_lang = self.lang;
        self.settings_theme = self.theme;
        self.settings_status = None;
        self.modal_drop_notice = None;
        self.show_settings = true;
    }

    fn poll_menu(&mut self) {
        let mut actions = Vec::new();
        if let Some(rx) = &self.menu_rx {
            while let Ok(action) = rx.try_recv() {
                actions.push(action);
            }
        }
        let running = self.is_batch_running();
        for action in actions {
            match action {
                MenuAction::OpenComics if !running => self.open_comics_dialog(),
                MenuAction::Settings if !running => self.open_settings_dialog(),
                MenuAction::About => self.show_about = true,
                MenuAction::OpenComics | MenuAction::Settings => {}
            }
        }
    }

    pub fn persist_prefs(&self) -> anyhow::Result<()> {
        let (max_width, max_height) = validate_dimensions(&self.max_width, &self.max_height)?;
        let path = resolve_settings_path().ok_or(NuframeError::SettingsLocationUnknown)?;
        let prefs = Prefs {
            max_width,
            max_height,
            language: self.lang,
            theme: self.theme,
            default_archive_format: self.archive_format,
            default_image_format: self.format,
        };
        save_prefs(&path, &prefs)
    }

    /// Validate and persist settings to `path` before committing them to live app state.
    /// Preserves previously saved default archive/image formats rather than overwriting
    /// them with transient main-window format selections.
    pub fn save_and_commit_settings(
        &mut self,
        path: &Path,
        width_raw: &str,
        height_raw: &str,
        lang: Language,
        theme: AppTheme,
    ) -> anyhow::Result<()> {
        let (max_width, max_height) = validate_dimensions(width_raw, height_raw)?;
        let prefs = Prefs {
            max_width,
            max_height,
            language: lang,
            theme,
            default_archive_format: self.saved_default_archive_format,
            default_image_format: self.saved_default_format,
        };
        save_prefs(path, &prefs)?;
        self.max_width = max_width.to_string();
        self.max_height = max_height.to_string();
        self.lang = lang;
        self.theme = theme;
        Ok(())
    }

    fn build_settings(&self) -> Option<Settings> {
        let limits = validate_dimensions(&self.max_width, &self.max_height).ok()?;
        Some(Settings {
            format: self.format,
            archive_format: self.archive_format,
            quality: self.quality,
            lossless: self.lossless,
            limits: Some(limits),
            remove_os_junk: self.remove_os_junk,
            flatten_to_root: self.flatten_to_root,
            grayscale: self.grayscale,
        })
    }

    fn push_log_line(&mut self, line: LogLine) {
        self.log_lines.push(line);
        console::trim_log_lines(&mut self.log_lines);
        self.log_revision = self.log_revision.wrapping_add(1);
    }

    fn append_item_result(
        log_lines: &mut Vec<LogLine>,
        path: &Path,
        result: Result<ProcessResult, String>,
        format: OutputFormat,
        lang: Language,
    ) -> Option<(u64, u64)> {
        match result {
            Ok(res) => {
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
                let raw_result = process_comic_with_progress(
                    &path,
                    output_dir.as_deref(),
                    settings,
                    dry_run,
                    Some(&cancel_worker),
                    Some(&report),
                );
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

    fn poll_batch(&mut self) {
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

impl eframe::App for NuframeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_menu();
        self.poll_batch();
        self.sync_menu_language();
        self.sync_window_title(&ctx);
        // Keep Finder "Open With" files (macOS Apple Event queue) buffered until
        // idle so double-clicking a comic during a batch or modal never drops it.
        #[cfg(target_os = "macos")]
        {
            let opened_with = crate::macos_open::take_pending();
            if !opened_with.is_empty() {
                self.pending_opened_with.extend(opened_with);
            }
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect::<Vec<_>>()
        });
        let tr = self.lang.tr();
        let modal_open = self.show_settings || self.show_about;
        if !modal_open {
            self.modal_drop_notice = None;
        }
        if !self.is_batch_running() && !modal_open && !self.pending_opened_with.is_empty() {
            let pending = std::mem::take(&mut self.pending_opened_with);
            let (added, duplicates, unsupported) = self.add_paths_classified(pending);
            self.log_drop_result(added, duplicates, unsupported);
        }
        if !dropped.is_empty() {
            if self.is_batch_running() {
                self.push_log_line(LogLine {
                    kind: console::LogKind::Warning,
                    text: self.lang.batch_drop_ignored().to_string(),
                    bold_range: None,
                });
            } else if modal_open {
                self.modal_drop_notice =
                    Some(format!("⚠ {}", self.lang.batch_drop_modal_blocked()));
            } else {
                let (added, duplicates, unsupported) = self.add_paths_classified(dropped);
                self.log_drop_result(added, duplicates, unsupported);
            }
        }

        let running = self.is_batch_running();
        let files_hovering =
            !modal_open && !running && ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dim_check = validate_dimensions(&self.max_width, &self.max_height);
        let dims_ok = dim_check.is_ok();
        egui::CentralPanel::default().show(ui, |ui| {
            // Disable background panel interaction while Settings or About is open.
            ui.add_enabled_ui(!modal_open, |ui| {
                // Top bar
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.app_icon_texture {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                            tex.id(),
                            egui::vec2(26.0, 26.0),
                        )));
                    }
                    ui.add(
                        egui::Label::new(egui::RichText::new(tr.app_title).heading()).truncate(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(secondary_icon_button(
                                self.icons.as_ref().map(|i| &i.about),
                                tr.btn_about,
                                ui,
                                !modal_open,
                            ))
                            .clicked()
                        {
                            self.show_about = true;
                        }
                        let settings_enabled = !modal_open && !running;
                        if ui
                            .add_enabled(
                                !running,
                                secondary_icon_button(
                                    self.icons.as_ref().map(|i| &i.settings),
                                    tr.btn_settings,
                                    ui,
                                    settings_enabled,
                                ),
                            )
                            .clicked()
                        {
                            self.open_settings_dialog();
                        }
                    });
                });
                ui.separator();

                ui.add_space(10.0);
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                let two_col = use_two_column_layout(avail_w);
                if two_col {
                    let col_gap = 16.0_f32;
                    let card_gap = 12.0_f32;
                    let sidebar_w = (avail_w * 0.34).clamp(300.0, 360.0);
                    let left_w = (avail_w - sidebar_w - col_gap).max(320.0);
                    let queue_drop_h = (avail_h * 0.34).clamp(150.0, 260.0);
                    let inner_item_gap = ui.spacing().item_spacing.x;
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::TOP), |ui| {
                        ui.spacing_mut().item_spacing.x = col_gap;
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.x = inner_item_gap;
                            ui.set_min_width(left_w);
                            ui.set_max_width(left_w);
                            self.render_queue_card(
                                ui,
                                &ctx,
                                modal_open,
                                running,
                                files_hovering,
                                dims_ok,
                                queue_drop_h,
                            );
                            ui.add_space(card_gap);
                            let console_h = ui.available_height().max(150.0);
                            self.render_console_card(ui, &ctx, modal_open, console_h);
                        });
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.x = inner_item_gap;
                            ui.set_min_width(sidebar_w);
                            ui.set_max_width(sidebar_w);
                            self.render_options_card(ui, modal_open, running, &dim_check, avail_h);
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("main_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let (queue_max_h, console_max_h) =
                                compute_panel_heights(ui.available_height());
                            self.render_queue_card(
                                ui,
                                &ctx,
                                modal_open,
                                running,
                                files_hovering,
                                dims_ok,
                                queue_max_h.max(150.0),
                            );
                            ui.add_space(12.0);
                            self.render_options_card(ui, modal_open, running, &dim_check, 0.0);
                            ui.add_space(12.0);
                            self.render_console_card(
                                ui,
                                &ctx,
                                modal_open,
                                console_max_h.max(200.0),
                            );
                        });
                }
            });
        });

        self.show_settings_dialog(&ctx);
        self.show_about_dialog(&ctx);
    }
}

impl NuframeApp {
    #[allow(clippy::too_many_arguments)]
    fn render_queue_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        modal_open: bool,
        running: bool,
        files_hovering: bool,
        dims_ok: bool,
        drop_zone_h: f32,
    ) {
        let tr = self.lang.tr();
        let is_dark = self.theme.is_dark();
        let ink = ui.visuals().text_color();
        let muted = muted_text_color(is_dark);
        let controls_enabled = !modal_open && !running;
        let bold_family = egui::FontFamily::Name("BitterBold".into());

        let heading_queue = self.lang.heading_queue();
        eink_panel_card_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Card header: [icon] Comic queue (count)  |  [+ Add comics] [Output folder] [Clear] [Undo]
            let header_w = ui.available_width();
            let render_queue_title =
                |ui: &mut egui::Ui, queue_len: usize, icons: Option<&AppIcons>| {
                    draw_icon(ui, icons.map(|i| &i.book), 16.0);
                    ui.label(
                        egui::RichText::new(heading_queue)
                            .family(bold_family.clone())
                            .size(14.0),
                    );
                    ui.label(
                        egui::RichText::new(format!("({queue_len})"))
                            .color(muted)
                            .family(egui::FontFamily::Monospace)
                            .size(12.0),
                    );
                };
            ui.add_enabled_ui(!running, |ui| {
                let mut add_clicked = false;
                let mut pick_dir_clicked = false;
                let mut clear_clicked = false;
                let mut undo_clicked = false;
                let undo_info = self
                    .last_cleared_queue
                    .as_ref()
                    .map(Vec::len)
                    .filter(|&c| c > 0);
                let queue_empty = self.queue.is_empty();
                let queue_len = self.queue.len();

                if header_w >= 540.0 {
                    ui.horizontal(|ui| {
                        render_queue_title(ui, queue_len, self.icons.as_ref());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if let Some(count) = undo_info {
                                let undo_word = self.lang.btn_undo();
                                let (undo_label, undo_tip) = if self.last_undo_was_single_remove {
                                    (
                                        format!("↶ {undo_word}"),
                                        format!("{undo_word}: {}", tr.btn_remove),
                                    )
                                } else {
                                    (
                                        format!("↶ {undo_word} ({count})"),
                                        format!("{undo_word}: {count}"),
                                    )
                                };
                                if ui
                                    .add(secondary_icon_button(
                                        None,
                                        &undo_label,
                                        ui,
                                        controls_enabled,
                                    ))
                                    .on_hover_text(undo_tip)
                                    .clicked()
                                {
                                    undo_clicked = true;
                                }
                            }
                            let can_clear = controls_enabled && !queue_empty;
                            if ui
                                .add_enabled(
                                    !queue_empty,
                                    secondary_icon_button(
                                        self.icons.as_ref().map(|i| &i.clear),
                                        tr.btn_clear,
                                        ui,
                                        can_clear,
                                    ),
                                )
                                .clicked()
                            {
                                clear_clicked = true;
                            }
                            if ui
                                .add(secondary_icon_button(
                                    self.icons.as_ref().map(|i| &i.folder),
                                    tr.btn_output_folder,
                                    ui,
                                    controls_enabled,
                                ))
                                .on_hover_text(tr.tooltip_output_folder)
                                .clicked()
                            {
                                pick_dir_clicked = true;
                            }
                            if ui
                                .add(primary_icon_button(
                                    self.icons.as_ref().map(|i| &i.add_files),
                                    tr.btn_add_comics,
                                    ui,
                                    controls_enabled,
                                ))
                                .on_hover_text(tr.tooltip_add_comics)
                                .clicked()
                            {
                                add_clicked = true;
                            }
                        });
                    });
                } else {
                    ui.horizontal(|ui| {
                        render_queue_title(ui, queue_len, self.icons.as_ref());
                    });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(primary_icon_button(
                                self.icons.as_ref().map(|i| &i.add_files),
                                tr.btn_add_comics,
                                ui,
                                controls_enabled,
                            ))
                            .on_hover_text(tr.tooltip_add_comics)
                            .clicked()
                        {
                            add_clicked = true;
                        }
                        if ui
                            .add(secondary_icon_button(
                                self.icons.as_ref().map(|i| &i.folder),
                                tr.btn_output_folder,
                                ui,
                                controls_enabled,
                            ))
                            .on_hover_text(tr.tooltip_output_folder)
                            .clicked()
                        {
                            pick_dir_clicked = true;
                        }
                        let can_clear = controls_enabled && !queue_empty;
                        if ui
                            .add_enabled(
                                !queue_empty,
                                secondary_icon_button(
                                    self.icons.as_ref().map(|i| &i.clear),
                                    tr.btn_clear,
                                    ui,
                                    can_clear,
                                ),
                            )
                            .clicked()
                        {
                            clear_clicked = true;
                        }
                        if let Some(count) = undo_info {
                            let undo_word = self.lang.btn_undo();
                            let undo_label = if self.last_undo_was_single_remove {
                                format!("↶ {undo_word}")
                            } else {
                                format!("↶ {undo_word} ({count})")
                            };
                            if ui
                                .add(secondary_icon_button(
                                    None,
                                    &undo_label,
                                    ui,
                                    controls_enabled,
                                ))
                                .clicked()
                            {
                                undo_clicked = true;
                            }
                        }
                    });
                }

                if add_clicked {
                    self.open_comics_dialog();
                }
                if pick_dir_clicked {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.output_dir = Some(folder);
                    }
                }
                if clear_clicked {
                    self.clear_queue();
                }
                if undo_clicked {
                    self.undo_clear_queue();
                }

                ui.add_space(6.0);

                // Output path row + Reset button
                let dest = self
                    .output_dir
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| tr.label_output_next_to_source.to_string());
                let can_reset_out = controls_enabled && self.output_dir.is_some();
                let mut reset_clicked = false;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(format!("{}:", self.lang.label_output()))
                            .color(muted)
                            .family(bold_family.clone())
                            .size(12.0),
                    );
                    let avail_path_w = (ui.available_width() - 170.0).max(80.0);
                    ui.scope(|ui| {
                        ui.set_max_width(avail_path_w);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(dest.as_str())
                                    .family(egui::FontFamily::Monospace)
                                    .size(12.0),
                            )
                            .truncate(),
                        )
                        .on_hover_text(dest);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.output_dir.is_some(),
                                secondary_icon_button(
                                    None,
                                    tr.btn_reset_output_folder,
                                    ui,
                                    can_reset_out,
                                ),
                            )
                            .clicked()
                        {
                            reset_clicked = true;
                        }
                    });
                });
                if reset_clicked {
                    self.reset_output_dir();
                }

                ui.add_space(4.0);
                paint_hairline_divider(ui, is_dark);
                ui.add_space(8.0);

                // Full-width dashed drop zone & queue table
                let mut remove_index = None;
                let drop_fill = if files_hovering {
                    if is_dark {
                        egui::Color32::from_gray(30)
                    } else {
                        egui::Color32::from_gray(242)
                    }
                } else {
                    ui.visuals().panel_fill
                };
                let drop_resp = egui::Frame::NONE
                    .fill(drop_fill)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.set_min_height(drop_zone_h);
                        egui::ScrollArea::vertical()
                            .id_salt("queue_scroll")
                            .max_height(drop_zone_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if self.queue.is_empty() {
                                    ui.add_space((drop_zone_h - 24.0).max(0.0) * 0.5);
                                    ui.vertical_centered(|ui| {
                                        ui.label(
                                            egui::RichText::new(tr.drop_prompt)
                                                .color(muted)
                                                .size(12.0),
                                        );
                                    });
                                } else {
                                    let inner_w = ui.available_width().max(240.0);
                                    let col_gap = 8.0_f32;
                                    let size_col_w = 84.0_f32;
                                    let action_col_w = 96.0_f32;
                                    let name_col_w =
                                        (inner_w - size_col_w - action_col_w - col_gap * 2.0)
                                            .max(80.0);
                                    let row_item_gap = ui.spacing().item_spacing.x;

                                    // Table header
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = col_gap;
                                        ui.scope(|ui| {
                                            ui.set_min_width(name_col_w);
                                            ui.set_max_width(name_col_w);
                                            ui.label(
                                                egui::RichText::new(self.lang.col_archive())
                                                    .family(bold_family.clone())
                                                    .size(12.0),
                                            );
                                        });
                                        ui.scope(|ui| {
                                            ui.set_min_width(size_col_w);
                                            ui.set_max_width(size_col_w);
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        egui::RichText::new(self.lang.col_size())
                                                            .family(bold_family.clone())
                                                            .size(12.0),
                                                    );
                                                },
                                            );
                                        });
                                        ui.scope(|ui| {
                                            ui.set_min_width(action_col_w);
                                            ui.set_max_width(action_col_w);
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        egui::RichText::new(self.lang.col_action())
                                                            .family(bold_family.clone())
                                                            .size(12.0),
                                                    );
                                                },
                                            );
                                        });
                                    });
                                    ui.add_space(4.0);
                                    paint_hairline_divider(ui, is_dark);

                                    let last_idx = self.queue.len().saturating_sub(1);
                                    for (idx, p) in self.queue.iter().enumerate() {
                                        let name = console::display_file_name(p);
                                        let full = p.display().to_string();
                                        let size_label = self
                                            .queue_file_sizes
                                            .get(p)
                                            .and_then(|s| *s)
                                            .map(format_file_size)
                                            .unwrap_or_else(|| "—".to_string());
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = col_gap;
                                            ui.scope(|ui| {
                                                ui.spacing_mut().item_spacing.x = row_item_gap;
                                                ui.set_min_width(name_col_w);
                                                ui.set_max_width(name_col_w);
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(name.as_str())
                                                            .family(bold_family.clone())
                                                            .size(12.0),
                                                    )
                                                    .truncate(),
                                                )
                                                .on_hover_text(full);
                                            });
                                            ui.scope(|ui| {
                                                ui.set_min_width(size_col_w);
                                                ui.set_max_width(size_col_w);
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        ui.label(
                                                            egui::RichText::new(size_label)
                                                                .family(egui::FontFamily::Monospace)
                                                                .size(12.0),
                                                        );
                                                    },
                                                );
                                            });
                                            ui.scope(|ui| {
                                                ui.set_min_width(action_col_w);
                                                ui.set_max_width(action_col_w);
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        let remove_tip =
                                                            format!("{}: {name}", tr.btn_remove);
                                                        if ui
                                                            .add(secondary_icon_button(
                                                                None,
                                                                tr.btn_remove,
                                                                ui,
                                                                controls_enabled,
                                                            ))
                                                            .on_hover_text(remove_tip)
                                                            .clicked()
                                                        {
                                                            remove_index = Some(idx);
                                                        }
                                                    },
                                                );
                                            });
                                        });
                                        ui.add_space(4.0);
                                        if idx < last_idx {
                                            paint_hairline_divider(ui, is_dark);
                                        }
                                    }
                                }
                            });
                    });
                let drop_rect = drop_resp.response.rect;
                if files_hovering {
                    ui.painter().rect_stroke(
                        drop_rect,
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(2.0_f32, ink),
                        egui::StrokeKind::Middle,
                    );
                } else {
                    let dash_color = if is_dark {
                        egui::Color32::from_gray(132)
                    } else {
                        egui::Color32::from_gray(128)
                    };
                    paint_dashed_rect(
                        ui.painter(),
                        drop_rect,
                        egui::Stroke::new(1.0_f32, dash_color),
                        5.0,
                        4.0,
                    );
                }
                if let Some(idx) = remove_index {
                    self.remove_queue_item(idx);
                }
            });

            ui.add_space(8.0);
            paint_hairline_divider(ui, is_dark);
            ui.add_space(8.0);

            // Card footer: left = batch progress (or quiet summary), right = Preview / Convert
            let valid = !running && dims_ok && !self.queue.is_empty();
            let valid_visual = !modal_open && valid;
            let mut preview_clicked = false;
            let mut convert_clicked = false;
            let mut cancel_clicked = false;
            ui.horizontal_wrapped(|ui| {
                if let Some(job) = &self.active_job {
                    let page_frac = if job.page_total > 0 {
                        job.page_done as f32 / job.page_total as f32
                    } else {
                        0.0
                    };
                    let frac = if job.total > 0 {
                        (job.completed as f32 + page_frac) / job.total as f32
                    } else {
                        0.0
                    };
                    let cancelling = job.cancel.load(Ordering::Relaxed);
                    let cancel_label = if cancelling {
                        format!("{}…", self.lang.btn_cancel())
                    } else {
                        self.lang.btn_cancel().to_string()
                    };
                    let label = if cancelling {
                        cancel_label.clone()
                    } else if job.page_total > 0 {
                        format!(
                            "{}/{} · {} {}/{}",
                            job.completed, job.total, job.current, job.page_done, job.page_total
                        )
                    } else if !job.current.is_empty() {
                        format!("{}/{} · {}", job.completed, job.total, job.current)
                    } else {
                        format!("{}/{}", job.completed, job.total)
                    };
                    let bar_w = (ui.available_width() - 290.0).clamp(110.0, 260.0);
                    ui.add(
                        egui::ProgressBar::new(frac)
                            .desired_width(bar_w)
                            .text(label),
                    );
                    if ui
                        .add_enabled(
                            !cancelling,
                            secondary_icon_button(
                                None,
                                &cancel_label,
                                ui,
                                !modal_open && !cancelling,
                            ),
                        )
                        .clicked()
                    {
                        cancel_clicked = true;
                    }
                } else {
                    let hint_w = (ui.available_width() - 210.0).max(100.0);
                    ui.scope(|ui| {
                        ui.set_max_width(hint_w);
                        ui.label(
                            egui::RichText::new(self.lang.label_output_summary())
                                .color(muted)
                                .size(11.0),
                        );
                    });
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            valid,
                            primary_icon_button(
                                self.icons.as_ref().map(|i| &i.compress),
                                tr.btn_convert,
                                ui,
                                valid_visual,
                            ),
                        )
                        .on_hover_text(tr.tooltip_convert)
                        .clicked()
                    {
                        convert_clicked = true;
                    }
                    if ui
                        .add_enabled(
                            valid,
                            secondary_icon_button(
                                self.icons.as_ref().map(|i| &i.preview),
                                tr.btn_preview,
                                ui,
                                valid_visual,
                            ),
                        )
                        .on_hover_text(tr.tooltip_preview)
                        .clicked()
                    {
                        preview_clicked = true;
                    }
                });
            });
            if preview_clicked {
                self.start_batch(true, ctx.clone());
            }
            if convert_clicked {
                self.start_batch(false, ctx.clone());
            }
            if cancel_clicked {
                self.cancel_batch();
                ctx.request_repaint();
            }
        });
    }

    fn render_console_card(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        modal_open: bool,
        console_card_h: f32,
    ) {
        let tr = self.lang.tr();
        let is_dark = self.theme.is_dark();
        let ink = ui.visuals().text_color();
        let bold_family = egui::FontFamily::Name("BitterBold".into());

        if self.cached_log_rev != self.log_revision {
            console::trim_log_lines(&mut self.log_lines);
            self.cached_log_text = self
                .log_lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            self.cached_log_rev = self.log_revision;
            self.cached_galley = None;
        }
        let copied_recently = self
            .console_copied_at
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        if !copied_recently {
            self.console_copied_at = None;
        }

        eink_panel_card_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let mut copy_clicked = false;
            let console_label = ui
                .horizontal(|ui| {
                    let lbl = ui
                        .label(
                            egui::RichText::new(tr.heading_console)
                                .family(bold_family)
                                .size(14.0),
                        )
                        .on_hover_text(tr.tooltip_console)
                        .id;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let copy_label = if copied_recently {
                            self.lang.btn_copied()
                        } else {
                            self.lang.btn_copy_log()
                        };
                        let can_copy = !self.cached_log_text.is_empty();
                        if ui
                            .add_enabled(
                                can_copy,
                                secondary_icon_button(
                                    None,
                                    copy_label,
                                    ui,
                                    !modal_open && can_copy,
                                ),
                            )
                            .clicked()
                        {
                            copy_clicked = true;
                        }
                    });
                    lbl
                })
                .inner;
            if copy_clicked {
                ctx.copy_text(self.cached_log_text.clone());
                self.console_copied_at = Some(Instant::now());
                ctx.request_repaint_after(Duration::from_millis(1550));
            }

            ui.add_space(6.0);
            let inner_h = (console_card_h - 86.0).max(110.0);
            let desired_rows = ((inner_h / 16.0).floor() as usize).max(4);
            let log_text = self.cached_log_text.as_str();
            let lines = &self.log_lines;
            let log_rev = self.log_revision;
            let cached_galley = &mut self.cached_galley;
            let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                let width_bits = wrap_width.to_bits();
                let buf_str = buf.as_str();
                let is_live_buf = buf_str.len() == log_text.len() && buf_str == log_text;
                if is_live_buf {
                    if let Some((rev, dark, wb, galley)) = cached_galley.as_ref() {
                        if *rev == log_rev && *dark == is_dark && *wb == width_bits {
                            return Arc::clone(galley);
                        }
                    }
                }
                let mono_size = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Monospace)
                    .map(|f| f.size)
                    .unwrap_or(12.0);
                let base_font = egui::FontId::new(mono_size, egui::FontFamily::Monospace);
                let bold_font =
                    egui::FontId::new(mono_size, egui::FontFamily::Name("BitterBold".into()));
                let job = if is_live_buf {
                    build_console_layout_job(lines, is_dark, base_font, bold_font, wrap_width)
                } else {
                    let mut job = egui::text::LayoutJob::single_section(
                        buf.as_str().to_owned(),
                        egui::TextFormat {
                            font_id: base_font,
                            color: console::log_line_color(console::LogKind::Info, is_dark),
                            ..Default::default()
                        },
                    );
                    job.wrap.max_width = wrap_width;
                    job
                };
                let galley = ui.fonts_mut(|f| f.layout_job(job));
                if is_live_buf {
                    *cached_galley = Some((log_rev, is_dark, width_bits, Arc::clone(&galley)));
                }
                galley
            };
            let mut log_str = log_text;
            egui::Frame::NONE
                .fill(ui.visuals().panel_fill)
                .stroke(egui::Stroke::new(1.0_f32, ink))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.set_min_height(inner_h);
                    egui::ScrollArea::vertical()
                        .id_salt("console_scroll")
                        .max_height(inner_h)
                        .auto_shrink([false, false])
                        .stick_to_bottom(true)
                        .show(ui, |ui| {
                            ui.scope(|ui| {
                                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                                ui.visuals_mut().widgets.hovered.bg_stroke = egui::Stroke::NONE;
                                ui.visuals_mut().widgets.active.bg_stroke = egui::Stroke::NONE;
                                ui.add(
                                    egui::TextEdit::multiline(&mut log_str)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(desired_rows)
                                        .layouter(&mut layouter),
                                )
                                .labelled_by(console_label)
                                .on_hover_text(tr.tooltip_console);
                            });
                        });
                });
        });
    }

    fn render_options_card(
        &mut self,
        ui: &mut egui::Ui,
        modal_open: bool,
        running: bool,
        dim_check: &Result<(u32, u32), NuframeError>,
        max_card_h: f32,
    ) {
        let tr = self.lang.tr();
        let is_dark = self.theme.is_dark();
        let muted = muted_text_color(is_dark);
        let controls_enabled = !modal_open && !running;
        let bold_family = egui::FontFamily::Name("BitterBold".into());

        eink_panel_card_frame(ui).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let inner_max_h = if max_card_h > 0.0 {
                (max_card_h - 32.0).max(200.0)
            } else {
                f32::INFINITY
            };
            let mut content = |ui: &mut egui::Ui| {
                // Header: [sliders icon] Optimization options
                ui.horizontal(|ui| {
                    draw_icon(ui, self.icons.as_ref().map(|i| &i.sliders), 16.0);
                    ui.label(
                        egui::RichText::new(self.lang.heading_options())
                            .family(bold_family.clone())
                            .size(14.0),
                    );
                });
                ui.add_space(8.0);

                ui.add_enabled_ui(!running, |ui| {
                    // Output image format — 3-column bordered button grid
                    ui.label(
                        egui::RichText::new(tr.label_image_format)
                            .family(bold_family.clone())
                            .size(12.0),
                    )
                    .on_hover_text(tr.tooltip_image_format);
                    ui.add_space(4.0);
                    let seg_gap = 6.0_f32;
                    let fmt_w = ((ui.available_width() - seg_gap * 2.0) / 3.0).max(48.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = seg_gap;
                        for fmt in OutputFormat::ALL {
                            let selected = self.format == fmt;
                            if ui
                                .add_sized(
                                    [fmt_w, 30.0],
                                    option_segment_button(
                                        fmt.label(),
                                        selected,
                                        ui,
                                        controls_enabled,
                                    ),
                                )
                                .on_hover_text(tr.tooltip_image_format)
                                .clicked()
                            {
                                self.format = fmt;
                            }
                        }
                    });

                    ui.add_space(8.0);

                    // Quality slider row (always mounted on PNG to prevent layout shift)
                    let is_png = self.format == OutputFormat::Png;
                    let is_webp_lossless = self.format == OutputFormat::Webp && self.lossless;
                    let quality_readout = if is_png {
                        self.lang.label_lossless().to_string()
                    } else if is_webp_lossless {
                        tr.chk_lossless.to_string()
                    } else {
                        format!("{:.0}", self.quality)
                    };
                    let quality_label = ui
                        .horizontal(|ui| {
                            let lbl = ui
                                .label(egui::RichText::new(tr.label_quality).size(12.0))
                                .on_hover_text(tr.tooltip_quality)
                                .id;
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        egui::RichText::new(quality_readout)
                                            .family(bold_family.clone())
                                            .size(12.0),
                                    );
                                },
                            );
                            lbl
                        })
                        .inner;
                    let slider_enabled = !(is_png || is_webp_lossless);
                    ui.scope(|ui| {
                        ui.spacing_mut().slider_width = ui.available_width().max(80.0);
                        ui.add_enabled(
                            slider_enabled,
                            egui::Slider::new(&mut self.quality, 10.0..=100.0)
                                .step_by(1.0)
                                .show_value(false),
                        )
                        .labelled_by(quality_label);
                    });
                    if self.format == OutputFormat::Webp {
                        ui.add_space(2.0);
                        ui.checkbox(&mut self.lossless, tr.chk_lossless);
                    }
                    let format_caption = match self.format {
                        OutputFormat::Jpeg => self.lang.caption_jpeg().to_string(),
                        OutputFormat::Webp if self.lossless => {
                            self.lang.caption_webp_lossless().to_string()
                        }
                        OutputFormat::Webp => self
                            .lang
                            .caption_webp_lossy()
                            .replace("{quality}", &format!("{:.0}", self.quality)),
                        OutputFormat::Png => self.lang.caption_png().to_string(),
                    };
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(format_caption).color(muted).size(11.0));

                    ui.add_space(8.0);
                    paint_hairline_divider(ui, is_dark);
                    ui.add_space(8.0);

                    // Output archive format — 2x2 bordered button grid
                    ui.label(
                        egui::RichText::new(tr.label_archive_format)
                            .family(bold_family.clone())
                            .size(12.0),
                    )
                    .on_hover_text(tr.tooltip_archive_format);
                    ui.add_space(4.0);
                    let arch_w = ((ui.available_width() - seg_gap) / 2.0).max(72.0);
                    for row in ArchiveFormat::ALL.chunks(2) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = seg_gap;
                            for &af in row {
                                let selected = self.archive_format == af;
                                if ui
                                    .add_sized(
                                        [arch_w, 30.0],
                                        option_segment_button(
                                            af.label(),
                                            selected,
                                            ui,
                                            controls_enabled,
                                        ),
                                    )
                                    .on_hover_text(tr.tooltip_archive_format)
                                    .clicked()
                                {
                                    self.archive_format = af;
                                }
                            }
                        });
                        ui.add_space(seg_gap);
                    }
                    if self.archive_format == ArchiveFormat::Cbr {
                        ui.label(
                            egui::RichText::new(self.lang.label_cbr_note())
                                .color(muted)
                                .size(11.0),
                        );
                        ui.add_space(4.0);
                    }

                    ui.add_space(4.0);
                    paint_hairline_divider(ui, is_dark);
                    ui.add_space(8.0);

                    // Max dimensions
                    let (w_invalid, h_invalid) = dialogs::dimension_error_flags(dim_check);
                    ui.label(
                        egui::RichText::new(tr.label_max_dimensions)
                            .family(bold_family.clone())
                            .size(12.0),
                    );
                    ui.add_space(4.0);
                    dialogs::dimension_inputs_row(
                        ui,
                        &mut self.max_width,
                        &mut self.max_height,
                        tr.label_max_dimensions,
                        76.0,
                        w_invalid,
                        h_invalid,
                        is_dark,
                    );
                    ui.add_space(4.0);
                    if let Err(err) = dim_check {
                        ui.colored_label(
                            console::log_line_color(console::LogKind::Error, is_dark),
                            err.localized(self.lang),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(self.lang.label_dims_bounds())
                                .color(muted)
                                .size(11.0),
                        );
                    }

                    ui.add_space(8.0);
                    paint_hairline_divider(ui, is_dark);
                    ui.add_space(8.0);

                    // Cleanup & E-Ink grayscale toggles
                    ui.checkbox(&mut self.remove_os_junk, tr.chk_remove_os_junk)
                        .on_hover_text(tr.tooltip_os_junk);
                    ui.add_space(2.0);
                    ui.checkbox(&mut self.flatten_to_root, tr.chk_flatten_root)
                        .on_hover_text(tr.tooltip_flatten);
                    ui.add_space(2.0);
                    ui.checkbox(&mut self.grayscale, tr.chk_grayscale)
                        .on_hover_text(tr.tooltip_grayscale);
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.label(
                            egui::RichText::new(self.lang.label_grayscale_hint())
                                .color(muted)
                                .size(11.0),
                        );
                    });
                });
            };
            if max_card_h > 0.0 {
                egui::ScrollArea::vertical()
                    .id_salt("options_scroll")
                    .max_height(inner_max_h)
                    .auto_shrink([false, true])
                    .show(ui, content);
            } else {
                content(ui);
            }
        });
    }
}

/// Compute clamped `(queue_max_h, console_max_h)` from available panel height.
pub fn compute_panel_heights(available_h: f32) -> (f32, f32) {
    let queue_max_h = (available_h * 0.30).clamp(110.0, 260.0);
    let console_max_h = (available_h - 8.0).clamp(120.0, 320.0);
    (queue_max_h, console_max_h)
}

/// Monotonically apply a `PageProgress` update so out-of-order worker messages
/// never cause the displayed page counter to step backward for the same archive.
pub fn apply_monotonic_page_progress(
    current_name: &mut String,
    page_done: &mut usize,
    page_total: &mut usize,
    path: &Path,
    done: usize,
    total: usize,
) -> bool {
    let next_name = console::display_file_name(path);
    if *current_name == next_name && done < *page_done {
        return false;
    }
    *current_name = next_name;
    *page_done = done;
    *page_total = total;
    true
}

/// Return true when `err` represents cooperative batch cancellation.
pub fn is_cancelled_error(err: &anyhow::Error) -> bool {
    matches!(
        err.downcast_ref::<NuframeError>(),
        Some(NuframeError::Cancelled)
    )
}

pub fn run() -> eframe::Result<()> {
    // Finder delivers opened comics as an Apple Event, not argv (macOS only).
    #[cfg(target_os = "macos")]
    crate::macos_open::install();
    let window_icon = load_window_icon();
    let app_icon = Arc::clone(&window_icon);
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("io.github.rustednewfie.nuframe-comic-optimizer")
        .with_title("Nuframe - Comic Optimizer")
        .with_inner_size([1060.0, 700.0])
        .with_min_inner_size([640.0, 520.0])
        .with_icon(window_icon);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Nuframe",
        options,
        Box::new(move |cc| Ok(Box::new(NuframeApp::new(cc, app_icon)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_file_sizes_pruned_on_remove_and_clear_and_restored_on_undo() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.cbz");
        let b = dir.path().join("b.cbz");
        std::fs::write(&a, b"123").unwrap();
        std::fs::write(&b, b"4567").unwrap();

        let mut app = NuframeApp::default();
        app.add_paths(vec![a.clone(), b.clone()]);
        assert_eq!(app.queue_file_sizes.len(), 2);

        app.remove_queue_item(0);
        assert!(!app.queue_file_sizes.contains_key(&a));
        assert!(app.queue_file_sizes.contains_key(&b));

        assert!(app.undo_clear_queue());
        assert_eq!(app.queue_file_sizes.get(&a), Some(&Some(3)));

        app.clear_queue();
        assert!(app.queue_file_sizes.is_empty());

        assert!(app.undo_clear_queue());
        assert_eq!(app.queue_file_sizes.get(&a), Some(&Some(3)));
        assert_eq!(app.queue_file_sizes.get(&b), Some(&Some(4)));
    }
}
