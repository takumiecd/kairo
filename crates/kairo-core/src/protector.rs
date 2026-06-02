//! Decides which word tokens must be kept verbatim (never converted).
//!
//! Core invariant of Kairo: *when in doubt, don't convert.* A token is protected
//! when it looks like code/an identifier/a path, or appears in the protect
//! dictionary. Protected tokens never reach the kana->kanji backend, so no
//! backend (built-in or external) can corrupt code.

use crate::dictionary::Dictionary;

pub fn is_protected(word: &str, dict: &Dictionary) -> bool {
    dict.is_protected(word)
        || has_uppercase(word)   // CamelCase, PascalCase, UPPER_CASE
        || word.contains('_')    // snake_case
        || word.contains('/')    // paths: src/main.rs
        || has_digit(word)       // version2, sha1, ...
        || has_extension(word)   // package.json, main.rs
}

fn has_uppercase(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_uppercase())
}

fn has_digit(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_digit())
}

/// A `.ext` suffix where the extension is alphanumeric (and the dot isn't first).
fn has_extension(word: &str) -> bool {
    match word.rfind('.') {
        Some(pos) if pos > 0 && pos + 1 < word.len() => {
            word[pos + 1..].chars().all(|c| c.is_ascii_alphanumeric())
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::Dictionary;

    fn dict() -> Dictionary {
        Dictionary::load_default()
    }

    #[test]
    fn protects_code_like_tokens() {
        let d = dict();
        for w in ["getUserData", "snake_case", "src/main.rs", "package.json", "README", "sha1"] {
            assert!(is_protected(w, &d), "{w} should be protected");
        }
    }

    #[test]
    fn protects_dictionary_tokens() {
        let d = dict();
        assert!(is_protected("cache", &d));
        assert!(is_protected("arctx", &d));
    }

    #[test]
    fn allows_plain_romaji() {
        let d = dict();
        for w in ["kono", "kansuu", "site", "naosite"] {
            assert!(!is_protected(w, &d), "{w} should be convertible");
        }
    }
}
