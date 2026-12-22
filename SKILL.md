---
name: "nuframe-comic-optimizer"
description: "Architecture, conventions, CBZ/CBR archive semantics, E-Ink UI tokens, and cross-platform build rules for Nuframe v0.0.1."
---

# Nuframe Engineering Guide (`v0.0.1`)

Nuframe mirrors the repository architecture, E-Ink monochrome theme system, Bitter Pro typography, Lucide icon licensing, About dialog, 44-language framework, and 3-DMG + Windows + Linux AppImage release pipeline of **`RustedNewfie/Nuflow`** and **`RustedNewfie/Nufolio`**.

## Core Modules

- `src/types.rs` — `AppTheme` (`Paper (Light)` / `Inverted (Dark)`), `OutputFormat` (`JPEG`, `WebP`, `PNG`), `ArchiveFormat` (`CBZ`, `CBR`), `Settings`, `Stats`, `Prefs`, `settings.cfg` load/save, resize bounds validation (`240–4,320 px` width × `320–7,680 px` height), and POSIX + Windows archive path-traversal guards (`is_safe_archive_path`).
- `src/imaging.rs` — `apply_eink_grayscale` (exact 4-level luminance quantization `0, 85, 170, 255` preserving alpha), `resize_if_needed` (Lanczos3, smaller images untouched), and `encode_image` (JPEG alpha composited over pure white, WebP lossy/lossless, PNG RGBA).
- `src/archive.rs` — `read_comic_entries` (ZIP magic-byte detection + `unrar`/`bsdtar` fallback for RAR-backed `.cbr`), `scrub_and_flatten_entries` (OS junk & non-image scrubbing + root flattening with case-insensitive collision resolution), `non_destructive_output_path`, and `write_comic_archive` (maximum DEFLATE level 9; uses system `rar` if available for `.cbr`, otherwise writes ZIP DEFLATE-9 with `.cbr` extension and flags `cbr_zip_fallback`).
- `src/pipeline.rs` — `process_comic` orchestrating dry-run (`tempfile::TempDir`) and non-destructive output writes.
- `src/i18n/mod.rs` — Exact 44-language `Language` enum, native names, system locale detection, localized theme labels, and batch summary formatter.
- `src/menu.rs` — Native macOS menu bar via `muda 0.22`.
- `src/app/` — `theme.rs` (exact Nuflow `eink_visuals`, `CornerRadius::ZERO`, zero shadows, Lucide PNG loader), `dialogs.rs` (About dialog with `#DC2626` heart + Settings dialog), `console.rs` (compact filename-only log lines and batch summary), `flags.rs` (language indicator badge), and `mod.rs` (scrollable batch drop queue, format selector directly above quality slider, archive format toggle, resize bounds, toggles, copyable console).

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
- `NUFRAME_CORPUS_DIR=/path/to/comics cargo test --locked --test corpus_tests -- --nocapture` (optional real-world comic corpus runner; `tests/corpus/` includes 5 `.cbz` + 1 ZIP-backed `.cbr` CC0 fixtures documented in `tests/corpus/CORPUS.md` and `tests/corpus/LICENSE-CORPUS.md`)
- `cargo clippy --locked --all-targets -- -D warnings`
- `bash scripts/check-version-sync.sh`
- `bash scripts/build-universal.sh` (3 macOS DMGs: `universal`, `apple-silicon`, `intel`)
- `bash scripts/build-appimage.sh` (Linux AppImage for `x86_64` or `aarch64`)
- `pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1` (Windows x64 portable `.zip` + Inno Setup `.exe`)
- `assets/dmg_background.png` (`660×440`) matches Nuflow's DMG style and shows `v0.0.1` in the header; regenerate on every version bump.

## Nightly Builds, Release Promotion & Automation

- **Nightly macOS build** (`.github/workflows/nightly-macos.yml`): runs daily at **02:30 UTC** (or manually via **Actions → Nightly macOS → Run workflow**), executes verification gates (`cargo fmt --check`, `cargo check/test/clippy --locked`), builds the 3 DMGs via `scripts/build-universal.sh`, and uploads them as `nightly-macos-<version>-<sha>` with **30-day retention**.
- **Promoting a nightly to a release**: dispatch `.github/workflows/release.yml` with `macos_run_id` set to the nightly run ID. `fetch-macos-nightly` validates the run ID, workflow path, `success` conclusion, and exact **`head_sha == github.sha`** before reusing the 3 DMGs alongside fresh Windows and Linux builds.
- **Release checksums & notes**: `publish-release` emits per-file `*.sha256` checksums plus verified `SHA256SUMS.txt`, extracts the matching `## [<version>]` section from `CHANGELOG.md`, and appends macOS Gatekeeper, Windows SmartScreen, and Linux AppImage install notes.
- **Dependabot auto-merge** (`.github/workflows/dependabot-auto-merge.yml`): automatically squash-merges **patch** updates (`semver-patch`) once CI passes; minor/major updates wait for manual review.
- **Toolchain & lockfiles**: Rust **1.95+** (`rust-version` in `Cargo.toml`; `eframe`/`egui` 0.38 require 1.95, and `parlance` is pinned to 0.1.1 in `Cargo.lock` because 0.1.2 requires Rust 1.96). CI/nightly/release pin toolchain `1.95`. `Cargo.lock` and `package-lock.json` are committed; all CI workflows and build scripts use `--locked` / `npm ci`. GitHub repository settings are configured like Nuflow/Nufolio: **Actions → Read and write permissions**, **Allow auto-merge**, and **Automatically delete head branches** are enabled, and branch protection on `main` requires `Rust & Packaging (Windows)`, `Rust & AppImage Packaging (x86_64)`, `Rust & AppImage Packaging (aarch64)`, and `Preview App (Web)` (excluding macOS so queued macOS runners never block merges).

## Important Implementation Notes

- **`.cbr` writing**: Because RAR creation is proprietary, pure Rust writes maximum-compression ZIP DEFLATE-9 archives. If a user selects `.cbr`, `write_comic_archive` invokes the system `rar` CLI when installed; otherwise it writes DEFLATE-9 ZIP bytes with the `.cbr` extension (noted in console details).
- **Web preview**: The interactive web preview in `src/preview/` showcases the exact E-Ink UI, 44 languages, dual themes, settings validation, dry-run console simulation, real canvas 4-level E-Ink grayscale/image compression demo, About dialog, and Rust repository source explorer.
- **Environment verification**: Rust tests compile and run via local Rust 1.95+ or GitHub Actions CI.
