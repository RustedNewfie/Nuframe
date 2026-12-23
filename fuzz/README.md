# Fuzz targets (NR-14)

`cargo-fuzz` targets for the archive path predicate, the capped ZIP
reader, and the bounded image decoder. They live in a separate workspace
so normal CI (`cargo check/test/clippy --locked --all-targets`, stable
Rust 1.95) never builds them.

Run locally with a nightly toolchain:

```sh
cargo install cargo-fuzz
cargo +nightly fuzz run path_predicate
cargo +nightly fuzz run zip_reader
cargo +nightly fuzz run image_decode
```

Coverage is measured informationally in CI (`cargo llvm-cov`, job
"Coverage (informational)", `continue-on-error`) — it is not a gate.
