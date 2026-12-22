<p align="center">
  <img src="assets/banner.png" alt="Nuframe — CBR/CBZ Comic Optimizer" width="100%" />
</p>

# Nuframe — CBR/CBZ Comic Optimizer (`v0.0.1`)

Batch-optimize `.cbr` and `.cbz` comic book archives in a fast, native **Rust** desktop app (`eframe` / `egui`) with the high-contrast monochrome **E-Ink GUI** shared across **Nuflow** and **Nufolio**.

> Companion to [`RustedNewfie/Nuflow`](https://github.com/RustedNewfie/Nuflow) and [`RustedNewfie/Nufolio`](https://github.com/RustedNewfie/Nufolio).

## Features

- **Batch & drag-and-drop scrollable queue** — add one or many `.cbz`/`.cbr` archives via button or drag-and-drop.
- **Selectable output image format** (positioned directly above the quality slider):
  - **JPEG** *(default)* — quality `80`, alpha composited over white (`image/jpeg`).
  - **WebP** — lossy quality `80` or optional lossless encoding (`image/webp`).
  - **PNG** — lossless RGBA encoding (`image/png`).
- **Proportional resizing & persistent Settings defaults** — defaults to **800 px max width × 1280 px max height** (smaller images stay untouched), enforces bounds (**240–4,320 px** width, **320–7,680 px** height) with live validation prompts, and persists defaults + language + theme in `settings.cfg`.
- **Archive root flattening** — moves page images out of nested sub-folder(s) directly to the root of the archive with case-insensitive collision-free naming.
- **OS junk & non-image scrubbing** — toggleable removal of `.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`, and non-image trash files.
- **Selectable archive container** — export as **`.cbz`** (maximum ZIP DEFLATE level 9) or **`.cbr`** (uses system `rar` CLI when installed; otherwise writes maximum-compression ZIP DEFLATE-9 with the `.cbr` extension, which modern comic readers open transparently).
- **Safe dry-run preview & copyable console** — runs the full pipeline in `tempfile` temporary storage, reporting compact filename-only changes (`orig→new MB (% saved)`), non-zero cleanup counts, and a bold batch efficiency summary (`<success> out of <total> successfully converted - Saved <saved MB> (<% saved>)`). Selectable via mouse or `Cmd+A` / `Cmd+C`.
- **Non-destructive output** — saves `<comicbook>.cbz` or `<comicbook>.cbr` into the user-selected output folder without overwriting existing files (auto-suffixing `-1`, `-2`, ... on collisions).
- **Optional 4-level E-Ink grayscale** *(off by default)* — quantizes luminance to exact levels `0, 85, 170, 255` while preserving alpha. Pair with **Lossless WebP** or **PNG** to preserve exact values.
- **Dual monochrome E-Ink themes** — **Paper (Light)** (`#FFFFFF` / `#000000`) and **Inverted (Dark)** (`#000000` / `#FFFFFF`), selectable inside **Settings**.
- **44-language UI & hover tooltips** — matching Nuflow and Nufolio's 44-language set.
- **Bundled typography & icons** — **Bitter Pro** (`Regular` & `Bold`, SIL OFL) with `DejaVuSans` fallback, **Lucide** monochrome icons (ISC), and the custom Nuframe Newfoundland dog woodcut icon.

## Folder Structure

```text
assets/                 Fonts, Lucide PNGs, licenses, app icon (.png/.ico), DMG background, banner
installer/
  linux/                .desktop entry & AppStream metainfo XML
  windows/              Inno Setup script (nuframe.iss)
scripts/                macOS 3-DMG, Linux AppImage, Windows .zip/.exe & version-sync scripts
src/
  app/                  egui UI shell (mod.rs, theme.rs, dialogs.rs, console.rs, flags.rs)
  i18n/                 44-language UI & tooltip localization
  archive.rs            CBZ/CBR reading, OS junk scrubbing, root flattening, max DEFLATE-9 zip writer
  imaging.rs            Lanczos3 resize, JPEG/WebP/PNG encoding, 4-level E-Ink grayscale
  menu.rs               Native macOS menu bar via muda
  pipeline.rs           Dry-run tempfile & non-destructive batch runner
  types.rs              Settings, themes, formats, bounds validation, settings.cfg persistence
  preview/              Interactive web preview (React + Vite + Tailwind)
tests/                  Rust unit, integration & corpus tests (tests/corpus/: 5 .cbz + 1 .cbr CC0 fixtures)
```

## Build & Verification

```sh
cargo fmt --check
cargo test
NUFRAME_CORPUS_DIR=/path/to/comics cargo test --test corpus_tests -- --nocapture
cargo clippy --all-targets -- -D warnings
bash scripts/check-version-sync.sh
```

Packaging targets (parity with Nuflow & Nufolio):
- **macOS (3 DMGs)**: `bash scripts/build-universal.sh` → `Nuframe-0.0.1-universal.dmg`, `Nuframe-0.0.1-apple-silicon.dmg`, `Nuframe-0.0.1-intel.dmg`
- **Windows x64**: `pwsh -File scripts/build-windows.ps1` → `Nuframe-0.0.1-windows-x64-portable.zip` + `Nuframe-0.0.1-windows-x64-setup.exe` (Inno Setup)
- **Linux AppImage**: `bash scripts/build-appimage.sh` → `Nuframe-0.0.1-linux-x86_64.AppImage` and `Nuframe-0.0.1-linux-aarch64.AppImage`
- **CI, Nightly & Release Promotion**: `.github/workflows/ci.yml` (Windows, Linux x86_64/aarch64, web preview via `npm ci`), `nightly-macos.yml` (3 DMGs daily at 02:30 UTC, 30-day artifact `nightly-macos-<version>-<sha>`), `release.yml` (all 7 targets, SHA-verified `macos_run_id` promotion, `SHA256SUMS.txt` + per-file `*.sha256`, extracted `CHANGELOG.md` notes), and `dependabot-auto-merge.yml` (patch-only).
- **Before your first CI build**: generate and commit `Cargo.lock` (`cargo generate-lockfile` / `cargo test` on Rust 1.92+) since all scripts and workflows enforce `--locked`; `package-lock.json` is not yet committed (because `esbuild@0.25` conflicts with `vite@8.4`'s optional peer range — align `esbuild` to `^0.27` or run `npm install --legacy-peer-deps --package-lock-only` and commit `package-lock.json`).

> Note: `cargo` is not installed in the web-preview container, so Rust compilation and `cargo test` are unverified in this environment and should be run on macOS, Windows, or Linux (or via GitHub Actions).

## License & Credits

- **MIT License** — © 2026 [RustedNewfie](https://RustedNewfie.github.io) (`RustedNewfie@iCloud.com`)
- **Fonts**: Bitter Pro (SIL Open Font License — see `assets/FONT-LICENSE.txt`) & DejaVu Sans
- **Icons**: [Lucide Icons](https://lucide.dev) (ISC — see `assets/LUCIDE-LICENSE.txt`)
