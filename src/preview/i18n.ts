import { LOCALES_A } from './localesA';
import { LOCALES_B } from './localesB';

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
  btn_remove: string;
  btn_restore_samples: string;
  btn_copy_log: string;
  btn_copy: string;
  btn_copied: string;
  btn_save_default: string;
  btn_reset_defaults: string;
  btn_reset_output_folder: string;
  label_output_next_to_source: string;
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
  label_companion_apps: string;
  label_made_with: string;
  about_star_text: string;
  btn_star_github: string;
  label_output: string;
  label_simulated: string;
  col_archive: string;
  col_pages: string;
  col_size: string;
  col_action: string;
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
  status_settings_saved: string;
  status_settings_reset: string;
  hero_title: string;
  label_web_preview: string;
  aria_workspace_views: string;
  aria_console_log: string;
  aria_max_width: string;
  aria_max_height: string;
  console_placeholder: string;
  notice_added_files: string;
  notice_unsupported_files: string;
  notice_preview_done: string;
  notice_convert_done: string;
  notice_output_switched: string;
  notice_output_reset: string;
  notice_queue_cleared: string;
  notice_copy_failed: string;
  label_demo_estimate: string;
  label_dims_bounds: string;
  label_grayscale_hint: string;
  label_4_levels: string;
  label_256_levels: string;
  label_output_summary: string;
  label_cbr_note: string;
  caption_jpeg: string;
  caption_webp_lossless: string;
  caption_webp_lossy: string;
  caption_png: string;
  log_header_preview: string;
  log_header_convert: string;
  queue_meta_clean: string;
  queue_meta_junk: string;
  queue_meta_nested: string;
  queue_meta_root: string;
  label_lossless: string;
  label_lossless_webp: string;
  err_width_number: string;
  err_height_number: string;
  err_width_range: string;
  err_height_range: string;
  summary_mid: string;
  summary_tail: string;
  summary_saved: string;
  log_images: string;
  log_resized: string;
  log_flattened: string;
  log_junk_removed: string;
  log_grayscale: string;
  log_issues: string;
  btn_undo_restore: string;
  notice_duplicate_files: string;
  notice_unsupported_count: string;
  placeholder_filter_files: string;
  empty_filter_files: string;
  btn_clear_filter: string;
  about_description: string;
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
  btn_remove: 'Remove',
  btn_restore_samples: 'Restore sample comics',
  btn_copy_log: 'Copy log',
  btn_copy: 'Copy',
  btn_copied: 'Copied',
  btn_save_default: 'Save defaults',
  btn_reset_defaults: 'Reset defaults',
  btn_reset_output_folder: 'Reset output folder',
  label_output_next_to_source: 'Next to source',
  drop_prompt: 'Drop .cbz or .cbr/.cb7/.cbt comic archives here, or click Add comics',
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
  label_companion_apps: 'Companion apps:',
  label_made_with: 'Made with ♥ by RustedNewfie',
  about_star_text: "Financial support is never expected. A star on GitHub helps more people discover Nuframe and makes a real difference to its development.",
  btn_star_github: "Star Nuframe on GitHub",
  label_output: 'Output',
  label_simulated: 'Simulated',
  col_archive: 'Archive',
  col_pages: 'Pages',
  col_size: 'Size',
  col_action: 'Action',
  tooltip_add_comics: 'Add one or many .cbz / .cbr/.cb7/.cbt comic book archives to the queue',
  tooltip_output_folder: 'Select destination folder for non-destructive output archives',
  tooltip_clear: 'Clear all queued comic archives',
  tooltip_image_format: 'JPEG (default, alpha composited on white), WebP (lossy/lossless), or PNG (lossless gray8/LA8/RGB8/RGBA8)',
  tooltip_quality: 'Compression quality for JPEG or lossy WebP (default 80)',
  tooltip_archive_format: 'Save as .cbz (ZIP: Stored pages, DEFLATE-9 text/XML), .cbr (system rar CLI if available, else ZIP), .cb7 (7z), or .cbt (tar)',
  tooltip_dimensions: 'Enforces 240–4,320 px max width and 320–7,680 px max height; defaults to 800 × 1280 px',
  tooltip_os_junk: 'Scrub .DS_Store, __MACOSX/, Thumbs.db, desktop.ini, and non-image trash files',
  tooltip_flatten: 'Move all page images from nested subfolders into the root of the archive',
  tooltip_grayscale: 'Quantize luminance to 0, 85, 170, 255 preserving alpha. Pair with Lossless WebP or PNG.',
  tooltip_preview: 'Safe dry-run inside temporary storage without modifying or writing output files',
  tooltip_convert: 'Save optimized archives without overwriting existing files',
  tooltip_console: 'Selectable output log — copy with mouse selection or Ctrl/Cmd+A / Ctrl/Cmd+C',
  tooltip_app_language: 'Switch UI language across all 44 supported languages',
  status_settings_saved: 'Default settings saved persistently.',
  status_settings_reset: 'Defaults restored. Click Save defaults to persist.',
  hero_title: 'Nuframe — Comic Optimizer',
  label_web_preview: 'Web preview of the native Rust (eframe/egui) desktop application',
  aria_workspace_views: 'Workspace views',
  aria_console_log: 'Conversion console log',
  aria_max_width: 'Max width',
  aria_max_height: 'Max height',
  console_placeholder: 'Click Preview for a safe dry-run report, or Convert to simulate optimized archives. Selectable with mouse or Ctrl/Cmd+A / Ctrl/Cmd+C.',
  notice_added_files: 'Added {count} comic archive(s) to queue.',
  notice_unsupported_files: 'Only .cbz, .cbr, .cb7, and .cbt comic book archives are accepted.',
  notice_preview_done: 'Dry-run preview complete in temporary storage.',
  notice_convert_done: 'Simulated saving {count} non-destructive archive(s) to {dir}.',
  notice_output_switched: 'Demo output folder switched to {dir} (web preview only).',
  notice_output_reset: 'Output folder reset to next to source.',
  notice_queue_cleared: 'Queue cleared.',
  notice_copy_failed: 'Could not copy to clipboard — select text manually and press Ctrl/Cmd+C.',
  label_demo_estimate: 'Browser demo estimate (archive bytes are not decoded)',
  label_dims_bounds: 'Bounds: 240–4,320 W × 320–7,680 H. Smaller images stay untouched.',
  label_grayscale_hint: 'Quantizes luminance to 0, 85, 170, 255 preserving alpha.',
  label_4_levels: '4 levels',
  label_256_levels: '256 levels',
  label_output_summary: 'Non-destructive output · Stored images / DEFLATE-9 text in .cbz, pure-Rust .cb7/.cbt',
  label_cbr_note: 'Uses system rar CLI when installed; otherwise writes ZIP (Stored pages, DEFLATE-9 text/XML) with .cbr extension.',
  caption_jpeg: 'image/jpeg · alpha composited over white',
  caption_webp_lossless: 'image/webp · lossless',
  caption_webp_lossy: 'image/webp · lossy quality {quality}',
  caption_png: 'image/png · lossless gray8/LA8/RGB8/RGBA8 encoding',
  log_header_preview: '[{stamp}] Dry-run preview (temporary storage — no files written to {dir})',
  log_header_convert: '[{stamp}] Saving non-destructive archives to {dir} ({container})',
  queue_meta_clean: 'clean archive',
  queue_meta_junk: '{count} non-image/junk',
  queue_meta_nested: 'nested subfolders',
  queue_meta_root: 'root layout',
  label_lossless: 'Lossless',
  label_lossless_webp: 'Lossless WebP',
  err_width_number: 'Width must be a whole number ({min}–{max} px).',
  err_height_number: 'Height must be a whole number ({min}–{max} px).',
  err_width_range: 'Width must be between {min} and {max} px.',
  err_height_range: 'Height must be between {min} and {max} px.',
  summary_mid: ' out of ',
  summary_tail: ' successfully converted - ',
  summary_saved: 'Saved',
  log_images: 'images',
  log_resized: 'resized',
  log_flattened: 'flattened',
  log_junk_removed: 'junk scrubbed',
  log_grayscale: 'grayscale',
  log_issues: 'issues',
  btn_undo_restore: 'Restore {count} item(s)',
  notice_duplicate_files: 'Skipped {count} duplicate(s) already in queue.',
  notice_unsupported_count: '{count} unsupported file(s) skipped.',
  placeholder_filter_files: 'Filter files…',
  empty_filter_files: 'No matching files found.',
  btn_clear_filter: 'Clear filter',
  about_description:
    'Native macOS, Windows & Linux Rust GUI (eframe/egui) for CBZ, CBR, CB7 (7z), and CBT (tar) archives with Bitter Pro typography, 44 languages, JPEG/WebP/PNG conversion, root flattening, OS junk scrubbing, and 4-level E-Ink grayscale.',
};

const OVERRIDES: Record<string, Partial<UITranslations>> = {
  ...LOCALES_A,
  ...LOCALES_B,
};

export function getTranslations(code: string): UITranslations {
  return { ...EN, ...(OVERRIDES[code] ?? {}) };
}
