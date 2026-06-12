//! Regression tests for Kairo's core promise: never corrupt code-like tokens.

use kairo_core::Converter;

#[test]
fn code_tokens_survive_conversion() {
    let kairo = Converter::new();
    // Each token here must appear verbatim in the output.
    let cases = [
        ("getUserData wo yobu", "getUserData"),
        ("snake_case wo tukutte", "snake_case"),
        ("package.json wo mite", "package.json"),
        ("README wo mite", "README"),
        ("cache wo tuika site", "cache"),
        ("arctx no payload", "arctx"),
        ("version2 wo mite", "version2"),
    ];
    for (input, must_keep) in cases {
        let out = kairo.convert(input, "");
        assert!(out.contains(must_keep), "{must_keep:?} missing from {out:?}");
    }
}

#[test]
fn null_backend_keeps_kana_only() {
    use kairo_core::NullBackend;
    let kairo = Converter::with_backend(Box::new(NullBackend));
    // No kanji from the null backend, but code is still protected.
    let out = kairo.convert("getUserData wo naosite", "");
    assert!(out.contains("getUserData"));
    assert!(out.contains("なおして"));
}
