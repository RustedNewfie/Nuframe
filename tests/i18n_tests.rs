use nuframe_comic_optimizer::i18n::Language;
use std::collections::HashSet;

#[test]
fn forty_four_unique_languages_match_nuflow_set() {
    assert_eq!(Language::ALL.len(), 44);
    let mut codes = HashSet::new();
    let mut names = HashSet::new();
    for lang in Language::ALL {
        assert!(codes.insert(lang.code()), "duplicate code: {}", lang.code());
        assert!(
            names.insert(lang.native_name()),
            "duplicate native name: {}",
            lang.native_name()
        );
        assert!(lang.tr().label_made_with.contains('♥'));
        assert!(!lang.theme_light_label().is_empty());
        assert!(!lang.theme_dark_label().is_empty());
    }
}

#[test]
fn language_aliases_resolve() {
    assert_eq!(Language::from_code("en_US.UTF-8"), Some(Language::En));
    assert_eq!(Language::from_code("no"), Some(Language::Nb));
    assert_eq!(Language::from_code("tl"), Some(Language::Fil));
    assert_eq!(Language::from_code("es-ES"), Some(Language::Es));
}
