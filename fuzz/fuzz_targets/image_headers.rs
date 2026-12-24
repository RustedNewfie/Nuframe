#![no_main]
use libfuzzer_sys::fuzz_target;
use nuframe_comic_optimizer::imaging::{gif_frame_count, is_animated_image, tiff_page_count};

fuzz_target!(|data: &[u8]| {
    let _ = is_animated_image(data);
    let _ = tiff_page_count(data);
    let _ = gif_frame_count(data);
});
