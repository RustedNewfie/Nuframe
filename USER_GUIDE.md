# Nuframe - Comic Optimizer User Guide (`v0.4.0`)

Welcome to **Nuframe - Comic Optimizer**, a batch comic book optimizer designed for e-readers and compact comic libraries, styled with the monochrome E-Ink interface shared by [Nuflow](https://github.com/RustedNewfie/Nuflow) and [Nufolio](https://github.com/RustedNewfie/Nufolio). Version `0.4.0` is unreleased (the latest published release is `v0.3.0`, so downloaded artifact names carry that version until `0.4.0` ships). Nuframe never modifies your source archives: optimized comics are written to a folder you choose, and a safe dry-run **Preview** shows exactly what will change before you convert.

## 1. Installation & Launching (macOS, Windows & Linux)

### macOS — Option A: Homebrew (Recommended)
```sh
brew install --cask rustednewfie/tap/nuframe
```

The cask removes the quarantine attribute from the installed app, so there is no Gatekeeper prompt on first launch. Nuframe is still ad-hoc signed and not notarized; Homebrew does not change that.

### macOS — Option B: Pre-Built `.dmg` Installer
Open `Nuframe-0.4.0-universal.dmg` (Apple Silicon + Intel), `Nuframe-0.4.0-apple-silicon.dmg`, or `Nuframe-0.4.0-intel.dmg` and drag **Nuframe.app** into **Applications**.

The app is ad-hoc signed, so Gatekeeper may block the first launch. On macOS 15+ the old right-click → **Open** shortcut no longer bypasses Gatekeeper; instead open **System Settings → Privacy & Security** and click **Open Anyway** next to the Nuframe message, or run `xattr -dr com.apple.quarantine /Applications/Nuframe.app` in Terminal.

### macOS — Option C: Building from Source
Requires Rust **1.95+** ([rustup.rs](https://rustup.rs)) and the Xcode Command Line Tools (`xcode-select --install`):

```sh
git clone https://github.com/RustedNewfie/Nuframe.git
cd Nuframe
cargo run --release
```

### Windows 11 / 10 (x64) — Option A: Standard Setup `.exe` Installer
Run `Nuframe-0.4.0-windows-x64-setup.exe` (Inno Setup). The installer is unsigned, so SmartScreen may warn on first launch — click **More info** → **Run anyway**. An optional installer task, **Register Nuframe in the "Open With" menu for comic archives**, adds Nuframe to Explorer's Open With menu for `.cbz`/`.cbr`/`.cb7`/`.cbt` without ever changing your default apps.

### Windows 11 / 10 (x64) — Option B: Portable `.zip`
Extract `Nuframe-0.4.0-windows-x64-portable.zip` anywhere and launch the executable; no installation required.

### Windows 11 / 10 (x64) — Option C: Building from Source
Requires Rust **1.95+** (`x86_64-pc-windows-msvc`) and Visual Studio Build Tools ("Desktop development with C++"):

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/build-windows.ps1
```

### Linux (`x86_64` & `aarch64`) — Option A: Pre-Built `.AppImage`
Make `Nuframe-0.4.0-linux-x86_64.AppImage` or `Nuframe-0.4.0-linux-aarch64.AppImage` executable (`chmod +x`) and launch it.

### Linux (`x86_64` & `aarch64`) — Option B: Building from Source
Requires Rust **1.95+** and the system development libraries `libgtk-3-dev`, `libxkbcommon-dev`, `pkg-config`, `desktop-file-utils`, and `file`:

```sh
bash scripts/build-appimage.sh
```

Verify downloads against `SHA256SUMS.txt` or the per-file `*.sha256` checksums published with each release.

## 2. Quick Start

1. **Add comics**: Click **Add comics**, drag and drop `.cbz` / `.cbr` / `.cb7` / `.cbt` files into the dashed drop zone inside the **Comic queue** card (each queued item shows its filename, file size, and **Remove** button), or open comics with Nuframe from your file manager: **Open With → Nuframe** in Finder (macOS, works whether Nuframe is already running or not) or Explorer (Windows, with the optional installer task above); comic paths passed on the command line (Windows/Linux, or a macOS terminal launch) also start in the queue. Files opened while a batch is running or a dialog is open are buffered and queued once Nuframe is idle; duplicates and unsupported files are reported in the log. If the About or Settings dialog is open, a drag-and-drop is blocked with a notice asking you to close the dialog first.
2. **Choose output folder**: Click **Output folder** to select where optimized comics should be saved. The current destination is shown in the **Output** line under the queue actions; **Reset output folder** returns to saving next to each source comic. Individual queue items can be removed with their **Remove** button (single-step undo restores them). Nuframe never overwrites existing files — if a filename already exists, it adds `-1`, `-2`, etc. Archives with no convertible pages fail without writing an empty output, page order is natural (`2` before `10`), and `ComicInfo.xml` metadata is preserved.
3. **Select image format & quality** in the **Optimization options** panel on the right (see section 3).
4. **Select output archive**: Choose **`.cbz (ZIP)`** (Stored pages, DEFLATE-9 text/XML), **`.cbr`**, **`.cb7 (7z)`**, or **`.cbt (tar)`** from the 2×2 grid. Input format is detected by content, so a misnamed archive still opens. Note: if the system `rar` command is not installed, `.cbr` output uses ZIP (Stored pages, DEFLATE-9 text/XML) with the `.cbr` extension, which modern readers open automatically.
5. **Resize & cleanup options** (see section 4).
6. **Preview safely**: Click **Preview** in the bottom footer of the **Comic queue** card to run the full pipeline inside temporary storage without writing output files (see section 5).
7. **Convert**: Click **Convert** to save the optimized comic archives.

## 3. Output Image Formats & Quality

- **JPEG** *(default, quality `80`, slider range `10`–`100`)* — best balance of size and compatibility; transparent areas are composited over white.
- **WebP** *(lossy quality `80` or **Lossless WebP**)* — smallest comic file sizes for modern readers.
- **PNG** — lossless encoding (`gray8`/`LA8`/`RGB8`/`RGBA8`); ideal with 4-level E-Ink grayscale.
- **Convert to 4-level E-Ink grayscale** *(optional, off by default)* — quantizes luminance to exact levels `0, 85, 170, 255` while preserving alpha. Pair with **Lossless WebP** or **PNG** to preserve exact levels; JPEG and lossy WebP will shift them.

## 4. Resizing & Cleanup Options

- **Max dimensions**: Defaults to **800 × 1280 px**. Pages are resized proportionally (Lanczos3); smaller images are left untouched. Allowed bounds are **240–4,320 px** width and **320–7,680 px** height.
- **Remove non-image / OS junk files**: Removes `.DS_Store`, `__MACOSX/`, `._*`, `Thumbs.db`, `desktop.ini`, and non-image trash files. Junk is filtered by name before reading, so oversized junk payloads do not consume memory. Pages convert in parallel (bounded worker pool) with the same deterministic page order and naming as sequential conversion.
- **Flatten images to archive root**: Moves images out of nested sub-folders directly into the root of the archive, renaming duplicates safely with case-insensitive collision-free names.

## 5. Preview vs. Convert & Reading the Log

- **Preview** runs the full pipeline inside temporary storage without writing output files. Review filename-only size changes (`orig→new MB (% saved)`), cleanup counts, and the bold batch summary (`<success> out of <total> successfully converted - Saved <saved MB> (<% saved>)`) inside the read-only, color-coded selectable console (`Cmd+A` / `Cmd+C`; warnings appear in high-contrast amber).
- **Convert** runs the same pipeline and writes the optimized archives to the chosen output folder, auto-suffixing `-1`, `-2`, ... instead of overwriting existing files. Source archives are never modified.
- Both **Preview** and **Convert** run in the background with a live progress bar (archive and page counts) and a **Cancel** button that stops between pages, archive entries (ZIP/7z/tar read and write), pipeline stages, and during external RAR listing/extraction, so the window stays responsive during large batches; Preview (dry-run) size is an estimate from converted pages, not a written archive; closing the window during a batch cancels and detaches the worker instead of hanging. A single page decode/encode or one archive entry's decompression cannot be interrupted mid-way. Mutating controls and macOS menu **Add comics…** / **Settings…** actions are locked while a batch runs.
- A corrupt page no longer aborts the whole comic: it is skipped, reported in the log in your language, and the remaining pages convert. The archive fails only when no page can be converted.
- Pages with EXIF orientation are rotated/flipped to appear as authored. Animated images (GIF/PNG/WebP) and multi-page TIFFs convert from the first frame/page with a log warning. `.cbt` (tar) output uses GNU headers so long comic paths are preserved intact.

### Color handling

Embedded ICC color profiles are not preserved: page pixels are treated as sRGB and the output carries no ICC profile (a warning is logged when a profile is dropped). CMYK JPEG pages are converted to RGB during decoding. For color-critical work, keep the original archive.

## 6. Settings & Themes

Open **Settings** from the top bar (or `Nuframe → Settings…` on macOS; native macOS menus update immediately when you change language) to save your preferences atomically to `settings.cfg` (if validation or saving fails, live settings remain unchanged and the error is shown inline; **Reset defaults** restores default dimensions and light theme while reverting any unsaved language draft back to your active language):
- **Default max dimensions** (width `240–4,320 px`, height `320–7,680 px`)
- **App language** (all 44 languages fully localized with live tooltips; painted vector flags in the picker). Until you save a valid choice, Nuframe follows your system language (invalid values in `settings.cfg` also fall back to system detection): on macOS it reads the global `AppleLanguages`/`AppleLocale` preferences (the bundle declares all 44 languages, so the per-app language setting in macOS System Settings also applies), elsewhere the `LC_ALL`/`LC_MESSAGES`/`LANG` environment, falling back to English
- **Appearance theme**: **Paper (Light)** or **Inverted (Dark)**

The **About** dialog shows version and contact links. Financial support is never expected; if Nuframe is useful to you, the **Star Nuframe on GitHub** button there opens the project page — a star helps more people discover Nuframe.

## 7. Troubleshooting & Known Limitations

- **macOS Gatekeeper blocks the first launch**: This applies to the DMG install; the Homebrew cask removes the quarantine attribute, so it shows no Gatekeeper prompt. The app is ad-hoc signed and not notarized either way. For a DMG install on macOS 15+, open **System Settings → Privacy & Security** and click **Open Anyway**, or run `xattr -dr com.apple.quarantine /Applications/Nuframe.app` in Terminal.
- **Windows SmartScreen warning**: The installer is unsigned; click **More info** → **Run anyway**.
- **`.cbr` output without `rar` installed**: Nuframe writes ZIP data with the `.cbr` extension. Modern comic readers open it transparently, but strict RAR-only tools may reject it; install the system `rar` command or export as `.cbz` instead.
- **Lossy re-encoding**: JPEG and lossy WebP permanently discard image detail. Choose **PNG** or **Lossless WebP** for exact pixels.
- **DRM-protected comics** are unsupported, including password-encrypted `.cbz` and `.cb7` archives.
- **Generic `.zip`/`.rar`/`.7z`/`.tar` files** are not accepted; rename comic archives to `.cbz`/`.cbr`/`.cb7`/`.cbt`.
- **Oversized or link-containing RAR archives** are rejected from their listing before extraction (entry/size caps, no symlink/hard-link entries, trailing spaces preserved), listings without entry sizes are refused, extraction runs under a disk quota (listed size + 16 MiB slack, polled every 250 ms) and is killed past it, pipe-cap overflows fail closed, and a hanging `unrar`/`bsdtar` is stopped by a timeout. Output archives are reproducible (fixed ZIP timestamps) and parent-directory synced after writing; if the chosen output folder is not writable, the batch reports one error and stops immediately. Peak memory is roughly the remaining original pages (archive cap 1 GiB) plus one bounded conversion chunk and per-worker decoded buffers (256 MiB budget; a single huge page or EXIF-rotated page past half the 512 MiB allocation cap forces one worker or rejects safely).

Support: [RustedNewfie.github.io](https://RustedNewfie.github.io) · [RustedNewfie@iCloud.com](mailto:RustedNewfie@iCloud.com)
