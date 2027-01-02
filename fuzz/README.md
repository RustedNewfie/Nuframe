# Fuzz targets (NR-14 / NA-15)

`cargo-fuzz` targets for the archive path predicate, the capped ZIP/7z/tar
readers, the `unrar`/`bsdtar` listing parsers, the bounded image decoder, and
the PNG/WebP/TIFF/GIF header scanners. They live in a separate workspace so
normal CI (`cargo check/test/clippy --locked --all-targets`, stable Rust 1.95)
never builds them.

Run locally with a nightly toolchain:

```sh
cargo install cargo-fuzz
cargo +nightly fuzz run path_predicate
cargo +nightly fuzz run zip_reader
cargo +nightly fuzz run sevenz_reader
cargo +nightly fuzz run tar_reader
cargo +nightly fuzz run rar_listing
cargo +nightly fuzz run image_decode
cargo +nightly fuzz run image_headers
```

There is no CI coverage job or gate (the informational `cargo llvm-cov`
job was removed in 0.0.5); these targets are also not built by stable CI.

Seed corpus lives in `fuzz/corpus/<target>/` (NR2-11). Scheduled nightly
fuzzing runs via `.github/workflows/fuzz.yml` (weekly, 60 s per target),
exercising the hardened path predicate (`conin$`/`conout$`/`clock$`, bidi and
zero-width invisible chars), `parse_bsdtar_listing` trailing-space preservation,
and solid-7z skipped-bytes drain caps.
