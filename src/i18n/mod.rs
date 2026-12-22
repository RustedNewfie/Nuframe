//! 44-language UI & tooltip localization matching RustedNewfie/Nuflow and Nufolio.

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

    pub fn theme_light_label(self) -> &'static str {
        match self {
            Self::Es => "Papel (Claro)",
            Self::Fr => "Papier (Clair)",
            Self::De => "Papier (Hell)",
            Self::It => "Carta (Chiaro)",
            Self::Pt => "Papel (Claro)",
            Self::Pl => "Papier (Jasny)",
            Self::Ru => "Бумага (Светлая)",
            Self::Uk => "Папір (Світла)",
            _ => "Paper (Light)",
        }
    }

    pub fn theme_dark_label(self) -> &'static str {
        match self {
            Self::Es => "Invertido (Oscuro)",
            Self::Fr => "Inversé (Sombre)",
            Self::De => "Invertiert (Dunkel)",
            Self::It => "Invertito (Scuro)",
            Self::Pt => "Invertido (Escuro)",
            Self::Pl => "Odwrócony (Ciemny)",
            Self::Ru => "Инверсия (Тёмная)",
            Self::Uk => "Інверсія (Темна)",
            _ => "Inverted (Dark)",
        }
    }

    pub fn appearance_heading(self) -> &'static str {
        match self {
            Self::Es => "Apariencia",
            Self::Fr => "Apparence",
            Self::De => "Darstellung",
            Self::It => "Aspetto",
            Self::Pt => "Aparência",
            Self::Pl => "Wygląd",
            Self::Ru => "Оформление",
            Self::Uk => "Оформлення",
            _ => "Appearance",
        }
    }

    pub fn appearance_desc(self) -> &'static str {
        "Choose between high-contrast monochrome E-Ink Paper (Light) and Inverted (Dark)."
    }

    pub fn tr(self) -> Translations {
        match self {
            Self::Es => Translations {
                btn_add_comics: "Añadir cómics",
                btn_clear: "Limpiar",
                btn_output_folder: "Carpeta de salida",
                btn_preview: "Vista previa",
                btn_convert: "Convertir",
                btn_settings: "Ajustes",
                btn_about: "Acerca de",
                btn_close: "Cerrar",
                btn_save_default: "Guardar por defecto",
                btn_reset_defaults: "Restablecer",
                label_made_with: "Hecho con ♥ por RustedNewfie",
                ..Translations::english()
            },
            Self::Fr => Translations {
                btn_add_comics: "Ajouter des BD",
                btn_clear: "Vider",
                btn_output_folder: "Dossier de sortie",
                btn_preview: "Aperçu",
                btn_convert: "Convertir",
                btn_settings: "Réglages",
                btn_about: "À propos",
                btn_close: "Fermer",
                btn_save_default: "Enregistrer par défaut",
                btn_reset_defaults: "Réinitialiser",
                label_made_with: "Fait avec ♥ par RustedNewfie",
                ..Translations::english()
            },
            Self::De => Translations {
                btn_add_comics: "Comics hinzufügen",
                btn_clear: "Leeren",
                btn_output_folder: "Ausgabeordner",
                btn_preview: "Vorschau",
                btn_convert: "Konvertieren",
                btn_settings: "Einstellungen",
                btn_about: "Über",
                btn_close: "Schließen",
                btn_save_default: "Als Standard speichern",
                btn_reset_defaults: "Zurücksetzen",
                label_made_with: "Mit ♥ erstellt von RustedNewfie",
                ..Translations::english()
            },
            Self::Pl => Translations {
                btn_add_comics: "Dodaj komiksy",
                btn_clear: "Wyczyść",
                btn_output_folder: "Folder wyjściowy",
                btn_preview: "Podgląd",
                btn_convert: "Konwertuj",
                btn_settings: "Ustawienia",
                btn_about: "O programie",
                btn_close: "Zamknij",
                btn_save_default: "Zapisz domyślne",
                btn_reset_defaults: "Resetuj",
                label_made_with: "Stworzono z ♥ przez RustedNewfie",
                ..Translations::english()
            },
            _ => Translations::english(),
        }
    }

    pub fn format_batch_summary(
        self,
        success: usize,
        total: usize,
        saved_mb: f64,
        pct: f64,
    ) -> (String, String) {
        let prefix = format!("{success} out of {total} successfully converted - ");
        let span = if saved_mb >= 0.0 {
            format!("Saved {saved_mb:.2} MB ({pct:.1}%)")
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
    pub btn_output_folder: &'static str,
    pub btn_preview: &'static str,
    pub btn_convert: &'static str,
    pub btn_settings: &'static str,
    pub btn_about: &'static str,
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
            app_title: "Nuframe - CBR/CBZ Comic Optimizer",
            btn_add_comics: "Add comics",
            btn_clear: "Clear",
            btn_output_folder: "Output folder",
            btn_preview: "Preview",
            btn_convert: "Convert",
            btn_settings: "Settings",
            btn_about: "About",
            btn_close: "Close",
            btn_save_default: "Save defaults",
            btn_reset_defaults: "Reset defaults",
            drop_prompt: "Drop .cbz or .cbr comic archives here, or click Add comics",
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
            label_email: "Email:",
            label_icons_credit: "Icons:",
            label_made_with: "Made with ♥ by RustedNewfie",
            settings_lang_heading: "Language",
            settings_lang_desc: "Choose interface and tooltip language (44 languages).",
            label_app_language: "App language:",
            log_images: "images",
            log_resized: "resized",
            log_flattened: "flattened",
            log_junk_removed: "junk scrubbed",
            log_grayscale: "grayscale",
            log_issues: "issues",
            tooltip_add_comics: "Add one or more .cbz / .cbr comic archives to the queue",
            tooltip_output_folder: "Choose the destination folder for optimized archives",
            tooltip_image_format:
                "JPEG (default, white alpha), WebP (lossy/lossless), or PNG (RGBA)",
            tooltip_quality: "Encoding quality for JPEG or lossy WebP (default 80)",
            tooltip_archive_format:
                "Save as .cbz (ZIP DEFLATE-9) or .cbr (uses system rar if available)",
            tooltip_os_junk:
                "Scrub .DS_Store, __MACOSX, Thumbs.db, desktop.ini, and non-image trash",
            tooltip_flatten: "Move all page images from nested subfolders into the archive root",
            tooltip_grayscale: "Quantize luminance to 0, 85, 170, 255 preserving alpha",
            tooltip_preview: "Run the real pipeline in temp storage without writing output files",
            tooltip_convert: "Save non-destructive optimized archives with max ZIP compression",
            tooltip_console: "Selectable console — copy with Cmd+A / Cmd+C or mouse selection",
        }
    }
}

pub fn detect_system_language() -> Language {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(lang) = Language::from_code(&val) {
                return lang;
            }
        }
    }
    Language::En
}
