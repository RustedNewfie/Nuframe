use crate::{
    error::NuframeError,
    i18n::{self, Language},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub const DEFAULT_MAX_WIDTH: u32 = 800;
pub const DEFAULT_MAX_HEIGHT: u32 = 1280;
pub const MIN_WIDTH: u32 = 240;
pub const MAX_WIDTH: u32 = 4320;
pub const MIN_HEIGHT: u32 = 320;
pub const MAX_HEIGHT: u32 = 7680;
pub const DEFAULT_QUALITY: f32 = 80.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AppTheme {
    #[default]
    Light,
    Dark,
}

impl AppTheme {
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" | "paper" | "eink-light" | "e-ink-light" => Some(Self::Light),
            "dark" | "inverted" | "eink-dark" | "e-ink-dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Self::Light => lang.theme_light_label(),
            Self::Dark => lang.theme_dark_label(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OutputFormat {
    #[default]
    Jpeg,
    Webp,
    Png,
}

impl OutputFormat {
    pub const ALL: [Self; 3] = [Self::Jpeg, Self::Webp, Self::Png];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Png => "png",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Png => "PNG",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Png => "png",
        }
    }

    pub const fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
            Self::Png => "image/png",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => Some(Self::Jpeg),
            "webp" => Some(Self::Webp),
            "png" => Some(Self::Png),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ArchiveFormat {
    #[default]
    Cbz,
    Cbr,
    Cb7,
    Cbt,
}

impl ArchiveFormat {
    pub const ALL: [Self; 4] = [Self::Cbz, Self::Cbr, Self::Cb7, Self::Cbt];

    pub const fn key(self) -> &'static str {
        match self {
            Self::Cbz => "cbz",
            Self::Cbr => "cbr",
            Self::Cb7 => "cb7",
            Self::Cbt => "cbt",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Cbz => ".cbz (ZIP)",
            Self::Cbr => ".cbr",
            Self::Cb7 => ".cb7 (7z)",
            Self::Cbt => ".cbt (tar)",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Cbz => "cbz",
            Self::Cbr => "cbr",
            Self::Cb7 => "cb7",
            Self::Cbt => "cbt",
        }
    }

    pub fn from_key(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cbz" | "zip" => Some(Self::Cbz),
            "cbr" | "rar" => Some(Self::Cbr),
            "cb7" | "7z" => Some(Self::Cb7),
            "cbt" | "tar" => Some(Self::Cbt),
            _ => None,
        }
    }
}

pub type Entry = (String, Vec<u8>, bool);

/// Named-field view of an [`Entry`] tuple (NR2-09): new code should
/// prefer this over positional `.0/.1/.2`; the tuple alias is kept for
/// compatibility with existing callers/tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveEntry {
    pub name: String,
    pub bytes: Vec<u8>,
    pub is_dir: bool,
}

impl From<Entry> for ArchiveEntry {
    fn from((name, bytes, is_dir): Entry) -> Self {
        Self {
            name,
            bytes,
            is_dir,
        }
    }
}

impl From<ArchiveEntry> for Entry {
    fn from(entry: ArchiveEntry) -> Self {
        (entry.name, entry.bytes, entry.is_dir)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub format: OutputFormat,
    pub archive_format: ArchiveFormat,
    pub quality: f32,
    pub lossless: bool,
    pub limits: Option<(u32, u32)>,
    pub remove_os_junk: bool,
    pub flatten_to_root: bool,
    pub grayscale: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: OutputFormat::Jpeg,
            archive_format: ArchiveFormat::Cbz,
            quality: DEFAULT_QUALITY,
            lossless: false,
            limits: Some((DEFAULT_MAX_WIDTH, DEFAULT_MAX_HEIGHT)),
            remove_os_junk: true,
            flatten_to_root: true,
            grayscale: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub images: usize,
    pub resized: usize,
    pub flattened: usize,
    pub os_junk_removed: usize,
    pub non_images_removed: usize,
    pub grayscale: usize,
    pub comicinfo_preserved: usize,
    pub issues: usize,
    pub cbr_zip_fallback: bool,
    pub details: Vec<(String, String)>,
    /// Non-fatal per-page warnings (skipped/animated/multi-page/ICC),
    /// rendered localized by the GUI (NR-05/NR-07/NR-11).
    pub warnings: Vec<NuframeError>,
}

/// Per-archive warning cap (NR2-10); excess warnings collapse into one
/// [`NuframeError::WarningsTruncated`] summary. `issues` still counts all.
pub const MAX_WARNINGS_PER_ARCHIVE: usize = 100;

impl Stats {
    /// Push a warning respecting [`MAX_WARNINGS_PER_ARCHIVE`]; call
    /// [`Stats::finish_warnings`] after the last push to append the
    /// truncation summary when needed.
    pub fn push_warning(&mut self, warning: NuframeError) {
        if self.warnings.len() < MAX_WARNINGS_PER_ARCHIVE {
            self.warnings.push(warning);
        }
    }

    /// Increment `issues` and record a non-fatal warning respecting
    /// [`MAX_WARNINGS_PER_ARCHIVE`].
    pub fn record_warning(&mut self, warning: NuframeError) {
        debug_assert!(warning.is_warning());
        self.issues += 1;
        self.push_warning(warning);
    }

    pub fn finish_warnings(&mut self) {
        if self.issues > self.warnings.len()
            && !matches!(
                self.warnings.last(),
                Some(NuframeError::WarningsTruncated { .. })
            )
        {
            let hidden = self.issues - self.warnings.len();
            // Replace the last slot if already at cap so total stays bounded.
            if self.warnings.len() >= MAX_WARNINGS_PER_ARCHIVE {
                self.warnings.pop();
                self.warnings
                    .push(NuframeError::WarningsTruncated { count: hidden + 1 });
            } else {
                self.warnings
                    .push(NuframeError::WarningsTruncated { count: hidden });
            }
        }
    }

    pub fn total_scrubbed(&self) -> usize {
        self.os_junk_removed + self.non_images_removed
    }

    pub fn add_detail(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.details.push((key.into(), value.into()));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prefs {
    pub max_width: u32,
    pub max_height: u32,
    pub language: Language,
    pub theme: AppTheme,
    pub default_archive_format: ArchiveFormat,
    pub default_image_format: OutputFormat,
}

impl Default for Prefs {
    /// Pure default (NR2-14): English, no subprocess. System-language
    /// detection happens once in [`load_prefs`] / app start, never in
    /// parsing or tests.
    fn default() -> Self {
        Self {
            max_width: DEFAULT_MAX_WIDTH,
            max_height: DEFAULT_MAX_HEIGHT,
            language: Language::En,
            theme: AppTheme::Light,
            default_archive_format: ArchiveFormat::Cbz,
            default_image_format: OutputFormat::Jpeg,
        }
    }
}

pub fn validate_dimensions(width_raw: &str, height_raw: &str) -> Result<(u32, u32), NuframeError> {
    let w: u32 = width_raw
        .trim()
        .parse()
        .map_err(|_| NuframeError::WidthNotNumber {
            min: MIN_WIDTH,
            max: MAX_WIDTH,
        })?;
    let h: u32 = height_raw
        .trim()
        .parse()
        .map_err(|_| NuframeError::HeightNotNumber {
            min: MIN_HEIGHT,
            max: MAX_HEIGHT,
        })?;
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&w) {
        return Err(NuframeError::WidthOutOfRange {
            min: MIN_WIDTH,
            max: MAX_WIDTH,
        });
    }
    if !(MIN_HEIGHT..=MAX_HEIGHT).contains(&h) {
        return Err(NuframeError::HeightOutOfRange {
            min: MIN_HEIGHT,
            max: MAX_HEIGHT,
        });
    }
    Ok((w, h))
}

pub fn is_supported_comic(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "cbz" | "cbr" | "cb7" | "cbt"
    )
}

pub fn is_safe_archive_path(raw: &str) -> bool {
    if raw.is_empty() || raw.starts_with('/') || raw.starts_with('\\') {
        return false;
    }
    // Reject Windows-hostile names too: reserved device names (including
    // space-padded stems like `CON .jpg`), ADS (`:`), trailing dot/space
    // segments, `.`/`..` segments, control/bidi/zero-width invisible chars,
    // and Windows-illegal characters, so staging/extraction cannot alias.
    const RESERVED: [&str; 25] = [
        "con", "prn", "aux", "nul", "conin$", "conout$", "clock$", "com1", "com2", "com3", "com4",
        "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6",
        "lpt7", "lpt8", "lpt9",
    ];
    fn is_bidi_or_invisible(c: char) -> bool {
        matches!(
            c,
            '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
    }
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    if raw.is_empty() {
        return false;
    }
    for seg in raw.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return false;
        }
        if seg.ends_with('.') || seg.ends_with(' ') {
            return false;
        }
        if seg.chars().any(|c| {
            c.is_control()
                || is_bidi_or_invisible(c)
                || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*')
        }) {
            return false;
        }
        let stem = seg
            .split('.')
            .next()
            .unwrap_or(seg)
            .trim_end()
            .to_ascii_lowercase();
        if RESERVED.contains(&stem.as_str()) {
            return false;
        }
    }
    true
}

/// Resolve the Linux settings file path according to the XDG Base Directory specification,
/// ignoring empty or relative `XDG_CONFIG_HOME` values.
pub fn resolve_settings_path_linux(
    xdg_config_home: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home {
        if !xdg.is_empty() && Path::new(xdg).is_absolute() {
            return Some(PathBuf::from(xdg).join("nuframe").join("settings.cfg"));
        }
    }
    home.filter(|h| !h.is_empty()).map(|h| {
        PathBuf::from(h)
            .join(".config")
            .join("nuframe")
            .join("settings.cfg")
    })
}

pub fn resolve_settings_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join("Nuframe")
                .join("settings.cfg")
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|r| PathBuf::from(r).join("Nuframe").join("settings.cfg"))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        resolve_settings_path_linux(
            std::env::var_os("XDG_CONFIG_HOME").as_deref(),
            std::env::var_os("HOME").as_deref(),
        )
    }
}

pub fn parse_prefs(content: &str) -> Prefs {
    let mut prefs = Prefs::default();
    let mut pending_w = None;
    let mut pending_h = None;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        match key {
            "max_width" => pending_w = val.parse::<u32>().ok(),
            "max_height" => pending_h = val.parse::<u32>().ok(),
            "language" => {
                if let Some(lang) = Language::from_code(val) {
                    prefs.language = lang;
                }
            }
            "theme" => {
                if let Some(theme) = AppTheme::from_key(val) {
                    prefs.theme = theme;
                }
            }
            "archive_format" => {
                if let Some(fmt) = ArchiveFormat::from_key(val) {
                    prefs.default_archive_format = fmt;
                }
            }
            "image_format" => {
                if let Some(fmt) = OutputFormat::from_key(val) {
                    prefs.default_image_format = fmt;
                }
            }
            _ => {}
        }
    }
    if let Some(w) = pending_w {
        if (MIN_WIDTH..=MAX_WIDTH).contains(&w) {
            prefs.max_width = w;
        }
    }
    if let Some(h) = pending_h {
        if (MIN_HEIGHT..=MAX_HEIGHT).contains(&h) {
            prefs.max_height = h;
        }
    }
    prefs
}

pub fn serialize_prefs(prefs: &Prefs) -> String {
    format!(
        "max_width={}\nmax_height={}\nlanguage={}\ntheme={}\narchive_format={}\nimage_format={}\n",
        prefs.max_width,
        prefs.max_height,
        prefs.language.code(),
        prefs.theme.key(),
        prefs.default_archive_format.key(),
        prefs.default_image_format.key(),
    )
}

pub fn load_prefs(path: &Path) -> Prefs {
    match fs::read_to_string(path) {
        Ok(content) => {
            let mut prefs = parse_prefs(&content);
            // Detect once at load when the file carries no explicit
            // language (NR2-14); parse_prefs itself stays pure.
            let has_language = content.lines().any(|line| {
                line.trim().split_once('=').is_some_and(|(k, v)| {
                    k.trim() == "language" && Language::from_code(v.trim()).is_some()
                })
            });
            if !has_language {
                prefs.language = i18n::detect_system_language();
            }
            prefs
        }
        Err(_) => Prefs {
            language: i18n::detect_system_language(),
            ..Prefs::default()
        },
    }
}

pub fn save_prefs(path: &Path, prefs: &Prefs) -> anyhow::Result<()> {
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(serialize_prefs(prefs).as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|err| err.error)?;
    #[cfg(unix)]
    if let Ok(dir) = fs::File::open(parent) {
        let _ = dir.sync_all();
    }
    Ok(())
}
