# Nuframe User Guide (`v0.0.1`)

**Nuframe** is a batch CBR/CBZ comic book optimizer designed for e-readers and compact comic libraries, styled with the monochrome E-Ink interface shared by **Nuflow** and **Nufolio**.

## Quick Start

1. **Add comics**: Click **Add comics** or drag and drop `.cbz` / `.cbr` files into the scrollable queue.
2. **Choose output folder**: Click **Output folder** to select where optimized comics should be saved. Nuframe never overwrites existing files — if a filename already exists, it adds `-1`, `-2`, etc.
3. **Select image format & quality**:
   - **JPEG** *(default, quality `80`)* — best balance of size and compatibility; transparent areas are composited over white.
   - **WebP** *(lossy quality `80` or **Lossless WebP**)* — smallest comic file sizes for modern readers.
   - **PNG** — lossless RGBA encoding; ideal with 4-level E-Ink grayscale.
4. **Select output archive**: Choose **`.cbz (ZIP)`** (maximum DEFLATE level 9 compression) or **`.cbr`**. Note: if the system `rar` command is not installed, `.cbr` output uses maximum ZIP DEFLATE-9 compression with the `.cbr` extension, which modern readers open automatically.
5. **Resize & cleanup options**:
   - **Max dimensions**: Defaults to **800 × 1280 px**. Smaller images are left untouched. Allowed bounds are **240–4,320 px** width and **320–7,680 px** height.
   - **Remove non-image / OS junk files**: Removes `.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`, and non-image trash files.
   - **Flatten images to archive root**: Moves images out of nested sub-folders directly into the root of the archive, renaming duplicates safely (`page_1.jpg`).
   - **Convert to 4-level E-Ink grayscale** *(off by default)*: Quantizes luminance to `0, 85, 170, 255` while preserving alpha. Pair with **Lossless WebP** or **PNG** to preserve exact levels.
6. **Preview safely**: Click **Preview** to run the full pipeline inside temporary storage without writing output files. Review filename-only size changes (`orig→new MB (% saved)`), cleanup counts, and the bold summary inside the selectable console (`Cmd+A` / `Cmd+C`).
7. **Convert**: Click **Convert** to save the optimized comic archives.

## Settings

Open **Settings** from the top bar to persist your preferences in `settings.cfg`:
- **Default max dimensions** (width `240–4,320 px`, height `320–7,680 px`)
- **App language** (44 languages with live tooltips)
- **Appearance theme**: **Paper (Light)** or **Inverted (Dark)**

## Installing Prebuilt Packages

- **macOS (3 DMGs)**: Open `Nuframe-0.0.1-universal.dmg`, `Nuframe-0.0.1-apple-silicon.dmg`, or `Nuframe-0.0.1-intel.dmg` and drag **Nuframe.app** into **Applications**.
- **Windows (x64)**: Run `Nuframe-0.0.1-windows-x64-setup.exe` (Inno Setup) or extract `Nuframe-0.0.1-windows-x64-portable.zip`.
- **Linux (AppImage)**: Make `Nuframe-0.0.1-linux-x86_64.AppImage` or `Nuframe-0.0.1-linux-aarch64.AppImage` executable (`chmod +x`) and launch it.
- **First-launch notes**: On macOS (ad-hoc signed), if Gatekeeper blocks the first launch, open **System Settings → Privacy & Security** and click **Open Anyway** next to the Nuframe message (on macOS 15+ the old right-click → **Open** shortcut no longer bypasses Gatekeeper), or run `xattr -dr com.apple.quarantine /Applications/Nuframe.app` in Terminal. On Windows (unsigned), click **More info** → **Run anyway**. Verify downloads against `SHA256SUMS.txt` or per-file `*.sha256`.

## Testing & Sample Corpus

Nuframe ships with 6 tiny CC0 synthetic sample archives in `tests/corpus/` (`5` `.cbz` and `1` ZIP-backed `.cbr`). Developers can run them with `cargo test --test corpus_tests`, or dry-run a personal folder of `.cbz`/`.cbr` files (read-only) with `NUFRAME_CORPUS_DIR=/path/to/comics cargo test --test corpus_tests -- --nocapture`.

## Support

- Website: [RustedNewfie.github.io](https://RustedNewfie.github.io)
- Email: [RustedNewfie@iCloud.com](mailto:RustedNewfie@iCloud.com)
