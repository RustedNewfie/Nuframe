#![no_main]
use libfuzzer_sys::fuzz_target;
use nuframe_comic_optimizer::archive::{parse_bsdtar_listing, parse_unrar_listing};

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let _ = parse_unrar_listing(text);
    let _ = parse_bsdtar_listing(text);
});
