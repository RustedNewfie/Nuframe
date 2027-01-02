# Nuframe - Comic Optimizer

<p align="center">
  <img src="assets/banner.png" alt="Nuframe - Comic Optimizer banner" width="100%">
</p>

<p align="center">
  <a href="#features">Features</a> · <a href="#documentation">Documentation</a> · <a href="#requirements-and-building-on-macos-windows--linux">Build</a>
</p>

<p align="center">
  <a href="https://github.com/RustedNewfie/Nuframe/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/RustedNewfie/Nuframe/ci.yml?style=flat-square&label=CI&color=black" alt="CI"></a> <a href="https://github.com/RustedNewfie/Nuframe/releases/latest"><img src="https://img.shields.io/github/v/release/RustedNewfie/Nuframe?style=flat-square&label=release&color=black" alt="Latest release"></a> <a href="https://github.com/RustedNewfie/Nuframe/releases"><img src="https://img.shields.io/github/downloads/RustedNewfie/Nuframe/total?style=flat-square&label=downloads&color=grey" alt="Downloads"></a> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black?style=flat-square" alt="License: MIT"></a> <img src="https://img.shields.io/badge/Rust-1.95%2B-black?style=flat-square" alt="Rust"> <img src="https://img.shields.io/badge/macOS%20%7C%20Windows%20%7C%20Linux-grey?style=flat-square" alt="macOS, Windows, Linux"> <img src="https://img.shields.io/badge/i18n-44_languages-black?style=flat-square" alt="44 languages">
</p>

A native **macOS, Windows 11/10 & Linux** desktop GUI written in Rust (`eframe`/`egui`), designed as a companion to [Nuflow](https://github.com/RustedNewfie/Nuflow) and [Nufolio](https://github.com/RustedNewfie/Nufolio). Batch-optimize `.cbz`, `.cbr`, `.cb7`, and `.cbt` comic book archives for e-readers: queue comics via button, drag-and-drop, or your file manager's **Open With** menu (Finder on macOS; command-line paths on Windows/Linux, and also when launched from a terminal on macOS), re-encode pages as **JPEG**, **WebP** (lossy or lossless), or **PNG**, proportionally resize them (default **800 × 1280 px**), flatten nested folders to the archive root, scrub OS junk and non-image files, and export as `.cbz` (ZIP (Stored pages, DEFLATE-9 text/XML)), `.cbr`, `.cb7` (7z), or `.cbt` (tar) — all non-destructively, with a safe dry-run **Preview** before you convert.

> **v0.4.0 in development (latest published release: v0.3.0, 2027-01-02):** Two-column E-Ink desktop GUI matching the web preview (top bar unchanged, 44-language layout parity), CLI / "Open With" hardening (CB7 (7z) and CBT (tar) support alongside CBZ/CBR landed in v0.0.3), bounded parallel deterministic page conversion, hardened `rar`/`unrar`/`bsdtar` handling and atomic noclobber writes, overflow-safe header scanning, single-pass localized error templates, `LogKind::Warning` console contrast, web-preview parity, 7 nightly-only fuzz targets, and expanded tests (163 Rust integration + library unit tests + 31 preview). See [USER_GUIDE.md](USER_GUIDE.md) for usage instructions and [CHANGELOG.md](CHANGELOG.md) for release notes.

## Features

- **E-Ink Reader GUI & Dual Themes (from Nuflow):**
  - **Paper (Light)** *(default)*: `#FFFFFF` canvas, `#000000` ink, zero corner rounding, 1px hairline borders, inverted solid CTAs.
  - **Inverted (Dark)**: `#000000` canvas, `#FFFFFF` ink, zero corner rounding, 1px hairline borders, inverted solid CTAs.
  - Persisted in `settings.cfg` alongside default dimensions and language.
- **Batch Queue & Selectable Output Format:**
  - Responsive two-column E-Ink card layout (stacks cleanly below `760px` width): **Comic queue** card with full-width dashed drop zone (archive name, cached file size, and bordered Remove button) and footer **Preview**/**Convert** (or progress bar/**Cancel**) controls above an expanding **Console** card, paired with an **Optimization options** sidebar (3-column **Image format** grid, 2×2 **Output archive** grid, dynamic format captions).
  - Add one or many `.cbz`/`.cbr`/`.cb7`/`.cbt` archives via button or drag-and-drop into the queue; dropping files while the About/Settings dialog is open shows a localized notice to close the dialog first instead of silently ignoring the drop, and queue removal/clearing supports single-step undo.
  - **Open With / command line:** on macOS, Finder **Open With → Nuframe** queues comics whether Nuframe is already running or cold-launched (files arriving during a batch or modal dialog are buffered until idle); on Windows the installer offers an optional "Register Nuframe in the Open With menu" task that never changes extension defaults, and comic paths passed on the command line (Windows/Linux "Open With", or a macOS terminal launch) start in the queue. Duplicate and unsupported paths are reported in the log.
  - **JPEG** *(default)* — quality `80`, alpha composited over white.
  - **WebP** — lossy quality `80` or optional lossless encoding.
  - **PNG** — lossless encoding (`gray8`/`LA8`/`RGB8`/`RGBA8`, Best compression).
  - Optional **4-level E-Ink grayscale** *(off by default)* quantizes luminance to exact levels `0, 85, 170, 255` while preserving alpha; pair with **Lossless WebP** or **PNG** to preserve exact values.
- **Proportional Resizing & Persistent Defaults:**
  - Defaults to **800 px max width × 1280 px max height**; smaller images stay untouched.
  - Enforced bounds (**240–4,320 px** width, **320–7,680 px** height) with live validation prompts.
  - Defaults, language, and theme persist in `settings.cfg`.
- **Archive Cleanup & Flattening:**
  - Moves page images out of nested sub-folder(s) directly to the root of the archive with case-insensitive collision-free naming.
  - Toggleable removal of OS junk (`.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`) and non-image trash files.
- **Selectable Archive Container:**
  - Export as **`.cbz`** (ZIP (Stored pages, DEFLATE-9 text/XML)), **`.cbr`** (uses the system `rar` CLI when installed; otherwise writes ZIP with the `.cbr` extension, which modern comic readers open transparently), **`.cb7`** (real 7z via pure-Rust `sevenz-rust2`), or **`.cbt`** (real tar). Input containers are detected by magic bytes, so a misnamed archive still opens.
  - Non-destructive output: saves into the user-selected output folder without overwriting existing files (auto-suffixing `-1`, `-2`, ... on collisions).
- **Safe Dry-Run Preview & Copyable Console:**
  - Runs the full pipeline in `tempfile` temporary storage without writing output files, reporting compact filename-only changes (`orig→new MB (% saved)`), non-zero cleanup counts, and a bold batch efficiency summary (`<success> out of <total> successfully converted - Saved <saved MB> (<% saved>)`).
  - Console text is selectable via mouse or `Cmd+A` / `Cmd+C`.
- **44-Language UI & Flag Picker (from Nuflow):**
  - Supports all 44 Nuflow languages with automatic OS/browser locale detection (on macOS, the global `AppleLanguages`/`AppleLocale` preferences via `defaults read -g`, since Finder launches inherit no `LC_*`/`LANG` environment; the bundle declares all 44 languages in `CFBundleLocalizations`), native-script dropdown with painted vector flags, hover tooltips, live macOS menu refresh, and `settings.cfg` persistence.
- **Custom Newfoundland Dog Icon & Native Integration:**
  - 512×512 monochrome line-art icon depicting a fluffy Newfoundland dog with its paws on a stack of comics (`assets/icon.png`), macOS `.icns`, and 7-resolution Windows `assets/icon.ico` embedded via `build.rs`.
  - Native macOS menu bar via `muda` (app menu with `About`, `Settings…`, and Quit, plus **File → Add comics…**).
  - Nufolio-style About dialog (560pt, full "About Nuframe - Comic Optimizer" title, version with MIT License, localized description, companion-app links to Nuflow/Nufolio) with `RustedNewfie.github.io`, `RustedNewfie@iCloud.com`, `Lucide Icons (ISC)`, `Made with ♥ by RustedNewfie`, and a "Star Nuframe on GitHub" button (financial support is never expected; a star helps more people discover Nuframe); font registration and web-preview typography match Nufolio exactly (Bitter Pro + DejaVu).

## Archive and image handling

The optimizer rewrites each comic archive page by page:

1. Pages are decoded from the source `.cbz`/`.cbr`/`.cb7`/`.cbt` (container detected by magic bytes), proportionally resized with Lanczos3 to fit the configured maximum dimensions (smaller images are left untouched), and re-encoded as JPEG (alpha composited over white), WebP (lossy or lossless), or PNG; optional 4-level E-Ink grayscale quantizes luminance to `0, 85, 170, 255` before encoding.
2. Nested sub-folders are flattened to the archive root with case-insensitive collision-free renaming, so duplicate page names from different folders never overwrite each other.
3. OS junk (`.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`) and non-image files are scrubbed when the cleanup toggles are on.
4. The output archive is written as `.cbz` with ZIP (Stored pages, DEFLATE-9 text/XML), as `.cbr` via the system `rar` CLI when available (otherwise ZIP with the `.cbr` extension), as `.cb7` (7z/LZMA2), or as `.cbt` (tar, GNU header for long filenames, zeroed mtimes).
5. Corrupt pages are skipped and reported in the log (localized) instead of aborting the archive; the archive fails only when zero pages convert. EXIF orientation is applied so pages appear as authored; animated GIF/PNG/WebP and multi-page TIFF pages convert from the first frame/page with a warning. **Color handling:** embedded ICC profiles are not preserved — pixels are treated as sRGB, CMYK JPEGs are converted to RGB by the decoder, and output carries no ICC profile; a warning is logged when an ICC profile is dropped.
6. Output is non-destructive: results land in the chosen output folder with `-1`, `-2`, ... suffixes instead of overwriting existing files, and **Preview** runs the identical pipeline in temporary storage first.

## Download & install

**macOS (recommended) — Homebrew:**

```sh
brew install --cask rustednewfie/tap/nuframe
```

The cask removes the quarantine attribute from the installed app, so there is no Gatekeeper prompt on first launch. Nuframe is still ad-hoc signed and not notarized; Homebrew does not change that.

Pre-built artifacts are also published on the [Releases page](https://github.com/RustedNewfie/Nuframe/releases/latest) (15 files per release: 7 binaries — 3 macOS `.dmg`, Windows setup `.exe` + portable `.zip`, and 2 Linux `.AppImage` — plus per-file `*.sha256` checksums and `SHA256SUMS.txt`; verify downloads against them). Artifact names carry the release version, e.g. `Nuframe-<version>-universal.dmg`. See [USER_GUIDE.md](USER_GUIDE.md#1-installation--launching-macos-windows--linux) for per-platform steps.

- **macOS (DMG alternative, ad-hoc signed):** drag **Nuframe.app** into **Applications**. If Gatekeeper blocks the first launch, on macOS 15+ open **System Settings → Privacy & Security** and click **Open Anyway** (right-click → **Open** no longer bypasses Gatekeeper), or run `xattr -dr com.apple.quarantine /Applications/Nuframe.app` in Terminal.
- **Windows (unsigned):** if SmartScreen warns, click **More info** → **Run anyway**. The setup installer offers an optional "Open With" registration task that never changes extension defaults.
- **Linux:** `chmod +x Nuframe-<version>-linux-<arch>.AppImage`, then launch it.

## Requirements and building on macOS, Windows & Linux

### macOS
- **macOS** 11.0+ (Apple Silicon or Intel)
- **Xcode Command Line Tools:** `xcode-select --install`
- **Rust toolchain:** [https://rustup.rs](https://rustup.rs) (1.95+, per `rust-version` in `Cargo.toml`; `eframe`/`egui` 0.38 require Rust 1.95; CI and release builds require a committed `Cargo.lock` for `--locked` builds — run `cargo generate-lockfile` once locally if it is missing)
- **Bundled font & E-Ink icon assets:** `assets/BitterPro-Bold.ttf`, `assets/BitterPro-Regular.ttf`, `assets/DejaVuSans.ttf` (`assets/FONT-LICENSE.txt`), monochrome Lucide PNG icons in `assets/icons/` (`assets/LUCIDE-LICENSE.txt`), `assets/icon.png` (macOS), and `assets/icon.ico` (Windows) are embedded at compile time.

```sh
git clone https://github.com/RustedNewfie/Nuframe.git
cd Nuframe
cargo run --release
```

To build three ad-hoc signed macOS `.dmg` disk images in `dist/`:
- `dist/Nuframe-0.4.0-universal.dmg` (`arm64` + `x86_64`)
- `dist/Nuframe-0.4.0-apple-silicon.dmg` (`arm64`)
- `dist/Nuframe-0.4.0-intel.dmg` (`x86_64`)

```sh
bash scripts/build-universal.sh
```

The build prints each architecture, cargo's per-crate `Compiling`/`Finished` lines for each architecture, the ad-hoc signing step, and every binary/DMG path with its size and SHA-256, while suppressing `hdiutil` deprecation warnings and other tool chatter. Set `VERBOSE=1` (e.g. `VERBOSE=1 bash scripts/build-universal.sh`) to see the full output of every tool.

### Windows 11 / 10 (x64)
- **Windows 11 or 10 (x64)** with **Visual Studio Build Tools** ("Desktop development with C++", provides `rc.exe` for `build.rs`)
- **Rust toolchain:** [https://rustup.rs](https://rustup.rs) (1.95+, `x86_64-pc-windows-msvc`)
- **Inno Setup 6:** `choco install innosetup` (or from [jrsoftware.org](https://jrsoftware.org/isinfo.php))

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1
```

This builds the Windows x64 portable archive `dist\Nuframe-0.4.0-windows-x64-portable.zip` and runs Inno Setup against `installer/windows/nuframe.iss` to produce `dist\Nuframe-0.4.0-windows-x64-setup.exe`.

### Linux (`x86_64` & `aarch64` AppImage)
- **Ubuntu 22.04+ / Debian 12+ / Fedora / Arch / Raspberry Pi OS (64-bit)** with X11 or Wayland + OpenGL/EGL
- **System development libraries (for building from source):** `libgtk-3-dev`, `libxkbcommon-dev`, `pkg-config`, `desktop-file-utils`, `file` (and `curl` for `appimagetool`)
- **Rust toolchain:** [https://rustup.rs](https://rustup.rs) (1.95+, `--locked` build against `Cargo.lock`)

```sh
sudo apt-get update && sudo apt-get install -y libgtk-3-dev libxkbcommon-dev pkg-config desktop-file-utils file
bash scripts/build-appimage.sh
```

This builds the Linux `.AppImage` for the host architecture (`x86_64` or `aarch64`): `dist/Nuframe-0.4.0-linux-x86_64.AppImage` or `dist/Nuframe-0.4.0-linux-aarch64.AppImage`, using the Freedesktop entry `installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.desktop` and AppStream metadata `installer/linux/io.github.rustednewfie.nuframe-comic-optimizer.metainfo.xml`.

Release artifacts:
- `dist/Nuframe-0.4.0-universal.dmg` (macOS `arm64` + `x86_64`)
- `dist/Nuframe-0.4.0-apple-silicon.dmg` (macOS `arm64`)
- `dist/Nuframe-0.4.0-intel.dmg` (macOS `x86_64`)
- `dist/Nuframe-0.4.0-linux-x86_64.AppImage` (Linux `x86_64`)
- `dist/Nuframe-0.4.0-linux-aarch64.AppImage` (Linux `aarch64`)
- `dist/Nuframe-0.4.0-windows-x64-setup.exe` (Windows 11/10 x64 Installer)
- `dist/Nuframe-0.4.0-windows-x64-portable.zip` (Windows 11/10 x64 Portable)

## Unit and regression tests

The codebase includes **163 standalone integration tests** across 11 functional files in `tests/` (2 marked `#[ignore]`), plus library unit tests in `src/app/batch.rs`, `src/imaging.rs`, and (macOS-only) `src/macos_open.rs`, **31 web-preview tests**, and a CC0 sample corpus (5 `.cbz` + 1 ZIP-backed `.cbr`) in `tests/corpus/`:

- `tests/archive_tests.rs` (38 tests): OS junk detection, junk scrubbing + nested-folder flattening without collisions, case-insensitive unique root/dir naming, non-destructive output paths, `persist_noclobber` refusal & sequential suffixes, `copy_file_noclobber` error cleanup & existing-file preservation, trailing separator helper, isolated `bsdtar` fallback on `unrar` failure (Unix), path traversal & ZIP decompression size limits, encrypted ZIP `EncryptedArchive` mapping, Unix symlink & FIFO rejection, directory depth cap, `enforce_listing_limits_filtered` validation, `prepare_rar_staging_entries` sanitization + `[`/`]`/`#`/`;` metacharacter + file/dir collision rejection, truncated RAR listing rejection, `parse_bsdtar_listing` UTF-8/space guards, missing-file `Open` error context, trailing-space preservation in `unrar` listings, refusal of empty/unsized `bsdtar` listings without extracting, name pre-filter memory ceiling (`NR-06`), cancellable ZIP/7z/tar readers and writers, ZIP symlink & non-UTF-8 ZIP/tar entry rejection, typed `DuplicateEntry` checks across CBZ/CB7/CBT, entry helpers, magic-detection edge cases (including GNU tar), and reproducible ZIP output.
- `tests/rar_tests.rs` (13 tests, 1 ignored): RAR listing parsers (`unrar`/`bsdtar`, including symbolic links, invalid sizes, `Folder`, block/socket modes, trailing-space preservation, and short lines) + pre-extraction caps (including `TooManyEntries` and empty-name directory), mode-only `bsdtar` link detection, bomb-listing rejection before extraction, extraction pipe-overflow fail-closed without fallback, hanging-extractor timeout kill, Unix hard-link rejection, unsized `unrar` listing refusal with `bsdtar` fallback, disk-quota watchdog kill, extraction count-mismatch rejection, `PATH` tool resolution excluding cwd/relative entries, and ignored generated RAR4/RAR5 fixtures (require system `unrar`/`bsdtar`).
- `tests/imaging_tests.rs` (29 tests): 4-level E-Ink grayscale quantization (RGBA8/LumaA8/RGB8/Luma8) preserving alpha, `is_convertible_image` and `decode_image_with_limits`, resize leaving smaller images untouched, JPEG compositing transparency onto white (including `ImageLumaA8` fast path), gray RGB8/Luma8 PNG compaction to `gray8`, corrupt animated GIF warning suppression, WebP quality clamping, non-finite quality sanitization, truncated WebP `VP8X` rejection, self-looping TIFF IFD termination, Luma8 WebP encoding with exact integer JPEG alpha math, EXIF orientation, animated/multi-page detection (WebP `ANIM`/`ANMF`/static `VP8X`, PNG `IDAT` before `acTL`, `GIF87a`, big-endian 2-IFD TIFF) + header overflow/negative bounds, per-page cancel/progress + dynamic work-stealing, `plan_conversion_chunk` high-res batching & huge-page clamping, worker-count bounds, parallel & chunked determinism, and mislabeled EXR skip handling.
- `tests/pipeline_tests.rs` (14 tests): dry-run (`output_path = None`, estimated size without writing, `ComicInfo.xml` preserved detail) and convert flattening/scrubbing while preserving the source archive, cross-extension filename collision handling, non-default toggle preservation, corrupt archive/image errors, corrupt-page skip/report (failing only at zero convertible pages), fail-fast output-directory writability probing, pre-probed pipeline execution, typed `SourceNotFile`/`OutputNotWritable`/`ArchiveEmpty`/`Cancelled` handling, and end-to-end conversion.
- `tests/types_tests.rs` (17 tests): spec defaults, dimension bounds enforcement, theme/format alias & helper checks (`mime_type`, `is_dark`, `label`), comic extension and path-traversal guards (including `conin$`/`conout$`/`clock$`, space-padded reserved stems, and bidi/zero-width Unicode chars), `ArchiveEntry` ↔ `Entry` conversions, `Stats::push_warning`/`record_warning`/`finish_warnings` capping/truncation/idempotency/details, `settings.cfg` prefs round-trip, disk persistence with invalid-value/language fallbacks, atomic `save_prefs` overwrite + `persist_prefs` validation errors, Linux `XDG_CONFIG_HOME` validation (Unix), atomic `save_and_commit_settings` rollback on failure, preview default-dimension parity, and pure-English `Prefs::default()`/`parse_prefs`.
- `tests/app_tests.rs` (20 tests): bundled assets/Lucide icons/licenses presence (via `CARGO_MANIFEST_DIR`), compact console filename/batch-summary formatting (including `⚠` warning parity when `issues > 0`), `LayoutJob` styling & UTF-8 bounds safety, 2,000-line log cap, localized `MenuLabels` across all 44 languages, queue dedup/remove/reset/bounded-add/size-refresh, WCAG AA contrast checks (including `LogKind::Warning`), `is_cancelled_error` matching, and `add_paths_counted` unsupported-file reporting.
- `tests/i18n_tests.rs` (5 tests): all 44 Nuflow languages verified with unique codes, non-empty localized UI/tooltip/extra strings (`batch_unsupported_drop` & format tooltips) & batch summaries, locale alias resolution, macOS `AppleLanguages`/`AppleLocale` plist parsing, bundle `CFBundleLocalizations` declaration in `scripts/build-universal.sh`, and Rust↔preview language code parity.
- `tests/error_tests.rs` (5 tests): all 30 typed `NuframeError` variants localized across all 44 languages with matching English `Display`, `is_warning()` classification truth table, single-pass placeholder substitution, `HeightNotNumber`/`HeightOutOfRange` validation, and per-archive warning cap with truncation summary and skipped-page reasons.
- `tests/property_tests.rs` (3 tests): `proptest` property tests for `is_safe_archive_path` (traversal, reserved, control chars, ADS) and `natural_cmp` antisymmetry/reflexivity.
- `tests/cb7_cbt_tests.rs` (14 tests): CB7/CBT write+read round-trips, GNU-tar long-filename round-trip, noclobber suffixes, in-code 7z/tar fixtures with junk filtering (including oversized tar junk skip) + solid-block skipped byte cap (verifying drained empty placeholders), magic-over-extension routing, per-entry/total caps, unsafe-path and tar symlink/hard-link rejection, format key/prefs round-trips, and pipeline CB7→CBZ / CBT→CB7 conversion.
- `tests/corpus_tests.rs` (5 tests, 1 ignored): corpus inventory and license docs, nested-junk flattening/collision/scrubbing, alpha + E-Ink grayscale level preservation with PNG and lossless WebP plus JPEG white-compositing, mixed-format `.webp` decoding/flat/small/empty/dry-run and `.cbr` fixtures, and an optional ignored external corpus dry-run (`NUFRAME_CORPUS_DIR=/path/to/comics cargo test --test corpus_tests -- --ignored --nocapture`, read-only).

GitHub Actions (`.github/workflows/ci.yml`) runs these checks automatically alongside the multi-platform build matrix (full Rust suite on macOS/Windows; Linux runs a release-profile suite with `--lib` plus all 10 non-`proptest` integration files in `tests/`, keeping `property_tests` macOS/Windows-only, plus the web-preview and Security Audit jobs); Dependabot (`.github/dependabot.yml`) proposes weekly Cargo/npm/GitHub Actions updates. Patch updates auto-merge after green CI (`.github/workflows/dependabot-auto-merge.yml`); minor/major updates are reviewed manually. A nightly macOS-only build (`.github/workflows/nightly-macos.yml`, 02:30 UTC) stores the DMGs as non-public artifacts for 30 days, and a release can promote them via the `macos_run_id` input instead of rebuilding on a macOS runner (same commit only).

Run checks locally before creating release `v0.4.0`:

```sh
cargo fmt --check
cargo check --locked --all-targets
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
bash scripts/check-version-sync.sh
```

## Safety and known limitations

- Nuframe never modifies the source archives; optimized comics are written to the chosen output folder, with `-1`, `-2`, ... suffixes instead of overwriting existing files. **Preview** runs the full pipeline in temporary storage before anything is written.
- `.cbr` output uses the system `rar` CLI when installed; without it, Nuframe writes ZIP data with the `.cbr` extension, which modern comic readers open transparently but strict RAR-only tools may reject.
- Re-encoding pages as JPEG or lossy WebP is lossy; choose **PNG** or **Lossless WebP** to preserve exact pixels (including exact 4-level E-Ink grayscale values).
- DRM-protected comics are unsupported.
- Encrypted (password-protected) `.cbz` and `.cb7` archives are rejected with a clean error; generic `.zip`/`.rar`/`.7z`/`.tar` files are not accepted — rename comic archives to `.cbz`/`.cbr`/`.cb7`/`.cbt` (contents are detected by magic bytes).
- RAR (`.cbr`) reading lists the archive first and enforces entry-count/size/path/link caps before extraction (unsized listings refused, trailing spaces preserved), extracts under a disk quota (listed total + 16 MiB slack, polled every 250 ms and watchdog-killed), fails closed on pipe overflow/truncation/incomplete output, rejects listing/extraction count mismatches, and times out the external `unrar`/`bsdtar` tools; archives whose listing declares oversized or link entries are rejected without extracting. ZIP symlink entries and non-UTF8 entry names are rejected, reserved/space-padded/bidi-invisible path names are rejected uniformly, and solid-7z skipped junk entries are drained to `io::sink()` under the `4× max_total_bytes` cap. External tools are resolved from PATH excluding the current directory with a whitelisted environment. Cancellation is checked per archive entry on ZIP/7z/tar read/write and per page during conversion; page conversion applies bounded chunks incrementally to bound peak RAM.

## Repository structure

```text
Nuframe/
├── .github/
│   ├── workflows/
│   │   ├── ci.yml            # macOS/Windows/Linux (x86_64/aarch64) Rust CI + web preview + Security Audit
│   │   ├── release.yml       # Release workflow (3 macOS DMGs + Windows Setup/ZIP + 2 Linux AppImages; optional macos_run_id nightly promotion)
│   │   ├── nightly-macos.yml # Nightly macOS-only DMG build, non-public artifacts kept 30 days
│   │   └── dependabot-auto-merge.yml # Auto-merges Dependabot patch updates after green CI
│   └── dependabot.yml        # Weekly Cargo/npm/GitHub Actions dependency updates
├── .cargo/audit.toml         # cargo-audit config (no ignores; zbus 5.19.3 fixes RUSTSEC-2026-0752)
├── build.rs                  # Windows-only icon/VERSIONINFO resource embedder (rc.exe / windres)
├── index.html                # Web preview entry page
├── vite.config.ts            # Web preview Vite config (tsconfig.json alongside)
├── public/                   # Web preview static assets (icon.png, fonts/)
├── Cargo.toml                # Defines [lib] nuframe_comic_optimizer + [[bin]] nuframe-comic-optimizer
├── Cargo.lock                # Pinned Rust dependencies for reproducible builds (generate locally if missing)
├── package.json              # Web preview dependencies & scripts (version synced with Cargo.toml)
├── package-lock.json         # Pinned preview dependencies for `npm ci`
├── CHANGELOG.md
├── LICENSE
├── README.md
├── SKILL.md
├── USER_GUIDE.md             # End-user guide for batch-optimizing CBZ/CBR/CB7/CBT comics, formats, and themes
├── assets/
│   ├── icons/                      # Monochrome Lucide E-Ink PNG icons
│   ├── LUCIDE-LICENSE.txt          # Lucide Icons ISC attribution & notice
│   ├── BitterPro-Bold.ttf          # Bold E-Ink slab-serif font for headings & CTAs (bundled, SIL OFL 1.1)
│   ├── BitterPro-Regular.ttf       # Primary E-Ink slab-serif UI font (bundled, SIL OFL 1.1)
│   ├── DejaVuSans.ttf              # Secondary Unicode fallback & monospace UI font (bundled)
│   ├── FONT-LICENSE.txt            # Bitter Pro (SIL OFL 1.1) & Bitstream Vera / DejaVu license
│   ├── banner.png                  # README banner & social preview (1280x420, Nuflow/Nufolio template)
│   ├── dmg_background.png          # Monochrome E-Ink macOS DMG installer background
│   ├── icon.ico                    # Multi-res Windows icon (embedded via build.rs)
│   └── icon.png                    # Default macOS/Linux bundle & window icon (Line-Art Squircle, 512x512)
├── installer/
│   ├── linux/
│   │   ├── io.github.rustednewfie.nuframe-comic-optimizer.desktop     # Freedesktop .desktop entry for Linux AppImage
│   │   └── io.github.rustednewfie.nuframe-comic-optimizer.metainfo.xml # AppStream metadata for Linux AppImage
│   └── windows/
│       └── nuframe.iss             # Inno Setup 6 x64 installer script
├── scripts/
│   ├── build-appimage.sh           # Linux AppImage builder (x86_64 & aarch64)
│   ├── build-universal.sh          # macOS E-Ink .dmg builder
│   ├── build-windows.ps1           # Windows x64 Setup .exe + portable .zip builder
│   └── check-version-sync.sh       # Cross-file version sync guard run in CI
├── fuzz/                       # Separate nightly-only cargo-fuzz workspace (7 targets)
├── src/
│   ├── lib.rs                      # Library crate root exposing modules for binary & standalone tests
│   ├── App.tsx / main.tsx / index.css # Web preview React entry + styles
│   ├── main.rs                     # Thin launcher delegating to app::run()
│   ├── error.rs                    # Typed localizable NuframeError (single-pass {token} substitution)
│   ├── app/                        # Modularized egui GUI (mod.rs, console.rs, theme.rs, dialogs.rs, flags.rs)
│   ├── types.rs                    # AppTheme, OutputFormat, ArchiveFormat, Settings & prefs persistence
│   ├── menu.rs                     # Localized macOS native menu (About/Settings)
│   ├── macos_open.rs             # macOS Finder "Open With" Apple Event handler (objc2, macOS-only)
│   ├── archive.rs                  # CBZ/CBR/CB7/CBT reading/writing, junk scrubbing, flattening, natural sort
│   ├── imaging.rs                  # Lanczos3 resize, JPEG/WebP/PNG encoding, 4-level E-Ink grayscale, work-stealing pool
│   ├── pipeline.rs                 # Dry-run tempfile & non-destructive batch runner
│   ├── i18n/                       # 44-language UI localization + locale auto-detection
│   └── preview/                    # Interactive web preview (React + Vite + Tailwind)
└── tests/
    ├── app_tests.rs                # Bundled assets/licenses, console/log cap, queue & WCAG contrast tests
    ├── archive_tests.rs            # Junk filtering, flattening, cancellation, symlink/non-UTF8 & reproducibility tests
    ├── cb7_cbt_tests.rs            # CB7/CBT round-trips, GNU tar long names, caps & security tests
    ├── corpus_tests.rs             # CC0 sample corpus round-trip tests (tests/corpus/)
    ├── error_tests.rs              # Typed error localization, single-pass templates & warning cap tests
    ├── i18n_tests.rs               # 44-language schema, locale alias & preview parity tests
    ├── imaging_tests.rs            # Grayscale, EXIF, headers, worker bounds, determinism & EXR skip tests
    ├── pipeline_tests.rs           # Dry-run/estimate, corrupt-page skip, output probe & end-to-end tests
    ├── property_tests.rs           # proptest properties for archive path safety & natural sort
    ├── rar_tests.rs                # RAR listing/caps/timeouts/quota, tool resolution & RAR4/5 fixtures
    ├── types_tests.rs              # Defaults, bounds, aliases, traversal guards, prefs & preview parity tests
    └── corpus/                     # CC0 sample comics + CORPUS.md / LICENSE-CORPUS.md
```

## Documentation

- [USER_GUIDE.md](USER_GUIDE.md) — End-user guide for batch-optimizing CBZ/CBR/CB7/CBT comics, formats, and themes.
- [CHANGELOG.md](CHANGELOG.md) — Version history and release notes.
- [SKILL.md](SKILL.md) — Architecture, conventions, and contributor/agent reference.
- [fuzz/README.md](fuzz/README.md) — Nightly-only cargo-fuzz targets.
- [tests/corpus/CORPUS.md](tests/corpus/CORPUS.md) — CC0 sample comic test corpus.

## License

**Nuframe - Comic Optimizer** is licensed under the [MIT License](LICENSE) — © RustedNewfie (`RustedNewfie@iCloud.com`).

The bundled `assets/BitterPro-Regular.ttf` and `assets/BitterPro-Bold.ttf` fonts are licensed under the **SIL Open Font License, Version 1.1**, and `assets/DejaVuSans.ttf` is distributed under the permissive Bitstream Vera / DejaVu Fonts license; see [`assets/FONT-LICENSE.txt`](assets/FONT-LICENSE.txt).

Desktop GUI icons in `assets/icons/` are sourced from **Lucide Icons** ([lucide.dev](https://lucide.dev)) under the **ISC License**; see [`assets/LUCIDE-LICENSE.txt`](assets/LUCIDE-LICENSE.txt).

## Author

- Website: [RustedNewfie.github.io](https://RustedNewfie.github.io)
- Contact: [RustedNewfie@iCloud.com](mailto:RustedNewfie@iCloud.com)

Made with ❤️ by RustedNewfie
