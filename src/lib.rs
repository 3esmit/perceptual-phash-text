#![doc = include_str!("../README.md")]
//! Text fingerprints compatible with pHash's ph_texthash.
#![forbid(unsafe_code)]

mod algorithm;
mod prepare;
mod symbol;

/// Return pairs of fingerprint and exclusive UTF-8 byte end offset.
///
/// Offsets refer to the space-joined words after NFKC normalization and
/// Unicode case folding. Fewer than three words yield None. Otherwise the
/// vector is empty until at least 149 ASCII letters or digits are present.
pub fn hash(input: &str) -> Option<Vec<[u64; 2]>> {
    algorithm::fingerprint(input)
}

#[test]
fn distinguishes_short_text_from_an_incomplete_window() {
    assert_eq!(hash(&"a".repeat(149)), None);
    assert_eq!(hash("a b c"), Some(Vec::new()));
}

#[test]
fn returns_offsets_in_the_normalized_text() {
    let input = format!("Ａ...Ａ \t {}", "a".repeat(147));
    assert_eq!(hash(&input), Some(vec![[12_714_664_416_772_096_000, 151]]));
}

#[test]
fn ignores_short_and_normalizes_unicode_text() {
    assert_eq!(hash("Só duas!"), None);
    let key = hash(&"Ａção Straße, CAFÉ １２３. ".repeat(14));
    assert!(key.is_some());
    assert_eq!(key, hash(&"ação strasse cafe\u{301} 123 ".repeat(14)));
}

#[test]
fn uses_unicode_16_for_word_boundaries_and_normalization() {
    assert!(hash("a b \u{a7f1}").is_none());
    assert!(hash("a b \u{1c89}").is_some());
    assert_eq!(hash("a b \u{1c89}"), hash("a b \u{1c8a}"));
}
