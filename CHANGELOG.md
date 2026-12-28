# Changelog

All notable changes to **Nuframe - Comic Optimizer** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - Unreleased

### Fixed
- **macOS copy/paste in text fields:** removed the predefined Select All/Copy items (and the Edit menu holding them) from the native menu; they bound Cmd+A/C to AppKit selectors the egui/winit view does not implement, swallowing the shortcuts so copy/paste/select-all did nothing in text fields. The shortcuts now reach egui directly (same fix as Nufolio).
- **macOS "Open With" handler timing:** the `kAEOpenDocuments` handler is now registered again in the app constructor; AppKit overwrote the pre-`run_native` registration during `NSApplication` launch, so Finder still reported "cannot open files in the ... format" despite the correct `Info.plist` (same fix as Nufolio #52).
- **macOS build fix:** enabled the `objc2-core-services` feature on `objc2-foundation`; `NSAppleEventManager::setEventHandler...` and `NSAppleEventDescriptor::paramDescriptorForKeyword` are cfg-gated on it, so the Open With handler failed to compile on macOS (E0599).
- **Settings language dropdown scrollbar alignment:** language rows now fill the popup width, so the scroll area matches the popup and its scrollbar sits at the right edge instead of floating inside it; the selected-language highlight spans the full row (same fix as Nufolio #49).
- **macOS "Open With" now works:** the app bundle declares the comic archive document type (CBZ/CBR/CB7/CBT, Editor role, exported UTIs `io.github.rustednewfie.nuframe.*`) in `Info.plist`, so LaunchServices no longer rejects comics opened from Finder. Finder delivers opened files as a `kAEOpenDocuments` Apple Event (not argv), so a macOS-only `NSAppleEventManager` handler (`src/macos_open.rs`, objc2) queues the paths and the UI adds them to the batch queue through the same guards as drag-and-drop — including opening more comics while Nuframe is already running. The Windows installer gains an optional "Register Nuframe in the Open With menu" task (single `Nuframe.ComicArchive` ProgID, `OpenWithProgids` + Capabilities/RegisteredApplications; extension defaults are never touched), and comic paths passed on the command line (Windows/Linux "Open With") now start in the batch queue.

### Changed
- Bumped version to 0.1.0 across Cargo/package manifests, lockfiles, installer metadata, documentation, web preview, and `assets/dmg_background.png`.

## [0.0.6] - Unreleased

### Added
- Modal drop warnings: dropping files while the About/Settings dialog is open shows a localized `batch_drop_modal_blocked` notice (all 44 languages, desktop + web preview) instead of silently ignoring the drop; Settings gains a language filter field matching ISO code or native name, queue removal/clearing supports single-step undo, and the companion-apps label, copy-log/copied, undo, lossless, and settings-reset strings are localized across all 44 languages. Preview version now comes from a single `APP_VERSION` constant in `src/preview/nuframeEngine.ts`, pinned to the Cargo/package manifests by test. Expanded tests to **112 Rust** (2 ignored) + **27 web-preview**.
- README release and downloads shields.io badges, matching Nuflow/Nufolio (after CI, before license).
- README i18n badge (`i18n | 44 languages`, shields.io flat-square), matching the companion apps.

### Changed
- Bumped version to 0.0.6 across Cargo/package manifests, lockfiles, installer metadata, documentation, web preview, and `assets/dmg_background.png`.

### Fixed
- DMG background regenerated from the shared companion template (660×440) for visual parity; Finder icon size aligned to 96 (was 128, Nuflow/Nufolio use 96). Window bounds already matched (660×468 including title bar).
- Security Audit: added `.cargo/audit.toml` ignoring RUSTSEC-2026-0724 (zbus 5.19.0, medium) — zbus is transitive via eframe/accesskit_unix for Linux accessibility and the patched zbus >=6.9.0 is not yet reachable upstream; remove the ignore once it is.
- **CI repair (2026-12-27):** `package-lock.json` root version had regressed to `0.0.5` and `scripts/check-version-sync.sh` still expected literal `0.0.6` strings in `AboutModal.tsx`/`NuframePreview.tsx` after the switch to the `APP_VERSION` constant, failing the macOS/Linux version-sync step; the script now checks `APP_VERSION` in `nuframeEngine.ts` plus its use in both components. Applied `cargo fmt` (`src/app/dialogs.rs`, `src/app/mod.rs`, `tests/app_tests.rs`) and fixed the new `panel_heights_clamp_cleanly_across_window_sizes` test to compare f32 heights with an epsilon (`400.0 * 0.30 == 120.00001` in f32, so exact equality failed on every platform).

## [0.0.5] - Unreleased

### Changed
- Bumped version to 0.0.5 across Cargo/package manifests, lockfiles, installer metadata, documentation, web preview, and `assets/dmg_background.png`.
- Banner and DMG background renamed to “Nuframe - Comic Optimizer” (footer now lists CBZ/CBR/CB7/CBT).
- Renamed to **Nuframe - Comic Optimizer** (was "CBR/CBZ Comic Optimizer") now that CB7/CBT are supported alongside CBZ/CBR: window/app titles in all 44 languages, installer metadata, docs and web preview. Format list stays in descriptions.
- Mirrored the app icon horizontally so it is visually distinct from the Nuflow icon; regenerated `assets/icon.ico`, `public/icon.png`, and the README/social banner from the mirrored icon.

### Removed
- Informational coverage CI job (`cargo llvm-cov`): instrumented full-tree compile ran 37+ min per run while gating nothing; Nuflow/Nufolio never had one.

### Fixed
- **CI repair (2026-12-26):** `NuframeApp::new` and the `run_batch` test assigned fields onto a `NuframeApp::default()` instance instead of struct-update syntax (`..Self::default()`), which moves fields out of a type implementing `Drop` (E0509, 8 errors); Settings-dialog Escape handling uses the public `egui::Popup::is_any_open` instead of crate-private `Memory::any_popup_open` (E0624) and `Ui::scope_id` instead of deprecated `Ui::id`; applied `cargo fmt` (11 hunks). Verified locally with Rust 1.95: `cargo fmt --check`, `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked`.
- **Cancelled conversion destroyed page data:** `convert_image_entries_with_progress` took every page buffer out of `entries` via `std::mem::take` before workers started and never restored them on cancellation/worker panic, so a retry converted empty buffers and skipped every page. Workers now borrow page bytes until outcomes are applied, leaving `entries` intact on cancel; the regression test retries on the same entries.
- **Review hardening (`RV-01..RV-17`):** removed stray `bun.lock` and synced `package-lock.json` to `0.0.5`; added UTF-8 char-boundary and leading-space guards in `parse_bsdtar_listing`; switched disabled icon buttons to `ui.add_enabled` in desktop GUI; tracked incomplete subprocess stdout and `/bin/kill` non-zero exit fallback in `run_with_timeout`; required full 10-byte WebP `VP8X` chunk before checking animation flags; enabled `"strict": true` in `tsconfig.json`; capped declared skipped junk bytes in solid 7z archives at `4× max_total_bytes`; checked `rar` availability on `PATH` before staging and rejected case-insensitive file/directory prefix collisions in `prepare_rar_staging_entries`; added `Drop` worker cancel/join on `NuframeApp` and poisoned mutex recovery in progress reporting; sanitized non-finite JPEG/WebP quality values; fixed single-pass PNG pixel classification with preallocated buffers, TIFF self-looping IFD termination, full-content console log hash caching, `checked_add` collision counter guards, and independent `max_width`/`max_height` loading in `parse_prefs`; propagated `read_magic_header` and tar `entry.path()` errors; aligned desktop warning log prefix/kind (`⚠` / `LogKind::Warning`) and cancelled 0-success summary kind (`LogKind::Info`) with web preview; removed misleading `labelled_by` on individual option buttons; fixed Settings modal theme-aware error borders, language trigger `aria-labelledby`, and preview tablist ARIA/keyboard semantics; bumped preview prefs key to `nuframe_prefs_v0_0_5` (with `v0_0_4`/`v0_0_1` fallback), used `isInSubfolder`, set stored/tar preview container factor to `1.0`, localized 8 remaining preview strings across all 44 languages; switched `release.yml` changelog awk matching to literal `index()`, added `CURRENT_RW_DMG` trap cleanup in `build-universal.sh`, and added `npm test`. Expanded tests to **97 Rust** (2 ignored; 74 of 97 in slim Linux CI) + **15 web-preview**.
- **CI repair (2026-12-25):** synced `Cargo.lock` root version to `0.0.4`, applied `cargo fmt`, fixed redundant `log_text.as_str()` (E0658) and `trim_zeros` closure lifetime in natural sort.

## [0.0.4] - 2026-12-24

### Added
- Four new `cargo-fuzz` targets in `fuzz/` (`sevenz_reader`, `tar_reader`, `rar_listing`, `image_headers`), bringing the separate nightly-only fuzz workspace to 7 targets (`NA-15`).
- New regression tests: `NA-04` overflowing PNG/WebP/TIFF header bounds, `NA-05` `bsdtar` mode-only link detection, `NA-06` dynamic work-stealing progress determinism, `NA-07` single-pass error placeholder substitution, `NA-12` GNU tar long-filename `.cbt` round-trip, `NA-14` `LogKind::Warning` WCAG contrast, `batch_drop_ignored` 44-language coverage, `AUD-17` regression tests (`collect_dir_entries_rejects_excessive_nesting`, `enforce_listing_limits_rejects_empty_non_dir_overflow_and_honors_filter_junk`, `prepare_rar_staging_entries_validates_switches_listfiles_and_normalizes`, `truncated_rar_listing_is_rejected_without_extracting`, `corrupt_animated_gif_does_not_emit_animated_warning`, `webp_quality_clamps_out_of_range_values`, `is_cancelled_error_matches_only_cancelled_variant`, `add_paths_counted_reports_unsupported_files`, `batch_unsupported_drop` + format tooltip assertions), and expanded web-preview tests (`89` Rust `#[test]` functions across 10 files, `2` ignored; `14` preview tests including `isConvertibleImage` basename dot check and `filterNewComicFiles` deduplication).

### Changed
- Bumped version to 0.0.4 across Cargo/package manifests, `package-lock.json`, installer metadata, documentation, web preview, and `assets/dmg_background.png`.
- Linux CI jobs run a slim test suite (`cargo test --locked --release` after the AppImage build), covering 8 of 10 integration-test files (66 of 89 tests: types, i18n, archive, imaging, pipeline, app, audit Wave 3, CB7/CBT); `corpus_tests` and `audit_wave2_tests` remain macOS/Windows-only, as do clippy/check.
- Upgraded locked `esbuild` from `0.27.7` to `0.28.2` in `package-lock.json` (`npm audit --audit-level=moderate`: 0 vulnerabilities), tightened CI `npm audit` to `--audit-level=moderate`, removed the stray duplicate `bun.lock`, and extended `scripts/check-version-sync.sh` to reject stray alternate JS lockfiles (`NA-02`, `AUD-01`).
- Made `build.rs` fail hard when `NUFRAME_REQUIRE_RESOURCES=1` and Windows resource embedding fails (`AUD-13`).
- Replaced static worker chunks in `src/imaging.rs` with dynamic `AtomicUsize` work-stealing and prompt `aborted` stop on worker panic; worker panics now return `NuframeError::Generic` instead of `Cancelled` (`NA-06`). Added dimension-based `estimate_decoded_bytes` worker sizing, immediate source-buffer release via `std::mem::take`, WebP quality clamping (`0.0..=100.0`), and warning suppression when a page fails to decode (`AUD-04`, `AUD-05`, `AUD-18`).
- Switched `build_tar_tempfile` to `tar::Header::new_gnu()` so `.cbt` archives preserve paths longer than 100/255 bytes (`NA-12`).
- Improved performance: zero-allocation `natural_cmp`, direct gray8/RGB8/RGBA8 PNG encoding in `encode_image`, `HashSet`-backed `O(N)` deduplication in `NuframeApp::add_paths`, single-pass magic header reads in `src/archive.rs`, cached console text signature in `src/app/mod.rs`, and single icon decode shared via `icon_texture_from_data` (`NA-13`, `AUD-12`, `AUD-19`).
- Added `LogKind::Warning` with WCAG AAA contrast (light 7.09:1, dark 12.58:1) for partial-issue results and mid-batch dropped files, localized `batch_drop_ignored` and `batch_unsupported_drop` across all 44 languages, updated all 44-language `tooltip_image_format` (`PNG (gray8/LA8/RGB8/RGBA8)`) and `tooltip_archive_format` strings (removing stale `DEFLATE-9` wording), wired distinct `W`/`H` `labelled_by` associations and tooltips on resize/language/theme controls in `src/app/mod.rs` and `src/app/dialogs.rs`, removed an unused heading binding, added filename-scoped remove tooltips, and used committed `self.lang` for Settings validation errors (`NA-14`, `AUD-14`, `AUD-16`).
- Updated Linux `.desktop` entry (`application/x-cb7;application/x-cbt;`), `metainfo.xml`, `index.html`, `AboutModal.tsx`, `rustFiles.ts` (including tests, `ci.yml`, and `check-version-sync.sh`), `i18n.ts`, `localesA.ts`/`localesB.ts`, and all `.md` documentation to accurately cover CBZ/CBR/CB7/CBT and current behavior (`NA-10`, `AUD-14`, `AUD-20`).
- Removed unused scaffold images (`src/assets/images/nuframe_*.jpg`, ~935 KB) (`NA-18`).
- Migrated preview preferences key to `nuframe_prefs_v0_0_4` (with fallback read from `nuframe_prefs_v0_0_1`), validated persisted preferences via `sanitizePrefs`, initialized preview formats from saved prefs, and replaced inline theme/track styles with Tailwind classes (`NA-19`).
- Polished web preview accessibility, micro-interactions, localization, and honesty: added `Escape`/focus-trap/focus-restoration and arrow-key language listbox navigation in `SettingsModal.tsx` and `AboutModal.tsx`, fixed WCAG AA disabled button contrast in both themes, added `.eink-focus` keyboard focus rings (including slider and checkboxes), tactile press states, `Files`-typed `dragDepthRef` drag-and-drop flicker guard, row-removal focus restoration and ref pruning, 28 newly localized preview keys across all 44 languages, nullable `outputDir` with reset-to-source button, actual `file.size` retention, color-coded selectable `<pre>` console rows, surfaced clipboard failure notices in `NuframePreview.tsx` and `SourceExplorerView.tsx`, accurate PNG `"Lossless"` / dynamic WebP captions, `ComicInfo.xml`/junk queue classification, and explicit `[Simulated]` notices for dropped files and demo output-folder selection (`AUD-08`, `AUD-11`, `AUD-15`).
- Reused SHA-pinned `Swatinem/rust-cache` in `cargo-audit` and `coverage` CI jobs, added missing-value guard for `build-appimage.sh --arch`, tightened `check-version-sync.sh` checks (`SKILL.md`, `metainfo.xml`, `AboutModal.tsx`, `NuframePreview.tsx`, stray JS lockfile rejection), verified regular-file metadata in `src/pipeline.rs` (`NA-17`), escaped DMG volume names in `build-universal.sh`, and guarded regex matches in `build-windows.ps1` (`NA-20`).
- Removed dead filler lines and marked `generated_rar4_rar5_fixtures_extract_when_tool_available` `#[ignore = "requires system unrar or bsdtar"]` in `tests/audit_wave2_tests.rs` (`NA-16`).

### Fixed
- Guarded PNG/WebP chunk length arithmetic and TIFF IFD offset/entry-count math with `checked_add`/`checked_mul` in `src/imaging.rs` to prevent integer overflow on crafted headers (`NA-04`).
- Updated `parse_bsdtar_listing` to split `" -> "` / `" link to "` only when the mode starts with `l` or `h`, avoiding false rejection of regular comic filenames (`NA-05`).
- Replaced sequential `str::replace` in `NuframeError::localized` with a single-pass `{token}` scanner so attacker/filename values containing placeholders are never re-scanned (`NA-07`).
- Brought the web preview engine into parity with Rust: preserved `ComicInfo.xml` when scrubbing junk, added `naturalCmp`, rejected bare `".cbz"` stems in `isSupportedComic`, required basename dot and non-empty stem in `isConvertibleImage`, added `filterNewComicFiles` deduplication, bounded collision retry loops, emitted warning kind/`⚠` when `stats.issues > 0`, and reported accurate `.cb7`/`.cbt`/`.cbr` container details (`NA-08`, `AUD-08`, `AUD-11`).
- Guarded native macOS menu `OpenComics`/`Settings` actions with `if !running` so they respect the batch lock (`NA-09`).
- Hardened `src/archive.rs` RAR and directory handling: `enforce_listing_limits_filtered` rejects empty non-dir names, uses `checked_add`, and skips size caps on dirs/filtered junk; `TimedOutput.stdout_truncated` aborts extraction on oversized RAR listings; `run_with_timeout` uses `checked_add` and `/bin/kill` fallback with joined reader threads; `bsdtar` passes `-t -v -f`; `collect_dir_entries_with_limits_filtered` enforces `MAX_DIR_DEPTH = 64`, fail-closed canonicalization, and total entry cap; `prepare_rar_staging_entries` normalizes separators and rejects newline/CR/leading `-`/`@` entries while avoiding temp-dir creation for empty archives (`NA-11`, `AUD-02`, `AUD-03`, `AUD-06`, `AUD-09`, `AUD-10`, `AUD-18`).
- Switched `read_sevenz_entries_with_limits_filtered` total-size tracking from `saturating_add` to `checked_add` (`NA-12`).
- Handled `NuframeError::Cancelled` cleanly in `start_batch` (`is_cancelled_error`) without logging a spurious error item, and used `saturating_add` for batch size totals (`AUD-07`, `AUD-18`).
- Made `.github/workflows/release.yml` fail immediately if extracted `release-notes.md` is empty (`NA-03`).

### Notes
- `Cargo.lock` is not present in this checkout and could not be generated in the build container (no `cargo`/`rustc`); run `cargo generate-lockfile` (or `cargo check`) locally with Rust 1.95+ before running `--locked` CI/releases (`NA-01`, `AUD-01`).

## [0.0.3] - Unreleased

### Added
- CB7 (7z) and CBT (tar) as input and output formats alongside CBZ/CBR: magic-byte container detection (ZIP → 7z → tar ustar, extension fallback incl. v7 tar), pure-Rust `sevenz-rust2` and `tar` readers/writers with the same entry/total/count caps, NR-06 name pre-filter, unsafe-path and link-entry rejection, and atomic noclobber writes as ZIP/RAR. Encrypted 7z archives fail with a clean error. GUI file filter and format selector, 44-language strings, and the web preview cover all four formats; 10 new integration tests in `tests/cb7_cbt_tests.rs`.

### Changed
- Bumped version to 0.0.3 across Cargo/package manifests and lockfiles, installer metadata, documentation, web preview, and the DMG background.
- Audit Wave 3 (NR-06/10/17): OS-junk and non-image entries are filtered by name before their bytes are read (ZIP and extracted RAR alike), so junk payloads never enter RAM or count against archive caps while scrub statistics still count them; grayscale/JPEG/WebP encoding avoids forced RGBA copies for already-RGB/RGBA/luma pages. Page conversion runs on a bounded worker pool (≤4 workers, steered down for very large pages by a 256 MiB in-flight budget) with deterministic output — target names, warnings, and statistics are applied in original page order regardless of completion order. Rust↔preview parity tests pin the 44 language codes and default dimensions across `src/i18n` and `src/preview`, and the console log is capped at 2,000 lines.

### Fixed
- Linux aarch64 CI/release jobs now run on `ubuntu-22.04-arm` (matching Nuflow/Nufolio, AppImage glibc floor 2.35) and share the Rust build cache between CI and release via `shared-key: linux-${{ matrix.arch }}` with `cache-on-failure: true`, so a timed-out cold run still seeds the cache for the next attempt. Linux gates are slimmed: CI and release Linux jobs build only the AppImage (plus `cargo fmt --check` once on x86_64 in CI), with `cargo test`/clippy/check gating on the macOS and Windows jobs instead, and Linux jobs cap at `timeout-minutes: 40`. Previously the release job always started cold and repeatedly lost its runner (~48–52 min) during the fmt/check/test/clippy triple-pass compile.
- macOS menu accelerators compile against muda 0.22.3 (`Accelerator::new` takes `Modifiers` directly; `SUPER` replaced by `META`).
- Audit Wave 2 (NR-01/05/07/08/11/14): RAR extraction is bounded before it starts — `unrar lt`/`bsdtar -tvf` listings are checked for entry count, per-entry/total uncompressed size, unsafe paths, and link entries before any byte is extracted; listing/extraction/`rar` staging run under wall-clock timeouts with kill-on-expiry; extracted files are canonical-path verified inside the temp dir and hard links are rejected. Corrupt pages are skipped and reported as localized warnings instead of aborting the archive (failure only when zero pages convert). EXIF orientation is applied, animated GIF/PNG/WebP and multi-page TIFF convert from the first frame/page with a warning, and dropped ICC profiles are reported (pixels treated as sRGB). Cancel is checked per page, mutating controls lock during a batch, progress shows archive + page counts, and the worker thread is joined. Core errors are typed (`NuframeError`) and rendered in all 44 languages. Added `proptest` property tests (path predicate, natural sort), generated stored RAR4/RAR5 fixtures (extracted when a system `unrar`/`bsdtar` exists), `fuzz/` cargo-fuzz targets (path predicate, ZIP reader, image decoder; separate workspace, nightly-only), and an informational coverage CI job.
- Audit Wave 1 (NR-02/03/04/09/12/13/15/16): zero-page archives now fail without writing an empty output; pages use natural numeric ordering (`2.jpg` before `10.jpg`); `ComicInfo.xml` is preserved at the root by default; ZIP entries store already-compressed JPEG/WebP/PNG pages (DEFLATE-9 kept for text/XML) and PNG uses Best compression with gray8/LA8/RGB8 when alpha allows; the output folder is shown with a reset-to-source control, queue items can be removed individually, and queue dedup is canonical (44-language strings); GitHub Actions are SHA-pinned, CI declares `permissions: contents: read` and runs `cargo audit`/`npm audit`; duplicate/case-variant entries are deduped in all modes and Windows reserved/ADS/trailing-dot names are rejected; disabled/success text meets WCAG AA 4.5:1 contrast and dimension/quality controls are label-associated for AccessKit.

## [0.0.2] - 2026-12-22

### Added
- Background batch worker thread in the desktop GUI (`std::thread`, `mpsc`, `AtomicBool`) with live progress bar and **Cancel** button so Preview/Convert never freezes the UI thread (NF-09).
- Atomic `write_comic_archive_noclobber` persistence and explicit decompression/image-decoding safety limits (`MAX_ENTRY_BYTES`, `MAX_ARCHIVE_BYTES`, `MAX_ARCHIVE_ENTRIES`, `MAX_IMAGE_WIDTH`, `MAX_IMAGE_HEIGHT`, `MAX_IMAGE_ALLOC_BYTES`) (NF-04, NF-05).
- Expanded Rust & web-preview regression tests (33 Rust `#[test]` functions across 7 files, 8 Node preview tests; +5 Rust tests from NF-17–NF-21): cross-extension filename collisions, non-default toggles, corrupt archives/images, noclobber sequential suffixes, path traversal & size caps, Unix symlink rejection, `save_prefs`/`load_prefs` I/O & atomic overwrite, `persist_prefs` validation errors, `MenuLabels` localization, `build_console_layout_job` colors/bold/UTF-8 safety, full 44-language coverage, PNG/Lossless WebP alpha + 4-level grayscale exactness, JPEG white-compositing on corpus, and `.webp` output extension checks (NF-14, NF-10, NF-11, NF-12, NF-13).
- Wired the native macOS `muda` menu bar (`src/menu.rs`) into `NuframeApp` with `MenuLabels::for_language`, `install_native_menu_localized`, and live `NativeMenu::update_language` refresh on language changes (NF-10).
- Complete 44-language translations across all UI controls, tooltips, theme/appearance labels, menu labels, Cancel/batch status messages, and batch summary formatting in both Rust (`src/i18n/locales_a.rs`, `src/i18n/locales_b.rs`) and web preview (`src/preview/localesA.ts`, `src/preview/localesB.ts`) (NF-13).

### Changed
- `ProcessResult.output_path` is now `Option<PathBuf>` (`None` on dry-run previews) so callers never receive a deleted `TempDir` path (NF-08).
- `NuframeApp::persist_prefs` now validates dimensions and returns `anyhow::Result<()>`; `save_prefs` writes atomically via `NamedTempFile` + `sync_all` + `persist` and handles empty parent paths; Settings dialog now surfaces real save errors instead of reporting false success (NF-12).
- Console widget now uses a read-only selectable `TextEdit` (`&str` buffer) with a custom `LayoutJob` (`build_console_layout_job`) honoring `LogKind` colors and `LogLine.bold_range` with safe UTF-8 bounds checking, and adds `DejaVuFallback` to the `Monospace` font family (NF-11).
- `scripts/check-version-sync.sh` now fails if `Cargo.lock` or `package-lock.json` is missing instead of silently skipping; generated and verified `package-lock.json` (NF-01).
- `scripts/build-windows.ps1` now searches both default Inno Setup 6 `Program Files` paths, verifies `$LASTEXITCODE` on `cargo build` and `ISCC.exe`, and supports `-RequireInstaller`; CI resolves the script path before `Parser::ParseFile` and CI/release invoke the script without a nested `pwsh` call (NF-07).
- `tests/corpus_tests.rs::optional_external_corpus_dir_dry_run` is now marked `#[ignore]` so regular test runs do not silently pass it as a no-op (NF-14).
- Tightened `.github/workflows/ci.yml` preview CI to require `package-lock.json` (`npm ci` only) and run both `src/preview/nuframeEngine.test.ts` and `src/preview/i18n.test.ts` with `npx --no-install` (NF-16).
- Corrected `SKILL.md` verification commands to use `--locked` (matching README and CI) and documented the enabled GitHub repository settings and branch protection instead of conditional setup notes.

### Fixed
- Resolved post-conversion cross-extension filename collisions (e.g., `ch1/001.png` + `ch2/001.jpg` -> JPEG now produces `001.jpg` and `001_1.jpg` instead of duplicate entries) in both `src/imaging.rs` and `src/preview/nuframeEngine.ts` (NF-02).
- Hardened external `rar`/`unrar`/`bsdtar` handling in `src/archive.rs`: absolutized output paths so relative destinations no longer vanish into `TempDir`, replaced CLI file arg lists with `@listfile` (avoiding `ARG_MAX` and newline injection), staged `.rar` output before noclobber persistence, propagated real `rar` errors instead of swallowing them, added `--` and `--no-same-owner`/`--no-same-permissions` guards, captured stderr, and rejected symlinks/unsafe paths during extraction (NF-03).
- Replaced `tmp.persist(dest)` with atomic `persist_noclobber` retry loops (`-1`, `-2`, …) and hard-link / `create_new(true)` fallback to eliminate TOCTOU overwrites (NF-05).
- Pinned `appimagetool` in `scripts/build-appimage.sh` to release `1.9.1` with SHA-256 verification and added host-architecture mismatch validation (NF-06).
- Applied `cargo fmt` (dialogs, archive, archive/types tests) and collapsed a nested `if` in the Settings dialog (`clippy::collapsible_if`) so fmt/clippy CI gates pass.
- Synced `Cargo.lock` root package version to 0.0.2 and applied `cargo fmt` so `check-version-sync.sh` and CI pass.
- Fixed `tests/app_tests.rs` console layout assertion to index `job.text` with `usize` byte offsets (`byte_range.start.0..byte_range.end.0`) instead of `Range<ByteIndex>`, which did not compile.
- Translated the Maltese Settings label to "Is-Settings" in Rust and web preview so the menu localization test passes for all 44 languages.
- Hardened `rar`/`unrar`/`bsdtar` execution in `src/archive.rs` with `Stdio::null()`, `-p-` and trailing destination separator for `unrar`, and a fresh temporary directory on `bsdtar` fallback so partial failed extractions are never collected (NF-17).
- Bounded `non_destructive_output_path` to `MAX_NOCLOBBER_ATTEMPTS`, called `sync_all()` on temporary ZIP archives before persist, and extracted `copy_file_noclobber` with `sync_all()` and automatic cleanup of partial files on error (NF-18).
- Fixed `scripts/build-universal.sh` to scale `icon_512x512@2x.png` to `1024×1024` via `sips` and apply Finder DMG layout (`.DS_Store` background picture, window bounds, and icon positions aligned to `assets/dmg_background.png`) with safe unmount cleanup via `EXIT` trap (NF-19).
- Ignored empty or relative `XDG_CONFIG_HOME` values in Linux `resolve_settings_path` via `resolve_settings_path_linux`, falling back to `$HOME/.config/nuframe/settings.cfg` (NF-20).
- Updated Settings Save (`src/app/mod.rs`, `src/app/dialogs.rs`) to validate and persist `settings.cfg` via `save_and_commit_settings` before mutating live app state, visuals, or native menu, and made **Reset defaults** also reset the draft language (NF-21).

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

