pub mod console;
pub mod dialogs;
pub mod flags;
pub mod theme;

use crate::{
    app::{
        console::{format_compact_log_lines, format_summary_log_line, LogLine},
        theme::{
            draw_icon, eink_visuals, load_app_fonts, load_app_icon_texture, load_window_icon,
            primary_icon_button, secondary_icon_button, AppIcons,
        },
    },
    i18n::Language,
    pipeline::process_comic,
    types::{
        is_supported_comic, load_prefs, resolve_settings_path, save_prefs, validate_dimensions,
        AppTheme, ArchiveFormat, OutputFormat, Prefs, Settings, DEFAULT_MAX_HEIGHT,
        DEFAULT_MAX_WIDTH, DEFAULT_QUALITY,
    },
};
use eframe::egui;
use std::path::PathBuf;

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
        }
    }
}

impl NuframeApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        load_app_fonts(&cc.egui_ctx);
        let prefs = resolve_settings_path()
            .map(|p| load_prefs(&p))
            .unwrap_or_default();
        cc.egui_ctx.set_visuals(eink_visuals(prefs.theme));
        Self {
            icons: Some(AppIcons::load(&cc.egui_ctx)),
            app_icon_texture: Some(load_app_icon_texture(&cc.egui_ctx)),
            format: prefs.default_image_format,
            archive_format: prefs.default_archive_format,
            max_width: prefs.max_width.to_string(),
            max_height: prefs.max_height.to_string(),
            settings_width: prefs.max_width.to_string(),
            settings_height: prefs.max_height.to_string(),
            lang: prefs.language,
            settings_lang: prefs.language,
            theme: prefs.theme,
            settings_theme: prefs.theme,
            ..Self::default()
        }
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        for p in paths {
            if is_supported_comic(&p) && !self.queue.contains(&p) {
                self.queue.push(p);
            }
        }
    }

    pub fn persist_prefs(&self) {
        if let Some(path) = resolve_settings_path() {
            let prefs = Prefs {
                max_width: self.max_width.parse().unwrap_or(DEFAULT_MAX_WIDTH),
                max_height: self.max_height.parse().unwrap_or(DEFAULT_MAX_HEIGHT),
                language: self.lang,
                theme: self.theme,
                default_archive_format: self.archive_format,
                default_image_format: self.format,
            };
            let _ = save_prefs(&path, &prefs);
        }
    }

    pub fn run_batch(&mut self, dry_run: bool) {
        let Ok(limits) = validate_dimensions(&self.max_width, &self.max_height) else {
            return;
        };
        let settings = Settings {
            format: self.format,
            archive_format: self.archive_format,
            quality: self.quality,
            lossless: self.lossless,
            limits: Some(limits),
            remove_os_junk: self.remove_os_junk,
            flatten_to_root: self.flatten_to_root,
            grayscale: self.grayscale,
        };
        let mut ok_count = 0usize;
        let mut total_orig = 0u64;
        let mut total_new = 0u64;
        for path in &self.queue {
            match process_comic(path, self.output_dir.as_deref(), settings, dry_run) {
                Ok(res) => {
                    ok_count += 1;
                    total_orig += res.orig_bytes;
                    total_new += res.new_bytes;
                    self.log_lines.extend(format_compact_log_lines(
                        path,
                        Some(res.orig_bytes),
                        Some(res.new_bytes),
                        &res.stats,
                        settings.format,
                        self.lang,
                    ));
                }
                Err(err) => {
                    self.log_lines.push(LogLine {
                        kind: console::LogKind::Error,
                        text: format!("✗ {}: {err}", console::display_file_name(path)),
                        bold_range: None,
                    });
                }
            }
        }
        if !self.queue.is_empty() {
            self.log_lines.push(format_summary_log_line(
                ok_count,
                self.queue.len(),
                total_orig,
                total_new,
                self.lang,
            ));
        }
    }
}

impl eframe::App for NuframeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Handle drag-and-drop comic files
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_paths(dropped);
        }

        let tr = self.lang.tr();
        egui::CentralPanel::default().show(ui, |ui| {
            // Top bar
            ui.horizontal(|ui| {
                if let Some(tex) = &self.app_icon_texture {
                    ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                        tex.id(),
                        egui::vec2(26.0, 26.0),
                    )));
                }
                ui.heading(tr.app_title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(secondary_icon_button(
                            self.icons.as_ref().map(|i| &i.about),
                            tr.btn_about,
                            ui,
                            true,
                        ))
                        .clicked()
                    {
                        self.show_about = true;
                    }
                    if ui
                        .add(secondary_icon_button(
                            self.icons.as_ref().map(|i| &i.settings),
                            tr.btn_settings,
                            ui,
                            true,
                        ))
                        .clicked()
                    {
                        self.settings_width = self.max_width.clone();
                        self.settings_height = self.max_height.clone();
                        self.settings_lang = self.lang;
                        self.settings_theme = self.theme;
                        self.settings_status = None;
                        self.show_settings = true;
                    }
                });
            });
            ui.separator();

            // Queue actions
            ui.horizontal(|ui| {
                if ui
                    .add(primary_icon_button(
                        self.icons.as_ref().map(|i| &i.add_files),
                        tr.btn_add_comics,
                        ui,
                        true,
                    ))
                    .on_hover_text(tr.tooltip_add_comics)
                    .clicked()
                {
                    if let Some(files) = rfd::FileDialog::new()
                        .add_filter("Comic Archives", &["cbz", "cbr"])
                        .pick_files()
                    {
                        self.add_paths(files);
                    }
                }
                if ui
                    .add(secondary_icon_button(
                        self.icons.as_ref().map(|i| &i.folder),
                        tr.btn_output_folder,
                        ui,
                        true,
                    ))
                    .on_hover_text(tr.tooltip_output_folder)
                    .clicked()
                {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.output_dir = Some(folder);
                    }
                }
                if ui
                    .add(secondary_icon_button(
                        self.icons.as_ref().map(|i| &i.clear),
                        tr.btn_clear,
                        ui,
                        !self.queue.is_empty(),
                    ))
                    .clicked()
                {
                    self.queue.clear();
                }
            });

            // Scrollable queue
            egui::ScrollArea::vertical()
                .max_height(110.0)
                .show(ui, |ui| {
                    if self.queue.is_empty() {
                        ui.label(tr.drop_prompt);
                    } else {
                        for p in &self.queue {
                            ui.label(p.display().to_string());
                        }
                    }
                });
            ui.separator();

            // Selectable output format directly above the quality slider
            ui.horizontal(|ui| {
                draw_icon(ui, self.icons.as_ref().map(|i| &i.sliders), 15.0);
                ui.label(tr.label_image_format)
                    .on_hover_text(tr.tooltip_image_format);
                for fmt in OutputFormat::ALL {
                    ui.selectable_value(&mut self.format, fmt, fmt.label());
                }
            });
            if self.format != OutputFormat::Png {
                ui.horizontal(|ui| {
                    ui.label(tr.label_quality).on_hover_text(tr.tooltip_quality);
                    let enabled = !(self.format == OutputFormat::Webp && self.lossless);
                    ui.add_enabled(
                        enabled,
                        egui::Slider::new(&mut self.quality, 10.0..=100.0).step_by(1.0),
                    );
                    if self.format == OutputFormat::Webp {
                        ui.checkbox(&mut self.lossless, tr.chk_lossless);
                    }
                });
            }

            // Output archive format & resize limits
            ui.horizontal(|ui| {
                ui.label(tr.label_archive_format)
                    .on_hover_text(tr.tooltip_archive_format);
                for af in ArchiveFormat::ALL {
                    ui.selectable_value(&mut self.archive_format, af, af.label());
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr.label_max_dimensions);
                ui.add(egui::TextEdit::singleline(&mut self.max_width).desired_width(60.0));
                ui.label("×");
                ui.add(egui::TextEdit::singleline(&mut self.max_height).desired_width(60.0));
                ui.label("px");
            });
            if let Err(err) = validate_dimensions(&self.max_width, &self.max_height) {
                ui.colored_label(
                    console::log_line_color(console::LogKind::Error, self.theme.is_dark()),
                    err,
                );
            }

            ui.checkbox(&mut self.remove_os_junk, tr.chk_remove_os_junk)
                .on_hover_text(tr.tooltip_os_junk);
            ui.checkbox(&mut self.flatten_to_root, tr.chk_flatten_root)
                .on_hover_text(tr.tooltip_flatten);
            ui.checkbox(&mut self.grayscale, tr.chk_grayscale)
                .on_hover_text(tr.tooltip_grayscale);
            ui.separator();

            let valid = validate_dimensions(&self.max_width, &self.max_height).is_ok()
                && !self.queue.is_empty();
            ui.horizontal(|ui| {
                if ui
                    .add(secondary_icon_button(
                        self.icons.as_ref().map(|i| &i.preview),
                        tr.btn_preview,
                        ui,
                        valid,
                    ))
                    .on_hover_text(tr.tooltip_preview)
                    .clicked()
                {
                    self.run_batch(true);
                }
                if ui
                    .add(primary_icon_button(
                        self.icons.as_ref().map(|i| &i.compress),
                        tr.btn_convert,
                        ui,
                        valid,
                    ))
                    .on_hover_text(tr.tooltip_convert)
                    .clicked()
                {
                    self.run_batch(false);
                }
            });

            // Copyable console
            ui.add_space(6.0);
            ui.label(tr.heading_console)
                .on_hover_text(tr.tooltip_console);
            let mut log_text = self
                .log_lines
                .iter()
                .map(|l| l.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut log_text)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .interactive(true),
                    );
                });
        });

        self.show_settings_dialog(&ctx);
        self.show_about_dialog(&ctx);
    }
}

pub fn run() -> eframe::Result<()> {
    let viewport = egui::ViewportBuilder::default()
        .with_app_id("io.github.rustednewfie.nuframe-comic-optimizer")
        .with_title("Nuframe - CBR/CBZ Comic Optimizer")
        .with_inner_size([840.0, 660.0])
        .with_min_inner_size([640.0, 520.0])
        .with_icon(load_window_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Nuframe",
        options,
        Box::new(|cc| Ok(Box::new(NuframeApp::new(cc)))),
    )
}
