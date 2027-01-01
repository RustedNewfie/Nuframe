//! Property-based tests (`proptest`) for archive path safety predicates and
//! natural filename sorting. Isolated here so slim Linux CI can skip pulling
//! the `proptest` dev-dependency without filtering individual test names.

use nuframe_comic_optimizer::types::is_safe_archive_path;

proptest::proptest! {
    #[test]
    fn safe_path_predicate_rejects_traversal_and_reserved(
        seg in "[a-zA-Z0-9_.-]{0,12}",
        prefix in proptest::sample::select(vec!["", "/", "\\", "../", "a/../", "a/./", "a//"]),
    ) {
        let candidate = format!("{prefix}{seg}");
        if !prefix.is_empty() {
            proptest::prop_assert!(!is_safe_archive_path(&candidate), "{candidate:?}");
        }
    }

    #[test]
    fn safe_path_predicate_rejects_control_and_ads(
        name in "[a-z]{1,8}",
        bad in proptest::sample::select(vec![':', '<', '>', '"', '|', '?', '*', '\u{1}', '\u{7f}']),
    ) {
        let candidate = format!("{name}{bad}.jpg");
        proptest::prop_assert!(!is_safe_archive_path(&candidate), "{candidate:?}");
        proptest::prop_assert!(!is_safe_archive_path("CON.jpg"));
        proptest::prop_assert!(!is_safe_archive_path("dir/nul"));
        proptest::prop_assert!(!is_safe_archive_path("trailing./x.jpg"));
        proptest::prop_assert!(is_safe_archive_path("chapter 1/001.jpg"));
    }

    #[test]
    fn natural_cmp_is_antisymmetric(
        a in "[a-zA-Z0-9]{0,10}",
        b in "[a-zA-Z0-9]{0,10}",
    ) {
        use nuframe_comic_optimizer::archive::natural_cmp;
        proptest::prop_assert_eq!(natural_cmp(&a, &b), natural_cmp(&b, &a).reverse());
        proptest::prop_assert_eq!(natural_cmp(&a, &a), std::cmp::Ordering::Equal);
    }
}
