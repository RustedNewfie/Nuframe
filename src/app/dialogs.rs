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
        egui::Window::new(tr.about_title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(ctx, |ui| {
                // 560pt, consistent across the companion apps, so the
                // longest About heading/title fits on one line.
                ui.set_min_width(560.0);
                ui.set_max_width(560.0);
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.app_icon_texture {
                        ui.add(
                            egui::Image::from_texture(egui::load::SizedTexture::new(
                                tex.id(),
                                egui::vec2(40.0, 40.0),
                            ))
                            .fit_to_exact_size(egui::vec2(40.0, 40.0)),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.heading(tr.app_title);
                        ui.small(format!(
                            "{} {} (MIT License)",
                            tr.label_version,
                            env!("CARGO_PKG_VERSION")
                        ));
                    });
                });
                ui.add_space(4.0);
                ui.label(tr.about_desc);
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
                    ui.label(tr.label_icons_credit);
                    ui.hyperlink_to("Lucide Icons (ISC)", "https://lucide.dev");
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.label_companion_apps());
                    ui.hyperlink_to("Nuflow", "https://github.com/RustedNewfie/Nuflow");
                    ui.label("·");
                    ui.hyperlink_to("Nufolio", "https://github.com/RustedNewfie/Nufolio");
                });
                ui.add_space(6.0);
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
                ui.separator();
                ui.label(tr.about_star_text);
                ui.add_space(4.0);
                if ui.button(format!("★ {}", tr.btn_star_github)).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(
                        "https://github.com/RustedNewfie/Nuframe",
                    ));
                }
                ui.add_space(8.0);
                if let Some(msg) = &self.modal_drop_notice {
                    ui.colored_label(log_line_color(LogKind::Warning, self.theme.is_dark()), msg);
                    ui.add_space(4.0);
                }
                if ui.button(tr.btn_close).clicked() {
                    close_clicked = true;
                }
            });
        self.show_about = open && !close_clicked && !escape_pressed;
        if !self.show_about && !self.show_settings {
            self.modal_drop_notice = None;
        }
    }

    pub fn show_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let tr = self.lang.tr();
        let mut open = self.show_settings;
        let mut close_clicked = false;
        // `Memory::any_popup_open` is crate-private in egui 0.38 (E0624);
        // `Popup::is_any_open` is the public equivalent.
        let popup_open = egui::Popup::is_any_open(ctx);
        // Only the top-most dialog consumes Escape when About is open over Settings.
        let escape_pressed =
            !self.show_about && !popup_open && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        egui::Window::new(tr.btn_settings)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.add_enabled_ui(!self.show_about, |ui| {
                    ui.set_min_width(360.0);
                    ui.horizontal(|ui| {
                        draw_icon(ui, self.icons.as_ref().map(|i| &i.image_resizer), 17.0);
                        ui.heading(tr.label_max_dimensions);
                    });
                    let live_check =
                        types::validate_dimensions(&self.settings_width, &self.settings_height);
                    let (w_invalid, h_invalid) = dimension_error_flags(&live_check);
                    dimension_inputs_row(
                        ui,
                        &mut self.settings_width,
                        &mut self.settings_height,
                        tr.label_max_dimensions,
                        65.0,
                        w_invalid,
                        h_invalid,
                        self.theme.is_dark(),
                    );
                    if live_check.is_ok() {
                        ui.small(format!(
                            "{}–{} × {}–{} px",
                            types::MIN_WIDTH,
                            types::MAX_WIDTH,
                            types::MIN_HEIGHT,
                            types::MAX_HEIGHT
                        ));
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.horizontal(|ui| {
                        draw_icon(ui, self.icons.as_ref().map(|i| &i.translate), 17.0);
                        ui.heading(tr.settings_lang_heading);
                    });
                    ui.label(tr.settings_lang_desc);
                    ui.horizontal(|ui| {
                        let filter_lbl = ui.small(self.lang.label_lang_filter()).id;
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings_lang_filter)
                                .desired_width(110.0),
                        )
                        .labelled_by(filter_lbl)
                        .on_hover_text(self.lang.label_lang_filter());
                    });
                    ui.horizontal(|ui| {
                        let lang_label = ui.label(tr.label_app_language).id;
                        paint_flag_icon(ui, self.settings_lang);
                        egui::ComboBox::from_id_salt("nuframe_lang_combo")
                            .width(210.0)
                            .height(260.0)
                            .selected_text(self.settings_lang.native_name())
                            .show_ui(ui, |ui| {
                                // Rows must fill the popup width; otherwise
                                // the scroll area sizes to the widest label
                                // and its scrollbar floats inside the popup.
                                let row_width = ui.available_width();
                                ui.set_min_width(row_width);
                                ui.with_layout(
                                    egui::Layout::top_down_justified(egui::Align::LEFT),
                                    |ui| {
                                        let mut shown = 0usize;
                                        for candidate in i18n::Language::ALL {
                                            if !language_matches_filter(
                                                candidate,
                                                &self.settings_lang_filter,
                                            ) {
                                                continue;
                                            }
                                            shown += 1;
                                            let selected = self.settings_lang == candidate;
                                            let mut job = egui::text::LayoutJob::default();
                                            let fg = if selected {
                                                ui.visuals().selection.stroke.color
                                            } else {
                                                ui.visuals().text_color()
                                            };
                                            job.append(
                                                &format!(
                                                    "[{}] ",
                                                    candidate.code().to_ascii_uppercase()
                                                ),
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: egui::FontId::new(
                                                        10.0,
                                                        egui::FontFamily::Monospace,
                                                    ),
                                                    color: fg,
                                                    ..Default::default()
                                                },
                                            );
                                            job.append(
                                                candidate.native_name(),
                                                0.0,
                                                egui::TextFormat {
                                                    font_id: egui::FontId::new(
                                                        12.5,
                                                        egui::FontFamily::Proportional,
                                                    ),
                                                    color: fg,
                                                    ..Default::default()
                                                },
                                            );
                                            // Single selectable row avoids duplicate AccessKit/click nodes.
                                            if ui
                                                .add_sized(
                                                    [row_width, ui.spacing().interact_size.y],
                                                    egui::Button::selectable(selected, job),
                                                )
                                                .clicked()
                                            {
                                                self.settings_lang = candidate;
                                                self.settings_status = None;
                                            }
                                        }
                                        if shown == 0 {
                                            ui.small("—");
                                        }
                                    },
                                );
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
                    if let Some(msg) = &self.modal_drop_notice {
                        ui.colored_label(
                            log_line_color(LogKind::Warning, self.theme.is_dark()),
                            msg,
                        );
                    } else if let Err(err) = &live_check {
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
                    ui.horizontal_wrapped(|ui| {
                        let save_enabled = !self.show_about && live_check.is_ok();
                        if ui
                            .add_enabled(
                                live_check.is_ok(),
                                primary_icon_button(None, tr.btn_save_default, ui, save_enabled),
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
                                    self.save_and_commit_settings(
                                        &path, &width, &height, lang, theme,
                                    )
                                });
                            match save_result {
                                Ok(()) => {
                                    ctx.set_visuals(eink_visuals(self.theme));
                                    self.sync_menu_language();
                                    self.sync_window_title(ctx);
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
                            self.settings_lang = i18n::Language::En;
                            self.settings_theme = types::AppTheme::Light;
                            self.settings_lang_filter.clear();
                            self.settings_status =
                                Some((true, i18n::Language::En.status_settings_reset().into()));
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tr.btn_close).clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                });
            });
        self.show_settings = open && !close_clicked && !escape_pressed;
        if !self.show_settings {
            self.settings_lang_filter.clear();
            if !self.show_about {
                self.modal_drop_notice = None;
            }
        }
    }
}

/// Filter languages by ISO code or native name (case-insensitive).
pub fn language_matches_filter(lang: i18n::Language, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    lang.code().to_lowercase().contains(&q) || lang.native_name().to_lowercase().contains(&q)
}

/// Determine per-field invalid flags from a dimension validation result.
pub fn dimension_error_flags(
    result: &Result<(u32, u32), crate::error::NuframeError>,
) -> (bool, bool) {
    match result {
        Ok(_) => (false, false),
        Err(
            crate::error::NuframeError::WidthNotNumber { .. }
            | crate::error::NuframeError::WidthOutOfRange { .. },
        ) => (true, false),
        Err(
            crate::error::NuframeError::HeightNotNumber { .. }
            | crate::error::NuframeError::HeightOutOfRange { .. },
        ) => (false, true),
        Err(_) => (true, true),
    }
}

/// Shared W × H dimension input row with per-field validation border highlights.
#[allow(clippy::too_many_arguments)]
pub fn dimension_inputs_row(
    ui: &mut egui::Ui,
    width: &mut String,
    height: &mut String,
    label_prefix: &str,
    field_width: f32,
    width_invalid: bool,
    height_invalid: bool,
    is_dark: bool,
) {
    let err_color = log_line_color(LogKind::Error, is_dark);
    ui.horizontal_wrapped(|ui| {
        let w_label = ui
            .label("W")
            .on_hover_text(format!("{label_prefix} (W)"))
            .id;
        ui.scope(|ui| {
            if width_invalid {
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.5_f32, err_color);
                ui.visuals_mut().widgets.hovered.bg_stroke = egui::Stroke::new(2.0_f32, err_color);
            }
            ui.add(egui::TextEdit::singleline(width).desired_width(field_width))
                .labelled_by(w_label)
                .on_hover_text(format!("{label_prefix} (W)"));
        });
        ui.label("×");
        let h_label = ui
            .label("H")
            .on_hover_text(format!("{label_prefix} (H)"))
            .id;
        ui.scope(|ui| {
            if height_invalid {
                ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::new(1.5_f32, err_color);
                ui.visuals_mut().widgets.hovered.bg_stroke = egui::Stroke::new(2.0_f32, err_color);
            }
            ui.add(egui::TextEdit::singleline(height).desired_width(field_width))
                .labelled_by(h_label)
                .on_hover_text(format!("{label_prefix} (H)"));
        });
        ui.label("px");
    });
}
