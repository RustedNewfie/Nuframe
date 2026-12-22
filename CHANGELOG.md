# Changelog

All notable changes to **Nuframe - CBR/CBZ Comic Optimizer** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- Corrected `SKILL.md` verification commands to use `--locked` (matching README and CI) and documented the enabled GitHub repository settings and branch protection instead of conditional setup notes.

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

