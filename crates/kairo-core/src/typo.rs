//! Romaji-level typo correction.
//!
//! v0 is purely dictionary-based: `typo.tsv` maps a mistyped spelling to the
//! corrected *romaji*, which is then converted normally by the dictionary
//! backend (e.g. `nmae -> namae -> 名前`). Edit-distance / scoring correction is
//! a later version (see docs/09-roadmap.md).

use std::collections::HashMap;

const TYPO: &str = include_str!("../dict/typo.tsv");

#[derive(Debug, Clone, Default)]
pub struct TypoCorrector {
    map: HashMap<String, String>,
}

impl TypoCorrector {
    pub fn load_default() -> Self {
        let mut map = HashMap::new();
        for line in TYPO.lines().map(str::trim_end) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut cols = line.split('\t');
            if let (Some(from), Some(to)) = (cols.next(), cols.next()) {
                if !from.is_empty() && !to.is_empty() {
                    map.insert(from.to_string(), to.to_string());
                }
            }
        }
        TypoCorrector { map }
    }

    /// Return the corrected romaji if `word` is a known typo, else `None`.
    pub fn correct<'a>(&'a self, word: &'a str) -> Option<&'a str> {
        self.map.get(word).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrects_known_typos() {
        let t = TypoCorrector::load_default();
        assert_eq!(t.correct("nmae"), Some("namae"));
        assert_eq!(t.correct("nyuryok"), Some("nyuryoku"));
    }

    #[test]
    fn leaves_correct_spellings() {
        let t = TypoCorrector::load_default();
        assert_eq!(t.correct("kansuu"), None);
    }
}
