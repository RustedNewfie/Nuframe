#![no_main]
use libfuzzer_sys::fuzz_target;
use nuframe_comic_optimizer::types::is_safe_archive_path;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        // Must never panic; a path accepted as safe must contain no
        // traversal, absolute, or ADS components.
        if is_safe_archive_path(s) {
            assert!(!s.starts_with('/') && !s.starts_with('\\'));
            assert!(!s.split(['/', '\\']).any(|seg| seg == ".." || seg == "."));
            assert!(!s.contains(':'));
        }
    }
});
