# Changelog

All notable changes to **Nuframe - CBR/CBZ Comic Optimizer** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- Linux CI jobs run a slim test suite again: `cargo test --locked --release` after the AppImage build (reusing the warm shared-key cache instead of a cold debug compile), covering 8 of 10 integration-test files (57 of 76 tests: types, i18n, archive, imaging, pipeline, app, audit Wave 3, CB7/CBT). The heaviest files — `corpus_tests` (bundled-archive end-to-end) and `audit_wave2_tests` (proptest dev-dependency tree, RAR fixtures) — remain macOS/Windows-only, as do clippy/check.

## [0.0.3] - Unreleased

### Added
- CB7 (7z) and CBT (tar) as input and output formats alongside CBZ/CBR: magic-byte container detection (ZIP → 7z → tar ustar, extension fallback incl. v7 tar), pure-Rust `sevenz-rust2` and `tar` readers/writers with the same entry/total/count caps, NR-06 name pre-filter, unsafe-path and link-entry rejection, and atomic noclobber writes as ZIP/RAR. Encrypted 7z archives fail with a clean error. GUI file filter and format selector, 44-language strings, and the web preview cover all four formats; 10 new integration tests in `tests/cb7_cbt_tests.rs`.


### Changed
- Audit Wave 3 (NR-06/10/17): OS-junk and non-image entries are filtered by name before their bytes are read (ZIP and extracted RAR alike), so junk payloads never enter RAM or count against archive caps while scrub statistics still count them; grayscale/JPEG/WebP encoding avoids forced RGBA copies for already-RGB/RGBA/luma pages. Page conversion runs on a bounded worker pool (≤4 workers, steered down for very large pages by a 256 MiB in-flight budget) with deterministic output — target names, warnings, and statistics are applied in original page order regardless of completion order. Rust↔preview parity tests pin the 44 language codes and default dimensions across `src/i18n` and `src/preview`, and the console log is capped at 2,000 lines.

### Fixed
- Linux aarch64 CI/release jobs now run on `ubuntu-22.04-arm` (matching Nuflow/Nufolio, AppImage glibc floor 2.35) and share the Rust build cache between CI and release via `shared-key: linux-${{ matrix.arch }}` with `cache-on-failure: true`, so a timed-out cold run still seeds the cache for the next attempt. Linux gates are slimmed: CI and release Linux jobs build only the AppImage (plus `cargo fmt --check` once on x86_64 in CI), with `cargo test`/clippy/check gating on the macOS and Windows jobs instead, and Linux jobs cap at `timeout-minutes: 40`. Previously the release job always started cold and repeatedly lost its runner (~48–52 min) during the fmt/check/test/clippy triple-pass compile.
- macOS menu accelerators compile against muda 0.22.3 (`Accelerator::new` takes `Modifiers` directly; `SUPER` replaced by `META`).
- Audit Wave 2 (NR-01/05/07/08/11/14): RAR extraction is bounded before it starts — `unrar lt`/`bsdtar -tvf` listings are checked for entry count, per-entry/total uncompressed size, unsafe paths, and link entries before any byte is extracted; listing/extraction/`rar` staging run under wall-clock timeouts with kill-on-expiry; extracted files are canonical-path verified inside the temp dir and hard links are rejected. Corrupt pages are skipped and reported as localized warnings instead of aborting the archive (failure only when zero pages convert). EXIF orientation is applied, animated GIF/PNG/WebP and multi-page TIFF convert from the first frame/page with a warning, and dropped ICC profiles are reported (pixels treated as sRGB). Cancel is checked per page, mutating controls lock during a batch, progress shows archive + page counts, and the worker thread is joined. Core errors are typed (`NuframeError`) and rendered in all 44 languages. Added `proptest` property tests (path predicate, natural sort), generated stored RAR4/RAR5 fixtures (extracted when a system `unrar`/`bsdtar` exists), `fuzz/` cargo-fuzz targets (path predicate, ZIP reader, image decoder; separate workspace, nightly-only), and an informational coverage CI job.

### Fixed
- Audit Wave 1 (NR-02/03/04/09/12/13/15/16): zero-page archives now fail without writing an empty output; pages use natural numeric ordering (`2.jpg` before `10.jpg`); `ComicInfo.xml` is preserved at the root by default; ZIP entries store already-compressed JPEG/WebP/PNG pages (DEFLATE-9 kept for text/XML) and PNG uses Best compression with gray8/LA8/RGB8 when alpha allows; the output folder is shown with a reset-to-source control, queue items can be removed individually, and queue dedup is canonical (44-language strings); GitHub Actions are SHA-pinned, CI declares `permissions: contents: read` and runs `cargo audit`/`npm audit`; duplicate/case-variant entries are deduped in all modes and Windows reserved/ADS/trailing-dot names are rejected; disabled/success text meets WCAG AA 4.5:1 contrast and dimension/quality controls are label-associated for AccessKit.

### Changed
- Bumped version to 0.0.3 across Cargo/package manifests and lockfiles, installer metadata, documentation, web preview, and the DMG background.
- Tightened `.github/workflows/ci.yml` preview CI to require `package-lock.json` (`npm ci` only) and run both `src/preview/nuframeEngine.test.ts` and `src/preview/i18n.test.ts` with `npx --no-install` (NF-16).
- Added 5 Rust regression tests covering `ensure_trailing_separator`, `copy_file_noclobber` error cleanup, isolated `bsdtar` fallback extraction, Linux `XDG_CONFIG_HOME` validation, and atomic Settings save commit (38 Rust `#[test]` functions across 7 files) (NF-17, NF-18, NF-20, NF-21).

### Fixed
- Applied `cargo fmt` (dialogs, archive, archive/types tests) and collapsed a nested `if` in the Settings dialog (`clippy::collapsible_if`) so fmt/clippy CI gates pass.
- Synced `Cargo.lock` root package version to 0.0.2 and applied `cargo fmt` so `check-version-sync.sh` and CI pass.
- Fixed `tests/app_tests.rs` console layout assertion to index `job.text` with `usize` byte offsets (`byte_range.start.0..byte_range.end.0`) instead of `Range<ByteIndex>`, which did not compile.
- Translated the Maltese Settings label to "Is-Settings" in Rust and web preview so the menu localization test passes for all 44 languages.
- Hardened `rar`/`unrar`/`bsdtar` execution in `src/archive.rs` with `Stdio::null()`, `-p-` and trailing destination separator for `unrar`, and a fresh temporary directory on `bsdtar` fallback so partial failed extractions are never collected (NF-17).
- Bounded `non_destructive_output_path` to `MAX_NOCLOBBER_ATTEMPTS`, called `sync_all()` on temporary ZIP archives before persist, and extracted `copy_file_noclobber` with `sync_all()` and automatic cleanup of partial files on error (NF-18).
- Fixed `scripts/build-universal.sh` to scale `icon_512x512@2x.png` to `1024×1024` via `sips` and apply Finder DMG layout (`.DS_Store` background picture, window bounds, and icon positions aligned to `assets/dmg_background.png`) with safe unmount cleanup via `EXIT` trap (NF-19).
- Ignored empty or relative `XDG_CONFIG_HOME` values in Linux `resolve_settings_path` via `resolve_settings_path_linux`, falling back to `$HOME/.config/nuframe/settings.cfg` (NF-20).
- Updated Settings Save (`src/app/mod.rs`, `src/app/dialogs.rs`) to validate and persist `settings.cfg` via `save_and_commit_settings` before mutating live app state, visuals, or native menu, and made **Reset defaults** also reset the draft language (NF-21).

## [0.0.2] - 2026-12-22

### Added
- Background batch worker thread in the desktop GUI (`std::thread`, `mpsc`, `AtomicBool`) with live progress bar and **Cancel** button so Preview/Convert never freezes the UI thread (NF-09).
- Atomic `write_comic_archive_noclobber` persistence and explicit decompression/image-decoding safety limits (`MAX_ENTRY_BYTES`, `MAX_ARCHIVE_BYTES`, `MAX_ARCHIVE_ENTRIES`, `MAX_IMAGE_WIDTH`, `MAX_IMAGE_HEIGHT`, `MAX_IMAGE_ALLOC_BYTES`) (NF-04, NF-05).
- Expanded Rust & web-preview regression tests (33 Rust `#[test]` functions across 7 files, 8 Node preview tests): cross-extension filename collisions, non-default toggles, corrupt archives/images, noclobber sequential suffixes, path traversal & size caps, Unix symlink rejection, `save_prefs`/`load_prefs` I/O & atomic overwrite, `persist_prefs` validation errors, `MenuLabels` localization, `build_console_layout_job` colors/bold/UTF-8 safety, full 44-language coverage, PNG/Lossless WebP alpha + 4-level grayscale exactness, JPEG white-compositing on corpus, and `.webp` output extension checks (NF-14, NF-10, NF-11, NF-12, NF-13).
- Wired the native macOS `muda` menu bar (`src/menu.rs`) into `NuframeApp` with `MenuLabels::for_language`, `install_native_menu_localized`, and live `NativeMenu::update_language` refresh on language changes (NF-10).
- Complete 44-language translations across all UI controls, tooltips, theme/appearance labels, menu labels, Cancel/batch status messages, and batch summary formatting in both Rust (`src/i18n/locales_a.rs`, `src/i18n/locales_b.rs`) and web preview (`src/preview/localesA.ts`, `src/preview/localesB.ts`) (NF-13).

### Changed
- `ProcessResult.output_path` is now `Option<PathBuf>` (`None` on dry-run previews) so callers never receive a deleted `TempDir` path (NF-08).
- `NuframeApp::persist_prefs` now validates dimensions and returns `anyhow::Result<()>`; `save_prefs` writes atomically via `NamedTempFile` + `sync_all` + `persist` and handles empty parent paths; Settings dialog now surfaces real save errors instead of reporting false success (NF-12).
- Console widget now uses a read-only selectable `TextEdit` (`&str` buffer) with a custom `LayoutJob` (`build_console_layout_job`) honoring `LogKind` colors and `LogLine.bold_range` with safe UTF-8 bounds checking, and adds `DejaVuFallback` to the `Monospace` font family (NF-11).
- `scripts/check-version-sync.sh` now fails if `Cargo.lock` or `package-lock.json` is missing instead of silently skipping; generated and verified `package-lock.json` (NF-01).
- `scripts/build-windows.ps1` now searches both default Inno Setup 6 `Program Files` paths, verifies `$LASTEXITCODE` on `cargo build` and `ISCC.exe`, and supports `-RequireInstaller`; CI resolves the script path before `Parser::ParseFile` and CI/release invoke the script without a nested `pwsh` call (NF-07).
- `tests/corpus_tests.rs::optional_external_corpus_dir_dry_run` is now marked `#[ignore]` so regular test runs do not silently pass it as a no-op (NF-14).
- Corrected `SKILL.md` verification commands to use `--locked` (matching README and CI) and documented the enabled GitHub repository settings and branch protection instead of conditional setup notes.

### Fixed
- Resolved post-conversion cross-extension filename collisions (e.g., `ch1/001.png` + `ch2/001.jpg` -> JPEG now produces `001.jpg` and `001_1.jpg` instead of duplicate entries) in both `src/imaging.rs` and `src/preview/nuframeEngine.ts` (NF-02).
- Hardened external `rar`/`unrar`/`bsdtar` handling in `src/archive.rs`: absolutized output paths so relative destinations no longer vanish into `TempDir`, replaced CLI file arg lists with `@listfile` (avoiding `ARG_MAX` and newline injection), staged `.rar` output before noclobber persistence, propagated real `rar` errors instead of swallowing them, added `--` and `--no-same-owner`/`--no-same-permissions` guards, captured stderr, and rejected symlinks/unsafe paths during extraction (NF-03).
- Replaced `tmp.persist(dest)` with atomic `persist_noclobber` retry loops (`-1`, `-2`, …) and hard-link / `create_new(true)` fallback to eliminate TOCTOU overwrites (NF-05).
- Pinned `appimagetool` in `scripts/build-appimage.sh` to release `1.9.1` with SHA-256 verification and added host-architecture mismatch validation (NF-06).

## [0.0.1] - 2026-12-22

### Added
- Initial **Rust + egui (`eframe 0.38`)** desktop application architecture mirroring `RustedNewfie/Nuflow` and `RustedNewfie/Nufolio`.
- Batch & drag-and-drop scrollable queue for `.cbz` and `.cbr` comic archives with selectable output folder.
- Maximum **ZIP DEFLATE level 9** compression on save with non-destructive output naming (never overwrites existing files).
- Selectable output image format positioned directly above the quality slider: **JPEG** (default, quality `80`, alpha composited over white), **WebP** (lossy quality `80` or optional lossless), and **PNG** (lossless RGBA).
- Selectable output archive format: **`.cbz`** (ZIP DEFLATE-9) or **`.cbr`** (uses system `rar` CLI when installed, otherwise falls back to ZIP DEFLATE-9 with `.cbr` extension).
- Proportional Lanczos3 resizing defaulting to **800 px × 1280 px** (keeping smaller images untouched) with live validation bounds (**240–4,320 px** width × **320–7,680 px** height) and persistent `settings.cfg` defaults.
- Automatic **archive root flattening** moving images out of nested subfolders into the archive root with collision-free naming.
- Toggleable **OS junk & non-image scrubbing** (`.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`, and non-image trash files).
- Safe dry-run **Preview** running the pipeline in temporary storage (`tempfile`) with a compact, selectable, copyable console (`Cmd+A` / `Cmd+C`) and final batch efficiency summary.
- Optional **4-level E-Ink grayscale** (`0, 85, 170, 255`, preserving alpha), disabled by default.
- Exact Nuflow/Nufolio dual monochrome **E-Ink theme** (**Paper (Light)** and **Inverted (Dark)**), **Bitter Pro** typography, **Lucide** icons, **44-language** selector and tooltips, and **About** dialog with `#DC2626` heart.
- Custom monochrome woodcut **Nuframe** app icon (Newfoundland dog compressing a stack of comic books), Windows multi-res `.ico`, `660×440` macOS DMG background, and README banner.
- Rust test suites (`tests/*.rs`), including `tests/corpus_tests.rs` with 6 synthetic CC0 comic fixtures in `tests/corpus/` (`5` `.cbz` + `1` ZIP-backed `.cbr`), `CORPUS.md`, `LICENSE-CORPUS.md`, and optional `NUFRAME_CORPUS_DIR` scanning.
- Packaging scripts (`build-universal.sh`, `build-appimage.sh` with `--arch`, `build-windows.ps1`, `check-version-sync.sh` with lockfile checks), Linux/Windows installers, GitHub Actions workflows (CI with PowerShell AST & Linux GUI deps, Nightly macOS `nightly-macos-<version>-<sha>`, Release with SHA-verified `macos_run_id` promotion, `SHA256SUMS.txt` + per-file `*.sha256`, `CHANGELOG.md` release notes extraction, Dependabot patch auto-merge), and interactive web preview.

### Changed
- Unified `README.md` and `USER_GUIDE.md` with the Nuflow/Nufolio documentation template (title, banner, nav links and badges, Features/Requirements/Tests/Safety/Repository structure/Documentation/License/Author sections; numbered user-guide sections with per-platform installation options).

### Fixed
- Fixed stray indentation in `.github/workflows/release.yml` (notes-step brace and `TAG` env line) that still invalidated the workflow YAML after the heredoc repair.
- Fixed invalid YAML in `.github/workflows/release.yml` (unindented heredoc in the release-notes step broke the workflow file, so it could not be dispatched).
- Committed `Cargo.lock` and `package-lock.json` so CI/release `--locked` and `npm ci` builds can run; aligned `esbuild` to `^0.27` for Vite 8 peer compatibility.
- Raised `rust-version` and the CI/nightly/release toolchain pin from 1.92 to **1.95** (`eframe`/`egui` 0.38 require Rust 1.95) and pinned `parlance` 0.1.1 in the lockfile (0.1.2 requires Rust 1.96).
- Applied `cargo fmt` across the codebase so `cargo fmt --check` passes, and fixed the one `clippy -D warnings` finding (`unnecessary_sort_by` in `src/archive.rs`).
- Removed unused web-preview dependencies left over from the project scaffold (`express`, `dotenv`, `@google/genai`, `@types/express`, `autoprefixer` — 128 packages) and the unused `.env.example` / `metadata.json` scaffold files; Dependabot now ignores `@types/node` major bumps so the types stay aligned with the Node 22 used in CI.
- Unified `assets/banner.png` with the Nuflow/Nufolio template (1280×420, paper background, icon tile, same typography) and regenerated `assets/icon.ico` with the full size set including 24×24.
- Corrected the macOS first-launch instructions for macOS 15+ (System Settings → Privacy & Security → **Open Anyway**) in `USER_GUIDE.md` and the release notes.

