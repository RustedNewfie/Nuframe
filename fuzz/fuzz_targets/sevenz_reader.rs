#![no_main]
use libfuzzer_sys::fuzz_target;
use nuframe_comic_optimizer::archive::read_sevenz_entries_with_limits;
use std::io::Write;

fuzz_target!(|data: &[u8]| {
    let Ok(mut tmp) = tempfile::NamedTempFile::new() else {
        return;
    };
    if tmp.write_all(data).is_err() {
        return;
    }
    // Small caps keep fuzz iterations fast; must never panic or exceed caps.
    if let Ok(entries) = read_sevenz_entries_with_limits(tmp.path(), 64 * 1024, 256 * 1024) {
        let total: usize = entries.iter().map(|(_, b, _)| b.len()).sum();
        assert!(total <= 256 * 1024);
    }
});
