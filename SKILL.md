---
name: "nuframe-comic-optimizer"
description: "Architecture, conventions, CBZ/CBR archive semantics, E-Ink UI tokens, and cross-platform build rules for Nuframe v0.0.4."
---

# Nuframe Engineering Guide (`v0.0.4`)

Nuframe mirrors the repository architecture, E-Ink monochrome theme system, Bitter Pro typography, Lucide icon licensing, About dialog, 44-language framework, and 3-DMG + Windows + Linux AppImage release pipeline of **`RustedNewfie/Nuflow`** and **`RustedNewfie/Nufolio`**.

## Audit Wave 1 (NR-02/03/04/09/12/13/15/16)

Zero-page archives fail with no output; natural page sort; `ComicInfo.xml` preserved at root; Stored ZIP pages + PNG Best/gray8; output-folder display/reset, per-item queue remove, canonical dedup (44 languages); SHA-pinned Actions, CI permissions + cargo/npm audit; case-insensitive dedupe in all modes, Windows reserved/ADS/trailing-dot rejection; WCAG AA contrast + `labelled_by`. Tests: 46 Rust (Wave 1); 59 after Wave 2; 65 after Wave 3 (NR-06 name pre-filter before read, NR-10 bounded parallel deterministic conversion ≤4 workers/256 MiB budget, NR-17 Rust↔preview parity tests + 2,000-line log cap); 75 after CB7/CBT; **81 Rust** (2 ignored) + **12 preview** after v0.0.4 `NA-*` and UI/UX hardening.

## Audit Wave 2 (NR-01/05/07/08/11/14)

RAR pre-list caps (`unrar lt`/`bsdtar -tvf` parsed by `parse_unrar_listing`/`parse_bsdtar_listing`, enforced by `enforce_listing_limits` before extraction) + timeout/kill (`run_with_timeout`, list 60 s / extract 300 s) + canonical-path verify and hard-link rejection in `collect_dir_entries_with_limits`. Corrupt pages skip+report (`Stats.warnings: Vec<NuframeError>`, fail only at zero pages). EXIF orientation via decoder `orientation()`/`apply_orientation`; animated (GIF frame walk, PNG `acTL`, WebP `ANIM`/VP8X) and multi-page TIFF (IFD walk) first-frame warnings; ICC dropped + sRGB assumption documented. Per-page cancel/progress (`process_comic_with_progress`, `BatchEvent::PageProgress`), mutating controls locked via `add_enabled_ui(!running)`, worker joined. Typed errors in `src/error.rs` localized through `LocaleExtras` error templates ×44 (`localize_error` downcasts anyhow). `proptest` dev-dependency (keep `parlance` 0.1.1 / MSRV 1.95), generated stored RAR4/RAR5 fixtures in `tests/audit_wave2_tests.rs` (real extraction only when system `unrar`/`bsdtar` exists), `fuzz/` cargo-fuzz targets in a separate workspace (nightly-only, not built by CI), informational coverage job in CI.

## Core Modules

- `src/error.rs` — typed `NuframeError` (Display = English, `localized(lang)` ×44 via single-pass `{token}` scanner) + `localize_error` anyhow downcast.
- `src/types.rs` — `AppTheme` (`Paper (Light)` / `Inverted (Dark)`), `OutputFormat` (`JPEG`, `WebP`, `PNG`), `ArchiveFormat` (`CBZ`, `CBR`, `CB7`, `CBT`; `from_key` also accepts `zip`/`rar`/`7z`/`tar`, but `is_supported_comic` accepts only the four comic extensions), `Settings`, `Stats`, `Prefs`, `resolve_settings_path_linux` (ignores empty/relative `XDG_CONFIG_HOME`), atomic `settings.cfg` `save_prefs` (`NamedTempFile` + `sync_all` + `persist`), resize bounds validation (`240–4,320 px` width × `320–7,680 px` height), and POSIX + Windows archive path-traversal guards (`is_safe_archive_path`).
- `src/imaging.rs` — `apply_eink_grayscale` (exact 4-level luminance quantization `0, 85, 170, 255` preserving alpha), `resize_if_needed` (Lanczos3, smaller images untouched), `decode_image_with_limits` (`MAX_IMAGE_WIDTH`/`MAX_IMAGE_HEIGHT` 20,000 px, `MAX_IMAGE_ALLOC_BYTES` 512 MiB), overflow-guarded `is_animated_image`/`tiff_page_count`, `encode_image` (JPEG alpha composited over pure white, WebP lossy/lossless, direct gray8/RGB8/RGBA8 PNG), and `convert_image_entries_with_progress` (dynamic `AtomicUsize` work-stealing pool with prompt panic abort + cross-extension collision-free naming).
- `src/archive.rs` — `read_comic_entries` (magic-byte routing ZIP → 7z → tar-ustar, then extension fallback `cbr`/`cb7`/`cbt` covering v7 tar; `sevenz-rust2` 0.30 reader with `checked_add` header pre-validation — count/size/unsafe-path/Unix-symlink-attribute caps before decoding, encrypted archives rejected via `Password::empty()` + `PasswordRequired` mapping; `tar` 0.4 reader rejecting link/device entries; ZIP magic-byte detection with `MAX_ENTRY_BYTES` 128 MiB / `MAX_ARCHIVE_BYTES` 1 GiB / `MAX_ARCHIVE_ENTRIES` 20,000 caps + hardened `read_rar_entries_with_bins` passing `-p-`, trailing separator, and `Stdio::null()` with isolated fallback `TempDir` for `bsdtar`, mode-only link detection in `parse_bsdtar_listing`, `/bin/kill` fallback and joined reader threads on success in `run_with_timeout`), zero-allocation `natural_cmp`, `scrub_and_flatten_entries` (OS junk & non-image scrubbing + root flattening with case-insensitive collision resolution), bounded `non_destructive_output_path`, synced `build_zip_tempfile`/`build_sevenz_tempfile` (LZMA2, real 7z, no fallback)/`build_tar_tempfile` (GNU header for long filenames, mode 0644, mtime 0) sharing `validated_file_entries` duplicate/unsafe checks, `copy_file_noclobber` with error cleanup, and atomic `persist_noclobber` writers (`write_comic_archive`, `write_comic_archive_noclobber`, `write_zip_max_compression`) with staged `@listfile` native `rar` (`Stdio::null()`) support for `.cbr`.
- `src/pipeline.rs` — `process_comic` / `process_comic_with_progress` (rejecting non-regular source files via `metadata()?.is_file()`) returning `ProcessResult` with `output_path: Option<PathBuf>` (`None` on `dry_run = true`, `Some(path)` on real writes) via `write_comic_archive_noclobber`.
- `src/i18n/` — Exact 44-language `Language` enum, native names, system locale detection, full localized UI/tooltip/extra bundles (`locales_a.rs`, `locales_b.rs`), theme labels, Cancel/status strings, and batch summary formatter.
- `src/menu.rs` — Localized native macOS menu bar via `muda 0.22` (`MenuLabels::for_language`, `install_native_menu_localized`, `NativeMenu::update_language`).
- `src/app/` — `theme.rs` (exact Nuflow `eink_visuals`, `CornerRadius::ZERO`, zero shadows, Lucide PNG loader, `DejaVuFallback` on `Proportional`, `Monospace`, and `BitterBold`), `dialogs.rs` (About dialog with `#DC2626` heart + Settings dialog with distinct `W`/`H` `labelled_by` dimension inputs, committed-language validation errors, and `save_and_commit_settings` persistence), `console.rs` (compact filename-only log lines, `LogKind::Warning` AAA contrast, batch summary, and `build_console_layout_job`), `flags.rs` (language indicator badge), and `mod.rs` (batch-guarded native menu polling & language sync, `HashSet` queue dedup, localized `batch_drop_ignored` warning, filename-scoped remove tooltips, scrollable batch drop queue, background `std::thread` batch worker with progress bar & Cancel button, `labelled_by` format/archive/W/H controls, resize bounds, toggles, read-only selectable styled `LayoutJob` console).

## Visual & Design Invariants

- **Paper (Light)**: `#FFFFFF` bg, `#000000` ink, `#E8E8E8` hover, `#D8D8D8` track.
- **Inverted (Dark)**: `#000000` bg, `#FFFFFF` ink, `#262626` hover, `#484848` track.
- **Corner radius**: `0px` everywhere (`CornerRadius::ZERO` / `rounded-none`).
- **Typography**: `BitterPro-Regular.ttf`, `BitterPro-Bold.ttf`, `DejaVuSans.ttf` fallback, monospace for console logs, sizes, and source code.
- **Icons**: Lucide monochrome icons (`assets/icons/`, ISC licensed) and 512×512 woodcut Newfoundland dog compressing comic books (`assets/icon.png` / `assets/icon.ico`).
- **About heart**: `#DC2626`.

## Release & Verification Commands

- `cargo fmt --check`
- `cargo test --locked`
- `NUFRAME_CORPUS_DIR=/path/to/comics cargo test --locked --test corpus_tests -- --ignored --nocapture` (optional real-world comic corpus runner; `tests/corpus/` includes 5 `.cbz` + 1 ZIP-backed `.cbr` CC0 fixtures documented in `tests/corpus/CORPUS.md` and `tests/corpus/LICENSE-CORPUS.md`)
- `cargo clippy --locked --all-targets -- -D warnings`
- `bash scripts/check-version-sync.sh` (requires both `Cargo.lock` and `package-lock.json`)
- `bash scripts/build-universal.sh` (3 macOS DMGs: `universal`, `apple-silicon`, `intel`; scales `icon_512x512@2x.png` to `1024×1024` and writes Finder `.DS_Store` layout with `assets/dmg_background.png` when Finder is available)
- `bash scripts/build-appimage.sh` (Linux AppImage for `x86_64` or `aarch64`, pins `appimagetool 1.9.1` with SHA-256 verification)
- `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1` (Windows x64 portable `.zip` + Inno Setup `.exe`; pass `-RequireInstaller` to fail if `ISCC.exe` is missing)
- `assets/dmg_background.png` (`660×440`) matches Nuflow's DMG style and shows `v0.0.4` in the header; regenerate on every version bump.

## Nightly Builds, Release Promotion & Automation

- **Nightly macOS build** (`.github/workflows/nightly-macos.yml`): runs daily at **02:30 UTC** (or manually via **Actions → Nightly macOS → Run workflow**), executes verification gates (`cargo fmt --check`, `cargo check/test/clippy --locked`), builds the 3 DMGs via `scripts/build-universal.sh`, and uploads them as `nightly-macos-<version>-<sha>` with **30-day retention**.
- **Promoting a nightly to a release**: dispatch `.github/workflows/release.yml` with `macos_run_id` set to the nightly run ID. `fetch-macos-nightly` validates the run ID, workflow path, `success` conclusion, and exact **`head_sha == github.sha`** before reusing the 3 DMGs alongside fresh Windows and Linux builds.
- **Release checksums & notes**: `publish-release` emits per-file `*.sha256` checksums plus verified `SHA256SUMS.txt`, extracts the matching `## [<version>]` section from `CHANGELOG.md`, and appends macOS Gatekeeper, Windows SmartScreen, and Linux AppImage install notes.
- **Dependabot auto-merge** (`.github/workflows/dependabot-auto-merge.yml`): automatically squash-merges **patch** updates (`semver-patch`) once CI passes; minor/major updates wait for manual review.
- **Toolchain & lockfiles**: Rust **1.95+** (`rust-version` in `Cargo.toml`; `eframe`/`egui` 0.38 require 1.95, and `parlance` is pinned to 0.1.1 in `Cargo.lock` because 0.1.2 requires Rust 1.96). CI/nightly/release pin toolchain `1.95`. `package-lock.json` is committed (`0.0.4`, 0 vulnerabilities); `Cargo.lock` must be regenerated locally via `cargo generate-lockfile` when missing before `--locked` CI/release runs. GitHub repository settings are configured like Nuflow/Nufolio: **Actions → Read and write permissions**, **Allow auto-merge**, and **Automatically delete head branches** are enabled, and branch protection on `main` requires `Rust & Packaging (Windows)`, `Rust & AppImage Packaging (x86_64)`, `Rust & AppImage Packaging (aarch64)`, and `Preview App (Web)` (excluding macOS so queued macOS runners never block merges).

## Important Implementation Notes

- **`.cb7`/`.cbt`**: real 7z (pure-Rust `sevenz-rust2`, features `aes256,bzip2,compress,deflate,ppmd`) and tar (`tar`, GNU header for long filenames, no xattr) in both directions, same caps/NR-06 pre-filter/noclobber atomic writes as ZIP; used-zip-fallback stays CBR-only. Generic `.zip`/`.rar`/`.7z`/`.tar` extensions are intentionally not accepted as input.
- **`.cbr` writing**: Because RAR creation is proprietary, pure Rust writes ZIP archives (Stored for JPEG/WebP/PNG pages, DEFLATE-9 for text/XML). If a user selects `.cbr`, `write_comic_archive` invokes the system `rar` CLI when installed; otherwise it writes ZIP bytes with the `.cbr` extension (noted in console details).
- **Web preview**: The interactive web preview in `src/preview/` (`nuframe_prefs_v0_0_4` with `v0_0_1` fallback, validated via `sanitizePrefs`) showcases the exact E-Ink UI, 44-language localization across queue/console/modals/explorer, dual themes with WCAG AA disabled contrast, modal focus traps + `Escape` + keyboard language listbox navigation, `.eink-focus` rings, settings validation, dry-run console simulation (with `ComicInfo.xml` preservation, natural sorting, warning styling, and explicit `[Simulated]` disclosure for dropped files and demo output-folder selection), real canvas 4-level E-Ink grayscale/image compression demo, About dialog, and Rust repository source explorer.
- **Fuzz targets (`fuzz/`)**: 7 separate nightly-only `cargo-fuzz` targets (`path_predicate`, `zip_reader`, `sevenz_reader`, `tar_reader`, `rar_listing`, `image_decode`, `image_headers`); excluded from stable CI builds.
- **Environment verification**: Rust tests compile and run via local Rust 1.95+ or GitHub Actions CI.
