export interface LangMeta {
  code: string;
  nativeName: string;
}

export const LANGUAGES: LangMeta[] = [
  { code: 'en', nativeName: 'English' },
  { code: 'es', nativeName: 'Español' },
  { code: 'fr', nativeName: 'Français' },
  { code: 'pt', nativeName: 'Português' },
  { code: 'de', nativeName: 'Deutsch' },
  { code: 'tr', nativeName: 'Türkçe' },
  { code: 'pl', nativeName: 'Polski' },
  { code: 'cs', nativeName: 'Čeština' },
  { code: 'sv', nativeName: 'Svenska' },
  { code: 'fi', nativeName: 'Suomi' },
  { code: 'nb', nativeName: 'Norsk bokmål' },
  { code: 'da', nativeName: 'Dansk' },
  { code: 'sk', nativeName: 'Slovenčina' },
  { code: 'sl', nativeName: 'Slovenščina' },
  { code: 'hr', nativeName: 'Hrvatski' },
  { code: 'it', nativeName: 'Italiano' },
  { code: 'nl', nativeName: 'Nederlands' },
  { code: 'hu', nativeName: 'Magyar' },
  { code: 'ro', nativeName: 'Română' },
  { code: 'lt', nativeName: 'Lietuvių' },
  { code: 'lv', nativeName: 'Latviešu' },
  { code: 'et', nativeName: 'Eesti' },
  { code: 'is', nativeName: 'Íslenska' },
  { code: 'ca', nativeName: 'Català' },
  { code: 'eu', nativeName: 'Euskara' },
  { code: 'gl', nativeName: 'Galego' },
  { code: 'cy', nativeName: 'Cymraeg' },
  { code: 'ga', nativeName: 'Gaeilge' },
  { code: 'mt', nativeName: 'Malti' },
  { code: 'sq', nativeName: 'Shqip' },
  { code: 'vi', nativeName: 'Tiếng Việt' },
  { code: 'id', nativeName: 'Bahasa Indonesia' },
  { code: 'ms', nativeName: 'Bahasa Melayu' },
  { code: 'fil', nativeName: 'Filipino' },
  { code: 'sw', nativeName: 'Kiswahili' },
  { code: 'uk', nativeName: 'Українська' },
  { code: 'bg', nativeName: 'Български' },
  { code: 'sr', nativeName: 'Српски' },
  { code: 'ru', nativeName: 'Русский' },
  { code: 'be', nativeName: 'Беларуская' },
  { code: 'mk', nativeName: 'Македонски' },
  { code: 'el', nativeName: 'Ελληνικά' },
  { code: 'hy', nativeName: 'Հայերեն' },
  { code: 'ka', nativeName: 'ქართული' },
];

export type LangCode = string;

export interface UITranslations {
  app_title: string;
  tab_optimizer: string;
  tab_source: string;
  btn_add_comics: string;
  btn_output_folder: string;
  btn_clear: string;
  btn_preview: string;
  btn_convert: string;
  btn_settings: string;
  btn_about: string;
  btn_close: string;
  btn_save_default: string;
  btn_reset_defaults: string;
  drop_prompt: string;
  label_image_format: string;
  label_quality: string;
  chk_lossless: string;
  label_archive_format: string;
  label_max_dimensions: string;
  chk_remove_os_junk: string;
  chk_flatten_root: string;
  chk_grayscale: string;
  heading_queue: string;
  heading_options: string;
  heading_console: string;
  heading_preview_sample: string;
  about_title: string;
  settings_title: string;
  settings_dims_heading: string;
  settings_dims_desc: string;
  settings_lang_heading: string;
  settings_lang_desc: string;
  label_app_language: string;
  appearance_heading: string;
  appearance_desc: string;
  theme_light_label: string;
  theme_dark_label: string;
  label_version: string;
  label_website: string;
  label_email: string;
  label_icons_credit: string;
  label_made_with: string;
  tooltip_add_comics: string;
  tooltip_output_folder: string;
  tooltip_clear: string;
  tooltip_image_format: string;
  tooltip_quality: string;
  tooltip_archive_format: string;
  tooltip_dimensions: string;
  tooltip_os_junk: string;
  tooltip_flatten: string;
  tooltip_grayscale: string;
  tooltip_preview: string;
  tooltip_convert: string;
  tooltip_console: string;
  tooltip_app_language: string;
}

const EN: UITranslations = {
  app_title: 'Nuframe',
  tab_optimizer: 'Optimizer',
  tab_source: 'Source & Docs',
  btn_add_comics: 'Add comics',
  btn_output_folder: 'Output folder',
  btn_clear: 'Clear',
  btn_preview: 'Preview',
  btn_convert: 'Convert',
  btn_settings: 'Settings',
  btn_about: 'About',
  btn_close: 'Close',
  btn_save_default: 'Save defaults',
  btn_reset_defaults: 'Reset defaults',
  drop_prompt: 'Drop .cbz or .cbr comic archives here, or click Add comics',
  label_image_format: 'Output format',
  label_quality: 'Quality',
  chk_lossless: 'Lossless WebP',
  label_archive_format: 'Output archive',
  label_max_dimensions: 'Max dimensions',
  chk_remove_os_junk: 'Remove non-image / OS junk files',
  chk_flatten_root: 'Move subfolder images to archive root',
  chk_grayscale: 'Convert to 4-level E-Ink grayscale',
  heading_queue: 'Comic queue',
  heading_options: 'Optimization options',
  heading_console: 'Console',
  heading_preview_sample: '4-level E-Ink grayscale preview',
  about_title: 'About Nuframe',
  settings_title: 'Settings',
  settings_dims_heading: 'Default max dimensions',
  settings_dims_desc: 'Proportional cap (smaller images stay untouched). Bounds: 240–4,320 px × 320–7,680 px.',
  settings_lang_heading: 'Language',
  settings_lang_desc: 'Select interface and hover tooltip language (44 languages).',
  label_app_language: 'App language:',
  appearance_heading: 'Appearance',
  appearance_desc: 'Choose between high-contrast monochrome E-Ink Paper (Light) and Inverted (Dark).',
  theme_light_label: 'Paper (Light)',
  theme_dark_label: 'Inverted (Dark)',
  label_version: 'Version',
  label_website: 'Website:',
  label_email: 'Email:',
  label_icons_credit: 'Icons:',
  label_made_with: 'Made with ♥ by RustedNewfie',
  tooltip_add_comics: 'Add one or many .cbz / .cbr comic book archives to the queue',
  tooltip_output_folder: 'Select destination folder for non-destructive output archives',
  tooltip_clear: 'Clear all queued comic archives',
  tooltip_image_format: 'JPEG (default, alpha composited on white), WebP (lossy/lossless), or PNG (lossless RGBA)',
  tooltip_quality: 'Compression quality for JPEG or lossy WebP (default 80)',
  tooltip_archive_format: 'Save as .cbz (maximum ZIP DEFLATE-9) or .cbr (uses system rar CLI if available)',
  tooltip_dimensions: 'Enforces 240–4,320 px max width and 320–7,680 px max height; defaults to 800 × 1280 px',
  tooltip_os_junk: 'Scrub .DS_Store, __MACOSX/, Thumbs.db, desktop.ini, and non-image trash files',
  tooltip_flatten: 'Move all page images from nested subfolders into the root of the archive',
  tooltip_grayscale: 'Quantize luminance to 0, 85, 170, 255 preserving alpha. Pair with Lossless WebP or PNG.',
  tooltip_preview: 'Safe dry-run inside temporary storage without modifying or writing output files',
  tooltip_convert: 'Save optimized archives without overwriting existing files',
  tooltip_console: 'Selectable output log — copy with mouse selection or Cmd+A / Cmd+C',
  tooltip_app_language: 'Switch UI language across all 44 supported languages',
};

const OVERRIDES: Record<string, Partial<UITranslations>> = {
  es: {
    btn_add_comics: 'Añadir cómics',
    btn_output_folder: 'Carpeta de salida',
    btn_clear: 'Limpiar',
    btn_preview: 'Vista previa',
    btn_convert: 'Convertir',
    btn_settings: 'Ajustes',
    btn_about: 'Acerca de',
    btn_close: 'Cerrar',
    btn_save_default: 'Guardar por defecto',
    btn_reset_defaults: 'Restablecer',
    label_image_format: 'Formato de salida',
    label_quality: 'Calidad',
    label_archive_format: 'Archivo de salida',
    label_max_dimensions: 'Dimensiones máx.',
    appearance_heading: 'Apariencia',
    theme_light_label: 'Papel (Claro)',
    theme_dark_label: 'Invertido (Oscuro)',
    label_made_with: 'Hecho con ♥ por RustedNewfie',
  },
  fr: {
    btn_add_comics: 'Ajouter des BD',
    btn_output_folder: 'Dossier de sortie',
    btn_clear: 'Vider',
    btn_preview: 'Aperçu',
    btn_convert: 'Convertir',
    btn_settings: 'Réglages',
    btn_about: 'À propos',
    btn_close: 'Fermer',
    btn_save_default: 'Enregistrer',
    btn_reset_defaults: 'Réinitialiser',
    label_image_format: 'Format de sortie',
    label_quality: 'Qualité',
    label_archive_format: 'Archive de sortie',
    appearance_heading: 'Apparence',
    theme_light_label: 'Papier (Clair)',
    theme_dark_label: 'Inversé (Sombre)',
    label_made_with: 'Fait avec ♥ par RustedNewfie',
  },
  de: {
    btn_add_comics: 'Comics hinzufügen',
    btn_output_folder: 'Ausgabeordner',
    btn_clear: 'Leeren',
    btn_preview: 'Vorschau',
    btn_convert: 'Konvertieren',
    btn_settings: 'Einstellungen',
    btn_about: 'Über',
    btn_close: 'Schließen',
    btn_save_default: 'Speichern',
    btn_reset_defaults: 'Zurücksetzen',
    label_image_format: 'Ausgabeformat',
    label_quality: 'Qualität',
    label_archive_format: 'Archivformat',
    appearance_heading: 'Darstellung',
    theme_light_label: 'Papier (Hell)',
    theme_dark_label: 'Invertiert (Dunkel)',
    label_made_with: 'Mit ♥ erstellt von RustedNewfie',
  },
  pl: {
    btn_add_comics: 'Dodaj komiksy',
    btn_output_folder: 'Folder wyjściowy',
    btn_clear: 'Wyczyść',
    btn_preview: 'Podgląd',
    btn_convert: 'Konwertuj',
    btn_settings: 'Ustawienia',
    btn_about: 'O programie',
    btn_close: 'Zamknij',
    btn_save_default: 'Zapisz domyślne',
    btn_reset_defaults: 'Resetuj',
    label_image_format: 'Format wyjściowy',
    label_quality: 'Jakość',
    appearance_heading: 'Wygląd',
    theme_light_label: 'Papier (Jasny)',
    theme_dark_label: 'Odwrócony (Ciemny)',
    label_made_with: 'Stworzono z ♥ przez RustedNewfie',
  },
  it: {
    btn_add_comics: 'Aggiungi fumetti',
    btn_output_folder: 'Cartella di output',
    btn_clear: 'Svuota',
    btn_preview: 'Anteprima',
    btn_convert: 'Converti',
    btn_settings: 'Impostazioni',
    btn_about: 'Info',
    btn_close: 'Chiudi',
    theme_light_label: 'Carta (Chiaro)',
    theme_dark_label: 'Invertito (Scuro)',
    label_made_with: 'Creato con ♥ da RustedNewfie',
  },
  pt: {
    btn_add_comics: 'Adicionar HQ',
    btn_output_folder: 'Pasta de saída',
    btn_clear: 'Limpar',
    btn_preview: 'Pré-visualizar',
    btn_convert: 'Converter',
    btn_settings: 'Definições',
    btn_about: 'Sobre',
    btn_close: 'Fechar',
    theme_light_label: 'Papel (Claro)',
    theme_dark_label: 'Invertido (Escuro)',
    label_made_with: 'Feito com ♥ por RustedNewfie',
  },
  uk: {
    btn_add_comics: 'Додати комікси',
    btn_output_folder: 'Папка виводу',
    btn_clear: 'Очистити',
    btn_preview: 'Попередній перегляд',
    btn_convert: 'Конвертувати',
    btn_settings: 'Налаштування',
    btn_about: 'Про програму',
    btn_close: 'Закрити',
    theme_light_label: 'Папір (Світла)',
    theme_dark_label: 'Інверсія (Темна)',
    label_made_with: 'Створено з ♥ від RustedNewfie',
  },
  ru: {
    btn_add_comics: 'Добавить комиксы',
    btn_output_folder: 'Папка вывода',
    btn_clear: 'Очистить',
    btn_preview: 'Предпросмотр',
    btn_convert: 'Конвертировать',
    btn_settings: 'Настройки',
    btn_about: 'О программе',
    btn_close: 'Закрыть',
    theme_light_label: 'Бумага (Светлая)',
    theme_dark_label: 'Инверсия (Тёмная)',
    label_made_with: 'Сделано с ♥ от RustedNewfie',
  },
};

export function getTranslations(code: string): UITranslations {
  return { ...EN, ...(OVERRIDES[code] ?? {}) };
}
