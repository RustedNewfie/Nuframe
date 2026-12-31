//! 44-language UI & tooltip localization matching RustedNewfie/Nuflow and Nufolio.

mod locales_a;
mod locales_b;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Language {
    #[default]
    En,
    Es,
    Fr,
    Pt,
    De,
    Tr,
    Pl,
    Cs,
    Sv,
    Fi,
    Nb,
    Da,
    Sk,
    Sl,
    Hr,
    It,
    Nl,
    Hu,
    Ro,
    Lt,
    Lv,
    Et,
    Is,
    Ca,
    Eu,
    Gl,
    Cy,
    Ga,
    Mt,
    Sq,
    Vi,
    Id,
    Ms,
    Fil,
    Sw,
    Uk,
    Bg,
    Sr,
    Ru,
    Be,
    Mk,
    El,
    Hy,
    Ka,
}

#[derive(Clone, Copy, Debug)]
pub struct LocaleExtras {
    pub theme_light_label: &'static str,
    pub theme_dark_label: &'static str,
    pub appearance_heading: &'static str,
    pub appearance_desc: &'static str,
    pub btn_cancel: &'static str,
    pub menu_file: &'static str,
    pub menu_edit: &'static str,
    pub status_settings_saved: &'static str,
    pub status_settings_save_failed: &'static str,
    pub batch_cancelled: &'static str,
    pub batch_worker_stopped: &'static str,
    pub batch_drop_ignored: &'static str,
    pub batch_unsupported_drop: &'static str,
    pub summary_mid: &'static str,
    pub summary_tail: &'static str,
    pub err_width_number: &'static str,
    pub err_height_number: &'static str,
    pub err_width_range: &'static str,
    pub err_height_range: &'static str,
    pub err_archive_empty: &'static str,
    pub err_no_pages: &'static str,
    pub err_unsafe_path: &'static str,
    pub err_symlink: &'static str,
    pub err_duplicate_entry: &'static str,
    pub err_entry_too_large: &'static str,
    pub err_archive_too_large: &'static str,
    pub err_too_many_entries: &'static str,
    pub err_rar_failed: &'static str,
    pub err_rar_timeout: &'static str,
    pub err_page_skipped: &'static str,
    pub err_page_skipped_reason: &'static str,
    pub err_warnings_more: &'static str,
    pub err_animated_first_frame: &'static str,
    pub err_multipage_first_page: &'static str,
    pub err_icc_dropped: &'static str,
    pub err_settings_location: &'static str,
    pub err_cancelled: &'static str,
    pub err_generic: &'static str,
    pub summary_saved: &'static str,
    pub label_companion_apps: &'static str,
    pub status_settings_reset: &'static str,
    pub btn_copy_log: &'static str,
    pub btn_copied: &'static str,
    pub btn_undo: &'static str,
    pub label_lossless: &'static str,
    pub batch_duplicate_drop: &'static str,
    pub batch_drop_modal_blocked: &'static str,
    pub heading_queue: &'static str,
    pub heading_options: &'static str,
    pub heading_preview_sample: &'static str,
    pub col_archive: &'static str,
    pub col_size: &'static str,
    pub col_action: &'static str,
    pub label_output: &'static str,
    pub label_output_summary: &'static str,
    pub label_dims_bounds: &'static str,
    pub label_grayscale_hint: &'static str,
    pub label_4_levels: &'static str,
    pub label_256_levels: &'static str,
    pub label_cbr_note: &'static str,
    pub caption_jpeg: &'static str,
    pub caption_webp_lossless: &'static str,
    pub caption_webp_lossy: &'static str,
    pub caption_png: &'static str,
}

impl LocaleExtras {
    pub(crate) const fn english() -> Self {
        Self {
            theme_light_label: "Paper (Light)",
            theme_dark_label: "Inverted (Dark)",
            appearance_heading: "Appearance",
            appearance_desc:
                "Choose between high-contrast monochrome E-Ink Paper (Light) and Inverted (Dark).",
            btn_cancel: "Cancel",
            menu_file: "File",
            menu_edit: "Edit",
            status_settings_saved: "Saved default settings.",
            status_settings_save_failed: "Could not save settings",
            batch_cancelled: "Batch cancelled.",
            batch_worker_stopped: "Batch worker stopped unexpectedly.",
            batch_drop_ignored: "⚠ Dropped files ignored while a batch is running.",
            batch_unsupported_drop:
                "Skipped {count} unsupported file(s). Only .cbz, .cbr, .cb7, and .cbt are accepted.",
            summary_mid: " out of ",
            summary_tail: " successfully converted - ",
            err_width_number: "Width must be a whole number ({min}–{max} px).",
            err_height_number: "Height must be a whole number ({min}–{max} px).",
            err_width_range: "Width must be between {min} and {max} px.",
            err_height_range: "Height must be between {min} and {max} px.",
            err_archive_empty: "Archive is empty: {path}",
            err_no_pages: "No convertible image pages found in archive: {path}",
            err_unsafe_path: "Unsafe archive path rejected: {name}",
            err_symlink: "Unsafe link in extracted archive rejected: {name}",
            err_duplicate_entry: "Duplicate archive entry rejected: {name}",
            err_entry_too_large: "Archive entry exceeds size limit ({limit} bytes): {name}",
            err_archive_too_large: "Archive exceeds total uncompressed size limit ({limit} bytes)",
            err_too_many_entries: "Archive has too many entries ({count} > {limit})",
            err_rar_failed: "Cannot extract RAR-based .cbr archive ({path}): install `unrar` or `bsdtar` ({detail}).",
            err_rar_timeout: "RAR extraction timed out: {path}",
            err_page_skipped: "Skipped unreadable page: {name}",
            err_page_skipped_reason: "Skipped unreadable page: {name} ({detail})",
            err_warnings_more: "…and {count} more warning(s)",
            err_animated_first_frame: "Animated image converted from first frame only: {name}",
            err_multipage_first_page: "Multi-page image converted from first page only: {name}",
            err_icc_dropped: "Embedded color profile (ICC) not preserved; treated as sRGB: {name}",
            err_settings_location: "Could not determine settings file location.",
            err_cancelled: "Conversion cancelled.",
            err_generic: "Operation failed: {detail}",
            summary_saved: "Saved",
            label_companion_apps: "Companion apps:",
            status_settings_reset: "Defaults restored. Click Save defaults to persist.",
            btn_copy_log: "Copy log",
            btn_copied: "Copied",
            btn_undo: "Undo",
            label_lossless: "Lossless",
            batch_duplicate_drop: "{count} duplicate(s) skipped.",
            batch_drop_modal_blocked: "Close the open dialog before dropping files.",
            heading_queue: "Comic queue",
            heading_options: "Optimization options",
            heading_preview_sample: "4-level E-Ink grayscale preview",
            col_archive: "Archive",
            col_size: "Size",
            col_action: "Action",
            label_output: "Output",
            label_output_summary:
                "Non-destructive output · Stored images / DEFLATE-9 text in .cbz, pure-Rust .cb7/.cbt",
            label_dims_bounds:
                "Bounds: 240–4,320 W × 320–7,680 H. Smaller images stay untouched.",
            label_grayscale_hint: "Quantizes luminance to 0, 85, 170, 255 preserving alpha.",
            label_4_levels: "4 levels",
            label_256_levels: "256 levels",
            label_cbr_note:
                "Uses system rar CLI when installed; otherwise writes ZIP (Stored pages, DEFLATE-9 text/XML) with .cbr extension.",
            caption_jpeg: "image/jpeg · alpha composited over white",
            caption_webp_lossless: "image/webp · lossless",
            caption_webp_lossy: "image/webp · lossy quality {quality}",
            caption_png: "image/png · lossless gray8/LA8/RGB8/RGBA8 encoding",
        }
    }
}

impl Language {
    pub const ALL: [Self; 44] = [
        Self::En,
        Self::Es,
        Self::Fr,
        Self::Pt,
        Self::De,
        Self::Tr,
        Self::Pl,
        Self::Cs,
        Self::Sv,
        Self::Fi,
        Self::Nb,
        Self::Da,
        Self::Sk,
        Self::Sl,
        Self::Hr,
        Self::It,
        Self::Nl,
        Self::Hu,
        Self::Ro,
        Self::Lt,
        Self::Lv,
        Self::Et,
        Self::Is,
        Self::Ca,
        Self::Eu,
        Self::Gl,
        Self::Cy,
        Self::Ga,
        Self::Mt,
        Self::Sq,
        Self::Vi,
        Self::Id,
        Self::Ms,
        Self::Fil,
        Self::Sw,
        Self::Uk,
        Self::Bg,
        Self::Sr,
        Self::Ru,
        Self::Be,
        Self::Mk,
        Self::El,
        Self::Hy,
        Self::Ka,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::Pt => "pt",
            Self::De => "de",
            Self::Tr => "tr",
            Self::Pl => "pl",
            Self::Cs => "cs",
            Self::Sv => "sv",
            Self::Fi => "fi",
            Self::Nb => "nb",
            Self::Da => "da",
            Self::Sk => "sk",
            Self::Sl => "sl",
            Self::Hr => "hr",
            Self::It => "it",
            Self::Nl => "nl",
            Self::Hu => "hu",
            Self::Ro => "ro",
            Self::Lt => "lt",
            Self::Lv => "lv",
            Self::Et => "et",
            Self::Is => "is",
            Self::Ca => "ca",
            Self::Eu => "eu",
            Self::Gl => "gl",
            Self::Cy => "cy",
            Self::Ga => "ga",
            Self::Mt => "mt",
            Self::Sq => "sq",
            Self::Vi => "vi",
            Self::Id => "id",
            Self::Ms => "ms",
            Self::Fil => "fil",
            Self::Sw => "sw",
            Self::Uk => "uk",
            Self::Bg => "bg",
            Self::Sr => "sr",
            Self::Ru => "ru",
            Self::Be => "be",
            Self::Mk => "mk",
            Self::El => "el",
            Self::Hy => "hy",
            Self::Ka => "ka",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Es => "Español",
            Self::Fr => "Français",
            Self::Pt => "Português",
            Self::De => "Deutsch",
            Self::Tr => "Türkçe",
            Self::Pl => "Polski",
            Self::Cs => "Čeština",
            Self::Sv => "Svenska",
            Self::Fi => "Suomi",
            Self::Nb => "Norsk bokmål",
            Self::Da => "Dansk",
            Self::Sk => "Slovenčina",
            Self::Sl => "Slovenščina",
            Self::Hr => "Hrvatski",
            Self::It => "Italiano",
            Self::Nl => "Nederlands",
            Self::Hu => "Magyar",
            Self::Ro => "Română",
            Self::Lt => "Lietuvių",
            Self::Lv => "Latviešu",
            Self::Et => "Eesti",
            Self::Is => "Íslenska",
            Self::Ca => "Català",
            Self::Eu => "Euskara",
            Self::Gl => "Galego",
            Self::Cy => "Cymraeg",
            Self::Ga => "Gaeilge",
            Self::Mt => "Malti",
            Self::Sq => "Shqip",
            Self::Vi => "Tiếng Việt",
            Self::Id => "Bahasa Indonesia",
            Self::Ms => "Bahasa Melayu",
            Self::Fil => "Filipino",
            Self::Sw => "Kiswahili",
            Self::Uk => "Українська",
            Self::Bg => "Български",
            Self::Sr => "Српски",
            Self::Ru => "Русский",
            Self::Be => "Беларуская",
            Self::Mk => "Македонски",
            Self::El => "Ελληνικά",
            Self::Hy => "Հայերեն",
            Self::Ka => "ქართული",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
        let primary = normalized.split('_').next().unwrap_or(&normalized);
        match primary {
            "no" | "nn" => return Some(Self::Nb),
            "tl" => return Some(Self::Fil),
            _ => {}
        }
        Self::ALL
            .into_iter()
            .find(|l| l.code() == normalized || l.code() == primary)
    }

    /// Localized error/warning templates (NR-11).
    pub fn error_templates(self) -> LocaleExtras {
        self.extras()
    }

    pub(crate) fn extras(self) -> LocaleExtras {
        if self == Self::En {
            return LocaleExtras::english();
        }
        locales_a::extras(self)
            .or_else(|| locales_b::extras(self))
            .unwrap_or_else(LocaleExtras::english)
    }

    pub fn theme_light_label(self) -> &'static str {
        self.extras().theme_light_label
    }

    pub fn theme_dark_label(self) -> &'static str {
        self.extras().theme_dark_label
    }

    pub fn appearance_heading(self) -> &'static str {
        self.extras().appearance_heading
    }

    pub fn appearance_desc(self) -> &'static str {
        self.extras().appearance_desc
    }

    pub fn btn_cancel(self) -> &'static str {
        self.extras().btn_cancel
    }

    pub fn menu_file(self) -> &'static str {
        self.extras().menu_file
    }

    pub fn menu_edit(self) -> &'static str {
        self.extras().menu_edit
    }

    pub fn status_settings_saved(self) -> &'static str {
        self.extras().status_settings_saved
    }

    pub fn status_settings_save_failed(self) -> &'static str {
        self.extras().status_settings_save_failed
    }

    pub fn batch_cancelled(self) -> &'static str {
        self.extras().batch_cancelled
    }

    pub fn batch_worker_stopped(self) -> &'static str {
        self.extras().batch_worker_stopped
    }

    pub fn batch_drop_ignored(self) -> &'static str {
        self.extras().batch_drop_ignored
    }

    pub fn batch_unsupported_drop(self) -> &'static str {
        self.extras().batch_unsupported_drop
    }

    pub fn label_companion_apps(self) -> &'static str {
        self.extras().label_companion_apps
    }

    pub fn status_settings_reset(self) -> &'static str {
        self.extras().status_settings_reset
    }

    pub fn btn_copy_log(self) -> &'static str {
        self.extras().btn_copy_log
    }

    pub fn btn_copied(self) -> &'static str {
        self.extras().btn_copied
    }

    pub fn btn_undo(self) -> &'static str {
        self.extras().btn_undo
    }

    pub fn label_lossless(self) -> &'static str {
        self.extras().label_lossless
    }

    pub fn batch_duplicate_drop(self) -> &'static str {
        self.extras().batch_duplicate_drop
    }

    pub fn batch_drop_modal_blocked(self) -> &'static str {
        self.extras().batch_drop_modal_blocked
    }

    pub fn heading_queue(self) -> &'static str {
        self.extras().heading_queue
    }

    pub fn heading_options(self) -> &'static str {
        self.extras().heading_options
    }

    pub fn heading_preview_sample(self) -> &'static str {
        self.extras().heading_preview_sample
    }

    pub fn col_archive(self) -> &'static str {
        self.extras().col_archive
    }

    pub fn col_size(self) -> &'static str {
        self.extras().col_size
    }

    pub fn col_action(self) -> &'static str {
        self.extras().col_action
    }

    pub fn label_output(self) -> &'static str {
        self.extras().label_output
    }

    pub fn label_output_summary(self) -> &'static str {
        self.extras().label_output_summary
    }

    pub fn label_dims_bounds(self) -> &'static str {
        self.extras().label_dims_bounds
    }

    pub fn label_grayscale_hint(self) -> &'static str {
        self.extras().label_grayscale_hint
    }

    pub fn label_4_levels(self) -> &'static str {
        self.extras().label_4_levels
    }

    pub fn label_256_levels(self) -> &'static str {
        self.extras().label_256_levels
    }

    pub fn label_cbr_note(self) -> &'static str {
        self.extras().label_cbr_note
    }

    pub fn caption_jpeg(self) -> &'static str {
        self.extras().caption_jpeg
    }

    pub fn caption_webp_lossless(self) -> &'static str {
        self.extras().caption_webp_lossless
    }

    pub fn caption_webp_lossy(self) -> &'static str {
        self.extras().caption_webp_lossy
    }

    pub fn caption_png(self) -> &'static str {
        self.extras().caption_png
    }

    pub fn tr(self) -> Translations {
        if self == Self::En {
            return Translations::english();
        }
        locales_a::translations(self)
            .or_else(|| locales_b::translations(self))
            .unwrap_or_else(Translations::english)
    }

    pub fn format_batch_summary(
        self,
        success: usize,
        total: usize,
        saved_mb: f64,
        pct: f64,
    ) -> (String, String) {
        let ex = self.extras();
        let prefix = format!("{success}{}{total}{}", ex.summary_mid, ex.summary_tail);
        let span = if saved_mb >= 0.0 {
            format!("{} {saved_mb:.2} MB ({pct:.1}%)", ex.summary_saved)
        } else {
            format!("+{:.2} MB ({pct:+.1}%)", -saved_mb)
        };
        (prefix, span)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Translations {
    pub app_title: &'static str,
    pub btn_add_comics: &'static str,
    pub btn_clear: &'static str,
    pub btn_remove: &'static str,
    pub label_output_next_to_source: &'static str,
    pub btn_reset_output_folder: &'static str,
    pub btn_output_folder: &'static str,
    pub btn_preview: &'static str,
    pub btn_convert: &'static str,
    pub btn_settings: &'static str,
    pub btn_about: &'static str,
    pub about_title: &'static str,
    pub about_desc: &'static str,
    pub btn_close: &'static str,
    pub btn_save_default: &'static str,
    pub btn_reset_defaults: &'static str,
    pub drop_prompt: &'static str,
    pub label_image_format: &'static str,
    pub label_quality: &'static str,
    pub chk_lossless: &'static str,
    pub label_archive_format: &'static str,
    pub label_max_dimensions: &'static str,
    pub chk_remove_os_junk: &'static str,
    pub chk_flatten_root: &'static str,
    pub chk_grayscale: &'static str,
    pub heading_console: &'static str,
    pub label_version: &'static str,
    pub label_website: &'static str,
    pub label_email: &'static str,
    pub label_icons_credit: &'static str,
    pub label_made_with: &'static str,
    pub about_star_text: &'static str,
    pub btn_star_github: &'static str,
    pub settings_lang_heading: &'static str,
    pub settings_lang_desc: &'static str,
    pub label_app_language: &'static str,
    pub log_images: &'static str,
    pub log_resized: &'static str,
    pub log_flattened: &'static str,
    pub log_junk_removed: &'static str,
    pub log_grayscale: &'static str,
    pub log_issues: &'static str,
    pub tooltip_add_comics: &'static str,
    pub tooltip_output_folder: &'static str,
    pub tooltip_image_format: &'static str,
    pub tooltip_quality: &'static str,
    pub tooltip_archive_format: &'static str,
    pub tooltip_os_junk: &'static str,
    pub tooltip_flatten: &'static str,
    pub tooltip_grayscale: &'static str,
    pub tooltip_preview: &'static str,
    pub tooltip_convert: &'static str,
    pub tooltip_console: &'static str,
}

impl Translations {
    pub const fn english() -> Self {
        Self {
            app_title: "Nuframe - Comic Optimizer",
            btn_add_comics: "Add comics",
            btn_clear: "Clear",
            btn_remove: "Remove",
            label_output_next_to_source: "Next to source",
            btn_reset_output_folder: "Reset output folder",
            btn_output_folder: "Output folder",
            btn_preview: "Preview",
            btn_convert: "Convert",
            btn_settings: "Settings",
            btn_about: "About",
            about_title: "About Nuframe - Comic Optimizer",
            about_desc: "Comic archive optimizer for CBZ, CBR, CB7 and CBT files, converting pages to JPEG, WebP or PNG.",
            btn_close: "Close",
            btn_save_default: "Save defaults",
            btn_reset_defaults: "Reset defaults",
            drop_prompt: "Drop .cbz or .cbr/.cb7/.cbt comic archives here, or click Add comics",
            label_image_format: "Image format",
            label_quality: "Quality",
            chk_lossless: "Lossless WebP",
            label_archive_format: "Output archive",
            label_max_dimensions: "Max dimensions",
            chk_remove_os_junk: "Remove non-image / OS junk files",
            chk_flatten_root: "Flatten images to archive root",
            chk_grayscale: "Convert to 4-level E-Ink grayscale",
            heading_console: "Console",
            label_version: "Version",
            label_website: "Website:",
            label_email: "E-mail:",
            label_icons_credit: "Icons:",
            label_made_with: "Made with ♥ by RustedNewfie",
            about_star_text: "Financial support is never expected. A star on GitHub helps more people discover Nuframe and makes a real difference to its development.",
            btn_star_github: "Star Nuframe on GitHub",
            settings_lang_heading: "Language",
            settings_lang_desc: "Choose interface and tooltip language (44 languages).",
            label_app_language: "App language:",
            log_images: "images",
            log_resized: "resized",
            log_flattened: "flattened",
            log_junk_removed: "junk scrubbed",
            log_grayscale: "grayscale",
            log_issues: "issues",
            tooltip_add_comics: "Add one or more .cbz / .cbr/.cb7/.cbt comic archives to the queue",
            tooltip_output_folder: "Choose the destination folder for optimized archives",
            tooltip_image_format:
                "JPEG (default, white alpha), WebP (lossy/lossless), or PNG (gray8/LA8/RGB8/RGBA8)",
            tooltip_quality: "Encoding quality for JPEG or lossy WebP (default 80)",
            tooltip_archive_format:
                "Save as .cbz (ZIP), .cbr (system rar if available, else ZIP), .cb7 (7z), or .cbt (tar)",
            tooltip_os_junk:
                "Scrub .DS_Store, __MACOSX, Thumbs.db, desktop.ini, and non-image trash",
            tooltip_flatten: "Move all page images from nested subfolders into the archive root",
            tooltip_grayscale: "Quantize luminance to 0, 85, 170, 255 preserving alpha",
            tooltip_preview: "Run the real pipeline in temp storage without writing output files",
            tooltip_convert: "Save non-destructive optimized archives",
            tooltip_console:
                "Selectable console — copy with Ctrl/Cmd+A / Ctrl/Cmd+C or mouse selection",
        }
    }
}

/// Parse `defaults read -g AppleLanguages` plist output (or a bare
/// `AppleLocale` value such as `pl_PL`), returning the first supported
/// language in preference order. Unsupported entries are skipped.
pub fn parse_macos_apple_languages(output: &str) -> Option<Language> {
    for line in output.lines() {
        let token = line
            .trim()
            .trim_matches(|c| matches!(c, '"' | '\'' | ',' | '(' | ')'));
        if token.is_empty() {
            continue;
        }
        if let Some(lang) = Language::from_code(token) {
            return Some(lang);
        }
    }
    None
}

pub fn detect_system_language() -> Language {
    // Finder-launched macOS apps inherit no LC_*/LANG environment, so read
    // the global language preferences directly (same approach as Nufolio).
    // CFLocaleCopyPreferredLanguages is avoided: it filters by the bundle's
    // declared localizations, which mis-detected in Nuflow.
    #[cfg(target_os = "macos")]
    {
        for key in ["AppleLanguages", "AppleLocale"] {
            if let Ok(out) = std::process::Command::new("defaults")
                .args(["read", "-g", key])
                .output()
            {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    if let Some(lang) = parse_macos_apple_languages(&text) {
                        return lang;
                    }
                }
            }
        }
    }
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(lang) = Language::from_code(&val) {
                return lang;
            }
        }
    }
    Language::En
}
