use crate::i18n::Language;
use eframe::egui;

/// Renders a compact monochrome-bordered language code badge matching Nuflow's language selector.
pub fn paint_flag_icon(ui: &mut egui::Ui, lang: Language) {
    let label = egui::RichText::new(lang.code().to_ascii_uppercase())
        .monospace()
        .size(10.0);
    egui::Frame::NONE
        .stroke(egui::Stroke::new(1.0_f32, ui.visuals().text_color()))
        .inner_margin(egui::Margin::symmetric(3, 1))
        .show(ui, |ui| {
            ui.label(label);
        });
}
