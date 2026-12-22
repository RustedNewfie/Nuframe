# Nuframe Sample Comic Test Corpus

This directory contains **6 tiny synthetic comic book fixtures** (~20 KB total) exercised by `tests/corpus_tests.rs`.

| Archive | Container | Entries | What it tests |
| :--- | :--- | ---: | :--- |
| `cbz/harbor_nested_junk.cbz` | ZIP DEFLATE-9 (`.cbz`) | 6 | Multi-level subfolder flattening, duplicate basename collision (`001.png` → `001.jpg` & `001_1.jpg`), oversized RGBA resizing, small image preservation, `__MACOSX/`, `.DS_Store`, and `ComicInfo.xml` scrubbing |
| `cbz/foghorn_alpha_png.cbz` | ZIP DEFLATE-9 (`.cbz`) | 4 | Transparent RGBA composited onto white for JPEG, gradient quantization to exact 4-level E-Ink grayscale (`0, 85, 170, 255`), and Windows `Thumbs.db` / `desktop.ini` scrubbing |
| `cbz/lighthouse_mixed_formats.cbz` | ZIP DEFLATE-9 (`.cbz`) | 5 | Mixed `.jpg`, `.png`, `.gif`, and `.webp` decoding, `vol_1/` root flattening, and `notes.txt` non-image removal |
| `cbz/already_flat_small.cbz` | ZIP DEFLATE-9 (`.cbz`) | 2 | Already root-flattened images smaller than `800×1280 px` (confirms zero unwanted resizing or flattening) |
| `cbz/empty_no_images.cbz` | ZIP DEFLATE-9 (`.cbz`) | 2 | Archive containing only `readme.txt` and `.DS_Store` (confirms graceful `issues = 1` warning reporting) |
| `cbr/atlantic_zip_disguised.cbr` | ZIP DEFLATE-9 (`.cbr` ext) | 3 | Magic-byte `.cbr` reading without requiring `unrar`, `pages/` flattening, and `__MACOSX/` scrubbing |

## Running the Corpus Suite

```sh
cargo test --test corpus_tests
```

Optional read-only external corpus scan (never modifies source files):

```sh
NUFRAME_CORPUS_DIR=/path/to/comics cargo test --test corpus_tests -- --ignored --nocapture
```
