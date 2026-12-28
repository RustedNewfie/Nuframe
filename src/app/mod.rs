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
            draw_icon, eink_visuals, icon_texture_from_data, load_app_fonts, load_window_icon,
            primary_icon_button, secondary_icon_button, AppIcons,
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
    collections::HashSet,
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
    pub settings_lang_filter: String,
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
            settings_lang_filter: String::new(),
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
        }
    }
}

impl Drop for NuframeApp {
    fn drop(&mut self) {
        self.native_menu = None;
        if let Some(mut job) = self.active_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            if let Some(handle) = job.handle.take() {
                let _ = handle.join();
            }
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
                self.queue.push(p);
                added += 1;
            } else {
                duplicates += 1;
            }
        }
        if added > 0 {
            self.last_cleared_queue = None;
            self.last_undo_was_single_remove = false;
        }
        (added, duplicates, unsupported)
    }

    /// Clear the queue while keeping a single-step Undo snapshot.
    pub fn clear_queue(&mut self) {
        if !self.queue.is_empty() {
            self.last_cleared_queue = Some(std::mem::take(&mut self.queue));
            self.last_undo_was_single_remove = false;
        }
    }

    /// Restore the most recently cleared queue snapshot, if present.
    pub fn undo_clear_queue(&mut self) -> bool {
        if let Some(prev) = self.last_cleared_queue.take() {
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
            self.queue.remove(index);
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
        self.settings_lang_filter.clear();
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

                egui::ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let (queue_max_h, console_max_h) =
                            compute_panel_heights(ui.available_height());
                        // Mutating controls are locked while a batch runs (NR-08): the
                        // worker holds a settings snapshot, so live edits would lie.
                        ui.add_enabled_ui(!running, |ui| {
                            let controls_enabled = !modal_open && !running;
                            // Queue actions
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
                                    self.open_comics_dialog();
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
                                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                        self.output_dir = Some(folder);
                                    }
                                }
                                let can_clear = controls_enabled && !self.queue.is_empty();
                                if ui
                                    .add_enabled(
                                        !self.queue.is_empty(),
                                        secondary_icon_button(
                                            self.icons.as_ref().map(|i| &i.clear),
                                            tr.btn_clear,
                                            ui,
                                            can_clear,
                                        ),
                                    )
                                    .clicked()
                                {
                                    self.clear_queue();
                                }
                                if let Some(count) = self
                                    .last_cleared_queue
                                    .as_ref()
                                    .map(Vec::len)
                                    .filter(|&c| c > 0)
                                {
                                    let undo_word = self.lang.btn_undo();
                                    let (undo_label, undo_tip) = if self.last_undo_was_single_remove
                                    {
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
                                    if ui.button(undo_label).on_hover_text(undo_tip).clicked() {
                                        self.undo_clear_queue();
                                    }
                                }
                            });

                            // Current output destination + reset to next-to-source (NR-12)
                            ui.horizontal_wrapped(|ui| {
                                let dest = self
                                    .output_dir
                                    .as_ref()
                                    .map(|p| p.display().to_string())
                                    .unwrap_or_else(|| tr.label_output_next_to_source.to_string());
                                let label_text = format!("{}: {dest}", tr.btn_output_folder);
                                ui.add(egui::Label::new(label_text).truncate())
                                    .on_hover_text(dest);
                                let can_reset_out = controls_enabled && self.output_dir.is_some();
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
                                    self.reset_output_dir();
                                }
                            });

                            // Scrollable queue with per-item remove (NR-12), basename display & drag-over highlight
                            let mut remove_index = None;
                            let queue_stroke = if files_hovering {
                                egui::Stroke::new(2.0_f32, ui.visuals().text_color())
                            } else {
                                let border_gray = if self.theme.is_dark() { 96 } else { 150 };
                                egui::Stroke::new(1.0_f32, egui::Color32::from_gray(border_gray))
                            };
                            egui::Frame::NONE
                                .stroke(queue_stroke)
                                .inner_margin(egui::Margin::same(4))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("queue_scroll")
                                        .max_height(queue_max_h)
                                        .show(ui, |ui| {
                                            if self.queue.is_empty() {
                                                ui.label(tr.drop_prompt);
                                            } else {
                                                for (idx, p) in self.queue.iter().enumerate() {
                                                    let name = console::display_file_name(p);
                                                    let full = p.display().to_string();
                                                    ui.horizontal(|ui| {
                                                        let remove_tip =
                                                            format!("{}: {name}", tr.btn_remove);
                                                        if ui
                                                            .button(tr.btn_remove)
                                                            .on_hover_text(remove_tip)
                                                            .clicked()
                                                        {
                                                            remove_index = Some(idx);
                                                        }
                                                        ui.add(egui::Label::new(name).truncate())
                                                            .on_hover_text(full);
                                                    });
                                                }
                                            }
                                        });
                                });
                            if let Some(idx) = remove_index {
                                self.remove_queue_item(idx);
                            }
                            ui.separator();

                            // Selectable output format directly above the quality slider
                            ui.horizontal_wrapped(|ui| {
                                draw_icon(ui, self.icons.as_ref().map(|i| &i.sliders), 15.0);
                                ui.label(tr.label_image_format)
                                    .on_hover_text(tr.tooltip_image_format);
                                for fmt in OutputFormat::ALL {
                                    ui.selectable_value(&mut self.format, fmt, fmt.label());
                                }
                            });
                            // Keep quality row mounted on PNG to prevent vertical layout shift.
                            ui.horizontal_wrapped(|ui| {
                                let quality_label = ui
                                    .label(tr.label_quality)
                                    .on_hover_text(tr.tooltip_quality)
                                    .id;
                                let is_png = self.format == OutputFormat::Png;
                                let enabled = !(is_png
                                    || (self.format == OutputFormat::Webp && self.lossless));
                                ui.add_enabled(
                                    enabled,
                                    egui::Slider::new(&mut self.quality, 10.0..=100.0)
                                        .step_by(1.0)
                                        .show_value(!is_png),
                                )
                                .labelled_by(quality_label);
                                if is_png {
                                    ui.small(self.lang.label_lossless());
                                } else if self.format == OutputFormat::Webp {
                                    ui.checkbox(&mut self.lossless, tr.chk_lossless);
                                }
                            });

                            // Output archive format & resize limits
                            ui.horizontal_wrapped(|ui| {
                                ui.label(tr.label_archive_format)
                                    .on_hover_text(tr.tooltip_archive_format);
                                for af in ArchiveFormat::ALL {
                                    ui.selectable_value(&mut self.archive_format, af, af.label());
                                }
                            });
                            let (w_invalid, h_invalid) = dialogs::dimension_error_flags(&dim_check);
                            ui.label(tr.label_max_dimensions);
                            dialogs::dimension_inputs_row(
                                ui,
                                &mut self.max_width,
                                &mut self.max_height,
                                tr.label_max_dimensions,
                                60.0,
                                w_invalid,
                                h_invalid,
                                self.theme.is_dark(),
                            );
                            if let Err(err) = &dim_check {
                                ui.colored_label(
                                    console::log_line_color(
                                        console::LogKind::Error,
                                        self.theme.is_dark(),
                                    ),
                                    err.localized(self.lang),
                                );
                            } else {
                                ui.small(format!(
                                    "{}–{} × {}–{} px",
                                    crate::types::MIN_WIDTH,
                                    crate::types::MAX_WIDTH,
                                    crate::types::MIN_HEIGHT,
                                    crate::types::MAX_HEIGHT
                                ));
                            }

                            ui.checkbox(&mut self.remove_os_junk, tr.chk_remove_os_junk)
                                .on_hover_text(tr.tooltip_os_junk);
                            ui.checkbox(&mut self.flatten_to_root, tr.chk_flatten_root)
                                .on_hover_text(tr.tooltip_flatten);
                            ui.checkbox(&mut self.grayscale, tr.chk_grayscale)
                                .on_hover_text(tr.tooltip_grayscale);
                        });
                        ui.separator();

                        let valid = !running && dims_ok && !self.queue.is_empty();
                        let valid_visual = !modal_open && valid;
                        ui.horizontal_wrapped(|ui| {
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
                                self.start_batch(true, ctx.clone());
                            }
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
                                self.start_batch(false, ctx.clone());
                            }
                            if let Some(job) = &self.active_job {
                                // Combined archive + per-page progress (NR-08).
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
                                        job.completed,
                                        job.total,
                                        job.current,
                                        job.page_done,
                                        job.page_total
                                    )
                                } else if !job.current.is_empty() {
                                    format!("{}/{} · {}", job.completed, job.total, job.current)
                                } else {
                                    format!("{}/{}", job.completed, job.total)
                                };
                                ui.add(
                                    egui::ProgressBar::new(frac)
                                        .desired_width(220.0)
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
                                    self.cancel_batch();
                                    ctx.request_repaint();
                                }
                            }
                        });

                        // Copyable read-only styled console
                        ui.add_space(6.0);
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
                        let mut copy_clicked = false;
                        let console_label = ui
                            .horizontal(|ui| {
                                let lbl = ui
                                    .label(tr.heading_console)
                                    .on_hover_text(tr.tooltip_console)
                                    .id;
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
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
                                    },
                                );
                                lbl
                            })
                            .inner;
                        if copy_clicked {
                            ctx.copy_text(self.cached_log_text.clone());
                            self.console_copied_at = Some(Instant::now());
                            ctx.request_repaint_after(Duration::from_millis(1550));
                        }
                        let log_text = self.cached_log_text.as_str();
                        let lines = &self.log_lines;
                        let is_dark = self.theme.is_dark();
                        let log_rev = self.log_revision;
                        let cached_galley = &mut self.cached_galley;
                        let mut layouter =
                            |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                let width_bits = wrap_width.to_bits();
                                let buf_str = buf.as_str();
                                let is_live_buf =
                                    buf_str.len() == log_text.len() && buf_str == log_text;
                                if is_live_buf {
                                    if let Some((rev, dark, wb, galley)) = cached_galley.as_ref() {
                                        if *rev == log_rev && *dark == is_dark && *wb == width_bits
                                        {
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
                                let base_font =
                                    egui::FontId::new(mono_size, egui::FontFamily::Monospace);
                                let bold_font = egui::FontId::new(
                                    mono_size,
                                    egui::FontFamily::Name("BitterBold".into()),
                                );
                                let job = if is_live_buf {
                                    build_console_layout_job(
                                        lines, is_dark, base_font, bold_font, wrap_width,
                                    )
                                } else {
                                    let mut job = egui::text::LayoutJob::single_section(
                                        buf.as_str().to_owned(),
                                        egui::TextFormat {
                                            font_id: base_font,
                                            color: console::log_line_color(
                                                console::LogKind::Info,
                                                is_dark,
                                            ),
                                            ..Default::default()
                                        },
                                    );
                                    job.wrap.max_width = wrap_width;
                                    job
                                };
                                let galley = ui.fonts_mut(|f| f.layout_job(job));
                                if is_live_buf {
                                    *cached_galley =
                                        Some((log_rev, is_dark, width_bits, Arc::clone(&galley)));
                                }
                                galley
                            };
                        let mut log_str = log_text;
                        egui::ScrollArea::vertical()
                            .id_salt("console_scroll")
                            .max_height(console_max_h)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut log_str)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(4)
                                        .layouter(&mut layouter),
                                )
                                .labelled_by(console_label);
                            });
                    });
            });
        });

        self.show_settings_dialog(&ctx);
        self.show_about_dialog(&ctx);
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
        .with_inner_size([840.0, 660.0])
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
