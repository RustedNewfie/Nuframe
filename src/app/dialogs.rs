use crate::{
    app::{
        console::{log_line_color, LogKind},
        flags::paint_flag_icon,
        theme::{draw_icon, eink_visuals, primary_icon_button},
        NuframeApp,
    },
    i18n, types,
};
use eframe::egui;

pub fn made_with_layout_job(
    label: &str,
    font: egui::FontId,
    text_color: egui::Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let heart_color = egui::Color32::from_rgb(220, 38, 38); // #DC2626 matching Nuflow/Nufolio
    let marker = if label.contains('♥') {
        Some('♥')
    } else if label.contains('❤') {
        Some('❤')
    } else {
        None
    };
    if let Some(ch) = marker {
        if let Some((before, after)) = label.split_once(ch) {
            job.append(
                before,
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: text_color,
                    ..Default::default()
                },
            );
            job.append(
                &ch.to_string(),
                0.0,
                egui::TextFormat {
                    font_id: font.clone(),
                    color: heart_color,
                    ..Default::default()
                },
            );
            job.append(
                after,
                0.0,
                egui::TextFormat {
                    font_id: font,
                    color: text_color,
                    ..Default::default()
                },
            );
            return job;
        }
    }
    job.append(
        label,
        0.0,
        egui::TextFormat {
            font_id: font,
            color: text_color,
            ..Default::default()
        },
    );
    job
}

impl NuframeApp {
    pub fn show_about_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let tr = self.lang.tr();
        let mut open = self.show_about;
        let mut close_clicked = false;
        let escape_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new(tr.btn_about)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(320.0);
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.app_icon_texture {
                        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
                            tex.id(),
                            egui::vec2(36.0, 36.0),
                        )));
                    }
                    ui.heading(tr.app_title);
                });
                ui.label(format!(
                    "{} {}",
                    tr.label_version,
                    env!("CARGO_PKG_VERSION")
                ));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(tr.label_website);
                    ui.hyperlink_to("RustedNewfie.github.io", "https://RustedNewfie.github.io");
                });
                ui.horizontal(|ui| {
                    ui.label(tr.label_email);
                    ui.hyperlink_to("RustedNewfie@iCloud.com", "mailto:RustedNewfie@iCloud.com");
                });
                ui.horizontal(|ui| {
                    ui.small(tr.label_icons_credit);
                    ui.hyperlink_to("Lucide Icons (ISC)", "https://lucide.dev");
                });
                ui.horizontal(|ui| {
                    ui.small("Companion apps:");
                    ui.hyperlink_to("Nuflow", "https://github.com/RustedNewfie/Nuflow");
                    ui.small("·");
                    ui.hyperlink_to("Nufolio", "https://github.com/RustedNewfie/Nufolio");
                });
                ui.add_space(4.0);
                let body_font = ui
                    .style()
                    .text_styles
                    .get(&egui::TextStyle::Body)
                    .cloned()
                    .unwrap_or_else(|| egui::FontId::new(13.0, egui::FontFamily::Proportional));
                ui.label(made_with_layout_job(
                    tr.label_made_with,
                    body_font,
                    ui.visuals().text_color(),
                ));
                ui.add_space(8.0);
                if ui.button(tr.btn_close).clicked() {
                    close_clicked = true;
                }
            });
        self.show_about = open && !close_clicked && !escape_pressed;
    }

    pub fn show_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let tr = self.lang.tr();
        let mut open = self.show_settings;
        let mut close_clicked = false;
        let popup_open = ctx.memory(|m| m.any_popup_open());
        let escape_pressed = !popup_open && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new(tr.btn_settings)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.horizontal(|ui| {
                    draw_icon(ui, self.icons.as_ref().map(|i| &i.image_resizer), 17.0);
                    ui.heading(tr.label_max_dimensions);
                });
                ui.horizontal(|ui| {
                    let w_label = ui
                        .label("W")
                        .on_hover_text(format!("{} (W)", tr.label_max_dimensions))
                        .id;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_width).desired_width(65.0),
                    )
                    .labelled_by(w_label)
                    .on_hover_text(format!("{} (W)", tr.label_max_dimensions));
                    ui.label("×");
                    let h_label = ui
                        .label("H")
                        .on_hover_text(format!("{} (H)", tr.label_max_dimensions))
                        .id;
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings_height).desired_width(65.0),
                    )
                    .labelled_by(h_label)
                    .on_hover_text(format!("{} (H)", tr.label_max_dimensions));
                    ui.label("px");
                });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    draw_icon(ui, self.icons.as_ref().map(|i| &i.translate), 17.0);
                    ui.heading(tr.settings_lang_heading);
                });
                ui.label(tr.settings_lang_desc);
                ui.horizontal(|ui| {
                    let lang_label = ui.label(tr.label_app_language).id;
                    paint_flag_icon(ui, self.settings_lang);
                    egui::ComboBox::from_id_salt("nuframe_lang_combo")
                        .width(210.0)
                        .height(260.0)
                        .selected_text(self.settings_lang.native_name())
                        .show_ui(ui, |ui| {
                            for candidate in i18n::Language::ALL {
                                let selected = self.settings_lang == candidate;
                                let row = ui.horizontal(|ui| {
                                    paint_flag_icon(ui, candidate);
                                    ui.selectable_label(selected, candidate.native_name())
                                        .clicked()
                                });
                                let row_clicked = row.inner
                                    || ui
                                        .interact(
                                            row.response.rect,
                                            ui.id().with(("lang_row", candidate.code())),
                                            egui::Sense::click(),
                                        )
                                        .clicked();
                                if row_clicked {
                                    self.settings_lang = candidate;
                                    self.settings_status = None;
                                }
                            }
                        })
                        .response
                        .labelled_by(lang_label);
                });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    draw_icon(ui, self.icons.as_ref().map(|i| &i.layout), 17.0);
                    ui.heading(self.lang.appearance_heading());
                });
                ui.label(self.lang.appearance_desc());
                ui.horizontal(|ui| {
                    for candidate in types::AppTheme::ALL {
                        if ui
                            .selectable_label(
                                self.settings_theme == candidate,
                                candidate.label(self.lang),
                            )
                            .clicked()
                        {
                            self.settings_theme = candidate;
                            self.settings_status = None;
                        }
                    }
                });
                ui.add_space(6.0);
                let live_check =
                    types::validate_dimensions(&self.settings_width, &self.settings_height);
                if let Err(err) = &live_check {
                    ui.colored_label(
                        log_line_color(LogKind::Error, self.theme.is_dark()),
                        err.localized(self.lang),
                    );
                } else if let Some((ok, msg)) = &self.settings_status {
                    let kind = if *ok {
                        LogKind::Success
                    } else {
                        LogKind::Error
                    };
                    ui.colored_label(log_line_color(kind, self.theme.is_dark()), msg);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            live_check.is_ok(),
                            primary_icon_button(
                                None,
                                tr.btn_save_default,
                                ui,
                                live_check.is_ok(),
                            ),
                        )
                        .clicked()
                    {
                        let width = self.settings_width.clone();
                        let height = self.settings_height.clone();
                        let lang = self.settings_lang;
                        let theme = self.settings_theme;
                        let save_result = types::resolve_settings_path()
                            .ok_or_else(|| {
                                crate::error::NuframeError::SettingsLocationUnknown.into()
                            })
                            .and_then(|path| {
                                self.save_and_commit_settings(&path, &width, &height, lang, theme)
                            });
                        match save_result {
                            Ok(()) => {
                                ctx.set_visuals(eink_visuals(self.theme));
                                self.sync_menu_language();
                                self.settings_status =
                                    Some((true, self.lang.status_settings_saved().into()));
                            }
                            Err(err) => {
                                self.settings_status = Some((
                                    false,
                                    format!(
                                        "{}: {}",
                                        self.lang.status_settings_save_failed(),
                                        crate::error::localize_error(&err, self.lang)
                                    ),
                                ));
                            }
                        }
                    }
                    if ui.button(tr.btn_reset_defaults).clicked() {
                        self.settings_width = types::DEFAULT_MAX_WIDTH.to_string();
                        self.settings_height = types::DEFAULT_MAX_HEIGHT.to_string();
                        self.settings_lang = types::Prefs::default().language;
                        self.settings_theme = types::AppTheme::Light;
                        self.settings_status = None;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr.btn_close).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        self.show_settings = open && !close_clicked && !escape_pressed;
    }
}
