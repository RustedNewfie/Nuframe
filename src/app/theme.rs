use crate::types::AppTheme;
use eframe::egui;
use std::sync::Arc;

pub struct AppIcons {
    pub book: egui::TextureHandle,
    pub settings: egui::TextureHandle,
    pub about: egui::TextureHandle,
    pub add_files: egui::TextureHandle,
    pub clear: egui::TextureHandle,
    pub image_resizer: egui::TextureHandle,
    pub layout: egui::TextureHandle,
    pub folder: egui::TextureHandle,
    pub preview: egui::TextureHandle,
    pub compress: egui::TextureHandle,
    pub translate: egui::TextureHandle,
    pub sliders: egui::TextureHandle,
    pub sparkles: egui::TextureHandle,
}

fn load_icon_texture(ctx: &egui::Context, name: &str, png_bytes: &[u8]) -> egui::TextureHandle {
    let decoded = image::load_from_memory(png_bytes)
        .expect("bundled Lucide PNG icon must decode")
        .to_rgba8();
    let size = [decoded.width() as usize, decoded.height() as usize];
    let img = egui::ColorImage::from_rgba_unmultiplied(size, decoded.as_raw());
    ctx.load_texture(format!("lucide_{name}"), img, egui::TextureOptions::LINEAR)
}

impl AppIcons {
    pub fn load(ctx: &egui::Context) -> Self {
        Self {
            book: load_icon_texture(ctx, "book", include_bytes!("../../assets/icons/book.png")),
            settings: load_icon_texture(
                ctx,
                "settings",
                include_bytes!("../../assets/icons/settings.png"),
            ),
            about: load_icon_texture(ctx, "about", include_bytes!("../../assets/icons/about.png")),
            add_files: load_icon_texture(
                ctx,
                "add_files",
                include_bytes!("../../assets/icons/add_files.png"),
            ),
            clear: load_icon_texture(ctx, "clear", include_bytes!("../../assets/icons/clear.png")),
            image_resizer: load_icon_texture(
                ctx,
                "image_resizer",
                include_bytes!("../../assets/icons/image_resizer.png"),
            ),
            layout: load_icon_texture(
                ctx,
                "layout",
                include_bytes!("../../assets/icons/layout.png"),
            ),
            folder: load_icon_texture(
                ctx,
                "folder",
                include_bytes!("../../assets/icons/folder.png"),
            ),
            preview: load_icon_texture(
                ctx,
                "preview",
                include_bytes!("../../assets/icons/preview.png"),
            ),
            compress: load_icon_texture(
                ctx,
                "compress",
                include_bytes!("../../assets/icons/compress.png"),
            ),
            translate: load_icon_texture(
                ctx,
                "translate",
                include_bytes!("../../assets/icons/translate.png"),
            ),
            sliders: load_icon_texture(
                ctx,
                "sliders",
                include_bytes!("../../assets/icons/sliders.png"),
            ),
            sparkles: load_icon_texture(
                ctx,
                "sparkles",
                include_bytes!("../../assets/icons/sparkles.png"),
            ),
        }
    }
}

pub fn load_app_fonts(ctx: &egui::Context) {
    // Exact Nufolio font registration (same bundled Bitter Pro + DejaVu
    // files, same families/fallback order): Proportional and BitterBold
    // contain only Bitter + DejaVu, and DejaVu leads Monospace. No
    // text-style size overrides, matching Nufolio (egui defaults).
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "eink_bitter_regular".into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/BitterPro-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "eink_bitter_bold".into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/BitterPro-Bold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "unicode".into(),
        Arc::new(egui::FontData::from_static(include_bytes!(
            "../../assets/DejaVuSans.ttf"
        ))),
    );
    let prop = fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default();
    prop.clear();
    prop.push("eink_bitter_regular".into());
    prop.push("unicode".into());
    let bold = fonts
        .families
        .entry(egui::FontFamily::Name("BitterBold".into()))
        .or_default();
    bold.clear();
    bold.push("eink_bitter_bold".into());
    bold.push("unicode".into());
    let mono = fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default();
    mono.insert(0, "unicode".into());
    ctx.set_fonts(fonts);
}

pub fn load_window_icon() -> Arc<egui::IconData> {
    let decoded = image::load_from_memory(include_bytes!("../../assets/icon.png"))
        .expect("bundled icon.png must decode")
        .to_rgba8();
    let (width, height) = decoded.dimensions();
    Arc::new(egui::IconData {
        rgba: decoded.into_raw(),
        width,
        height,
    })
}

pub fn icon_texture_from_data(ctx: &egui::Context, icon: &egui::IconData) -> egui::TextureHandle {
    let size = [icon.width as usize, icon.height as usize];
    let img = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
    ctx.load_texture("nuframe_app_icon", img, egui::TextureOptions::LINEAR)
}

pub fn load_app_icon_texture(ctx: &egui::Context) -> egui::TextureHandle {
    let icon = load_window_icon();
    icon_texture_from_data(ctx, &icon)
}

pub fn icon_widget(
    tex: Option<&egui::TextureHandle>,
    size: f32,
    tint: egui::Color32,
) -> Option<egui::Image<'static>> {
    tex.map(|handle| {
        let sized = egui::load::SizedTexture::new(handle.id(), egui::vec2(size, size));
        egui::Image::from_texture(sized)
            .fit_to_exact_size(egui::vec2(size, size))
            .tint(tint)
    })
}

pub fn draw_icon(ui: &mut egui::Ui, tex: Option<&egui::TextureHandle>, size: f32) {
    if let Some(img) = icon_widget(tex, size, ui.visuals().text_color()) {
        ui.add(img);
    }
}

/// Disabled-button foreground/background pairs, both themes (NR-16 contrast test).
pub fn disabled_button_colors(is_dark: bool) -> [(egui::Color32, egui::Color32); 2] {
    if is_dark {
        [
            (egui::Color32::from_gray(140), egui::Color32::BLACK),
            (egui::Color32::from_gray(140), egui::Color32::from_gray(30)),
        ]
    } else {
        [
            (egui::Color32::from_gray(110), egui::Color32::WHITE),
            (egui::Color32::from_gray(100), egui::Color32::from_gray(230)),
        ]
    }
}

pub fn secondary_icon_button(
    tex: Option<&egui::TextureHandle>,
    label: &str,
    ui: &egui::Ui,
    enabled: bool,
) -> egui::Button<'static> {
    let is_dark = ui.visuals().dark_mode;
    let bg = if is_dark {
        egui::Color32::BLACK
    } else {
        egui::Color32::WHITE
    };
    let fg = if !enabled {
        // Disabled text still meets WCAG AA 4.5:1 (NR-16).
        if is_dark {
            egui::Color32::from_gray(140)
        } else {
            egui::Color32::from_gray(110)
        }
    } else if is_dark {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    let border = if !enabled {
        if is_dark {
            egui::Color32::from_gray(140)
        } else {
            egui::Color32::from_gray(110)
        }
    } else {
        fg
    };
    let text = egui::RichText::new(label).color(fg).size(12.0);
    egui::Button::opt_image_and_text(icon_widget(tex, 14.0, fg), Some(text.into()))
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .corner_radius(egui::CornerRadius::ZERO)
}

pub fn primary_icon_button(
    tex: Option<&egui::TextureHandle>,
    label: &str,
    ui: &egui::Ui,
    enabled: bool,
) -> egui::Button<'static> {
    let is_dark = ui.visuals().dark_mode;
    let (fill, fg) = if !enabled {
        (
            if is_dark {
                egui::Color32::from_gray(30)
            } else {
                egui::Color32::from_gray(230)
            },
            if is_dark {
                egui::Color32::from_gray(140)
            } else {
                egui::Color32::from_gray(100)
            },
        )
    } else if is_dark {
        (egui::Color32::WHITE, egui::Color32::BLACK)
    } else {
        (egui::Color32::BLACK, egui::Color32::WHITE)
    };
    let border = if is_dark {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    let text = egui::RichText::new(label)
        .color(fg)
        .family(egui::FontFamily::Name("BitterBold".into()))
        .size(12.0);
    egui::Button::opt_image_and_text(icon_widget(tex, 14.0, fg), Some(text.into()))
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .corner_radius(egui::CornerRadius::ZERO)
}

/// Exact Nuflow E-Ink card frame (About GitHub-star section).
pub fn eink_card_frame(ui: &egui::Ui) -> egui::Frame {
    let ink = ui.visuals().widgets.noninteractive.fg_stroke.color;
    let bg = ui.visuals().panel_fill;
    egui::Frame::NONE
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, ink))
        .inner_margin(egui::Margin::same(10))
}

/// Outer E-Ink panel card frame for main workspace cards (Queue, Console, Options).
pub fn eink_panel_card_frame(ui: &egui::Ui) -> egui::Frame {
    let ink = ui.visuals().widgets.noninteractive.fg_stroke.color;
    let bg = ui.visuals().panel_fill;
    egui::Frame::NONE
        .fill(bg)
        .stroke(egui::Stroke::new(1.0_f32, ink))
        .inner_margin(egui::Margin::same(16))
}

/// WCAG AA (>= 4.5:1) muted secondary text color for captions and metadata.
pub fn muted_text_color(is_dark: bool) -> egui::Color32 {
    if is_dark {
        egui::Color32::from_gray(168)
    } else {
        egui::Color32::from_gray(96)
    }
}

/// Subtle hairline divider color inside cards and tables.
pub fn divider_color(is_dark: bool) -> egui::Color32 {
    if is_dark {
        egui::Color32::from_gray(72)
    } else {
        egui::Color32::from_gray(208)
    }
}

/// Draw a subtle 1px horizontal divider spanning the available card width.
pub fn paint_hairline_divider(ui: &mut egui::Ui, is_dark: bool) {
    let width = ui.available_width().max(0.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let y = rect.center().y;
        ui.painter().line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            egui::Stroke::new(1.0_f32, divider_color(is_dark)),
        );
    }
}

/// Bordered segmented option button matching the web preview's format grids.
/// Selected = inverted solid ink fill with paper bold text; unselected = paper fill with 1px ink border.
pub fn option_segment_button(
    label: &str,
    selected: bool,
    ui: &egui::Ui,
    enabled: bool,
) -> egui::Button<'static> {
    let is_dark = ui.visuals().dark_mode;
    let [(dis_sec_fg, dis_sec_bg), (dis_pri_fg, dis_pri_bg)] = disabled_button_colors(is_dark);
    let (fill, fg, border) = if !enabled {
        if selected {
            (dis_pri_bg, dis_pri_fg, dis_pri_fg)
        } else {
            (dis_sec_bg, dis_sec_fg, dis_sec_fg)
        }
    } else if selected {
        if is_dark {
            (
                egui::Color32::WHITE,
                egui::Color32::BLACK,
                egui::Color32::WHITE,
            )
        } else {
            (
                egui::Color32::BLACK,
                egui::Color32::WHITE,
                egui::Color32::BLACK,
            )
        }
    } else if is_dark {
        (
            egui::Color32::BLACK,
            egui::Color32::WHITE,
            egui::Color32::WHITE,
        )
    } else {
        (
            egui::Color32::WHITE,
            egui::Color32::BLACK,
            egui::Color32::BLACK,
        )
    };
    let text = egui::RichText::new(label)
        .color(fg)
        .family(egui::FontFamily::Name("BitterBold".into()))
        .size(12.0);
    egui::Button::new(text)
        .fill(fill)
        .stroke(egui::Stroke::new(1.0_f32, border))
        .corner_radius(egui::CornerRadius::ZERO)
}

/// Paint a crisp rectangular dashed outline along all four sides of `rect`.
pub fn paint_dashed_rect(
    painter: &egui::Painter,
    rect: egui::Rect,
    stroke: egui::Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let step = (dash_len + gap_len).max(1.0);
    let draw_horiz = |y: f32| {
        let mut x = rect.left();
        while x < rect.right() {
            let x_end = (x + dash_len).min(rect.right());
            painter.line_segment([egui::pos2(x, y), egui::pos2(x_end, y)], stroke);
            x += step;
        }
    };
    let draw_vert = |x: f32| {
        let mut y = rect.top();
        while y < rect.bottom() {
            let y_end = (y + dash_len).min(rect.bottom());
            painter.line_segment([egui::pos2(x, y), egui::pos2(x, y_end)], stroke);
            y += step;
        }
    };
    draw_horiz(rect.top());
    draw_horiz(rect.bottom());
    draw_vert(rect.left());
    draw_vert(rect.right());
}

/// Quantize a single 8-bit luminance sample to the 4 exact E-Ink gray levels
/// matching `crate::imaging::apply_eink_grayscale` (0, 85, 170, 255).
pub fn quantize_ramp_sample(lum: u8) -> u8 {
    ((lum as u16 * 3 + 127) / 255) as u8 * 85
}

/// Paint a live 22px E-Ink grayscale ramp preview bar (smooth 256-level gradient
/// or exact 4 quantized levels matching `apply_eink_grayscale`).
pub fn paint_grayscale_preview_bar(ui: &mut egui::Ui, is_grayscale: bool, is_dark: bool) {
    let width = ui.available_width().max(64.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 22.0), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    if is_grayscale {
        // Exact thresholds for ((y * 3 + 127) / 255) * 85 over 0..=255.
        let bands: [(f32, f32, u8); 4] = [
            (0.0, 43.0 / 256.0, 0),
            (43.0 / 256.0, 128.0 / 256.0, 85),
            (128.0 / 256.0, 213.0 / 256.0, 170),
            (213.0 / 256.0, 1.0, 255),
        ];
        for (start, end, val) in bands {
            let band_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + rect.width() * start, rect.top()),
                egui::pos2(rect.left() + rect.width() * end, rect.bottom()),
            );
            painter.rect_filled(
                band_rect,
                egui::CornerRadius::ZERO,
                egui::Color32::from_gray(val),
            );
        }
    } else {
        let steps = 128usize;
        for i in 0..steps {
            let t0 = i as f32 / steps as f32;
            let t1 = (i + 1) as f32 / steps as f32;
            let lum = ((i * 255) / (steps - 1)) as u8;
            let x1 = (rect.left() + rect.width() * t1 + 0.5).min(rect.right());
            let slice = egui::Rect::from_min_max(
                egui::pos2(rect.left() + rect.width() * t0, rect.top()),
                egui::pos2(x1, rect.bottom()),
            );
            painter.rect_filled(
                slice,
                egui::CornerRadius::ZERO,
                egui::Color32::from_gray(lum),
            );
        }
    }
    let border = if is_dark {
        egui::Color32::WHITE
    } else {
        egui::Color32::BLACK
    };
    painter.rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0_f32, border),
        egui::StrokeKind::Middle,
    );
}

/// Format an archive byte count concisely for the queue table (decimal MB / KB / B).
pub fn format_file_size(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.2} MB", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", bytes as f64 / 1_000.0)
    } else {
        format!("{bytes} B")
    }
}

/// Switch from single-column stacked cards to the two-column workspace layout
/// once the central panel has room for both the queue column and options sidebar.
pub fn use_two_column_layout(available_width: f32) -> bool {
    available_width >= 760.0
}

/// Exact Nuflow & Nufolio monochrome E-Ink dual-theme visuals: zero rounding, zero shadows, 1px borders.
pub fn eink_visuals(theme: AppTheme) -> egui::Visuals {
    let mut visuals = if theme.is_dark() {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (bg, ink, hover_bg, track_bg) = if theme.is_dark() {
        (
            egui::Color32::BLACK,
            egui::Color32::WHITE,
            egui::Color32::from_gray(38),
            egui::Color32::from_gray(72),
        )
    } else {
        (
            egui::Color32::WHITE,
            egui::Color32::BLACK,
            egui::Color32::from_gray(232),
            egui::Color32::from_gray(216),
        )
    };
    visuals.dark_mode = theme.is_dark();
    visuals.panel_fill = bg;
    visuals.window_fill = bg;
    visuals.window_stroke = egui::Stroke::new(1.5_f32, ink);
    visuals.window_corner_radius = egui::CornerRadius::ZERO;
    visuals.window_shadow = egui::Shadow::NONE;
    visuals.popup_shadow = egui::Shadow::NONE;
    visuals.widgets.noninteractive.bg_fill = bg;
    visuals.widgets.noninteractive.weak_bg_fill = bg;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.inactive.bg_fill = track_bg;
    visuals.widgets.inactive.weak_bg_fill = bg;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.hovered.bg_fill = hover_bg;
    visuals.widgets.hovered.weak_bg_fill = hover_bg;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(2.0_f32, ink);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5_f32, ink);
    visuals.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.active.bg_fill = hover_bg;
    visuals.widgets.active.weak_bg_fill = hover_bg;
    visuals.widgets.active.bg_stroke = egui::Stroke::new(2.0_f32, ink);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.5_f32, ink);
    visuals.widgets.active.corner_radius = egui::CornerRadius::ZERO;
    // Window title bars use the `open` widget state; without this they
    // fall back to egui's default gray instead of the E-Ink background
    // (matches Nuflow/Nufolio).
    visuals.widgets.open.bg_fill = bg;
    visuals.widgets.open.weak_bg_fill = bg;
    visuals.widgets.open.bg_stroke = egui::Stroke::new(1.5_f32, ink);
    visuals.widgets.open.fg_stroke = egui::Stroke::new(1.0_f32, ink);
    visuals.widgets.open.corner_radius = egui::CornerRadius::ZERO;
    visuals.widgets.open.expansion = 0.0;

    visuals.selection.bg_fill = ink;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, bg);
    visuals.extreme_bg_color = bg;
    visuals.faint_bg_color = bg;
    visuals
}
