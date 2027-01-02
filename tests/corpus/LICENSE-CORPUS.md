# Open Source & Public Domain Corpus License Declaration

All **6 sample comic archive fixtures** in `tests/corpus/` (`5` `.cbz` archives and `1` `.cbr` archive) are **100% synthetic test files** created specifically for **Nuframe** and dedicated to the **Public Domain / CC0 1.0 Universal** (also covered by the repository MIT License).

## Clearance & Notes

- **Artwork & Pages**: Every embedded image (`.png`, `.jpg`, `.webp`, `.gif`) is a procedurally generated geometric shape, solid color block, or luminance gradient produced with ImageMagick for automated testing.
- **Metadata & Junk Entries**: Files such as `ComicInfo.xml`, `notes.txt`, `readme.txt`, `.DS_Store`, `__MACOSX/._*`, `Thumbs.db`, and `desktop.ini` contain tiny placeholder text bytes.
- **`.cbr` Fixture Format**: Because proprietary RAR archive creation is not bundled, `tests/corpus/cbr/atlantic_zip_disguised.cbr` is a **ZIP-deflated** comic archive using the `.cbr` extension (which validates Nuframe's magic-byte `.cbr` reader). To test true RAR-backed `.cbr` archives locally when `unrar` or `bsdtar` is installed, pass `NUFRAME_CORPUS_DIR=/path/to/your/comics` to `cargo test --test corpus_tests -- --ignored --nocapture`.
- **No Copyright Infringement**: Zero commercial, copyrighted, or DRM-protected comic pages are included. Synthetic negative fixtures (such as the encrypted-ZIP rejection check) are generated directly in `tests/archive_tests.rs` rather than stored here.
