#![no_main]
use libfuzzer_sys::fuzz_target;
use nuframe_comic_optimizer::imaging::decode_image_with_limits;

fuzz_target!(|data: &[u8]| {
    // Bounded decoder must reject or decode without panicking/OOM.
    let _ = decode_image_with_limits(data);
});
