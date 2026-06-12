//! User/project dictionary loading reflected end-to-end through `Converter`.

use std::fs;

use kairo_core::Converter;

/// Build a temp TSV, return its path. Unique name per test to avoid clashes.
fn write_temp(name: &str, contents: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(name);
    fs::write(&path, contents).unwrap();
    path
}

#[test]
fn user_convert_entry_is_applied() {
    let path = write_temp("kairo_it_user_convert.tsv", "oira\tおいら\tnoun\t100\n");
    let kairo = Converter::with_extra_dictionaries(&[&path]);
    assert_eq!(kairo.convert("oira", ""), "おいら");
    let _ = fs::remove_file(&path);
}

#[test]
fn user_protect_token_is_kept_verbatim() {
    // A bare lowercase token that would otherwise be transliterated to kana.
    let path = write_temp("kairo_it_user_protect.tsv", "widget\n");
    let kairo = Converter::with_extra_dictionaries(&[&path]);
    let out = kairo.convert("widget wo tukutte", "");
    assert!(out.contains("widget"), "got: {out}");
    let _ = fs::remove_file(&path);
}

#[test]
fn user_entry_overrides_shipped_vocab() {
    let path = write_temp("kairo_it_user_override.tsv", "kansuu\tファンクション\n");
    let kairo = Converter::with_extra_dictionaries(&[&path]);
    assert_eq!(kairo.convert("kansuu", ""), "ファンクション");
    let _ = fs::remove_file(&path);
}

#[test]
fn embedded_behavior_unchanged_without_extra_files() {
    let kairo = Converter::with_extra_dictionaries::<&str>(&[]);
    assert_eq!(kairo.convert("kono kansuu wo naosite", ""), "この関数を直して");
}
