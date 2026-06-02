//! TSV-backed dictionaries, embedded into the binary at build time.
//!
//! Two kinds of data:
//! - **convert**: `input(romaji) -> output(japanese)` with a priority for conflict
//!   resolution. Built from `base.tsv`, `dev.tsv` and (corrected-romaji entries of)
//!   `typo.tsv`.
//! - **protect**: a set of lowercase tokens that must never be converted.
//!
//! v0 embeds the shipped dictionaries via `include_str!` so the engine is fully
//! self-contained (no filesystem access, no dependencies). User/project TSVs
//! (`~/.config/kairo/user.tsv`, `./.kairo.tsv`) are a later version.

use std::collections::{HashMap, HashSet};

const BASE: &str = include_str!("../dict/base.tsv");
const DEV: &str = include_str!("../dict/dev.tsv");
const PROTECT: &str = include_str!("../dict/protect.tsv");

/// A conversion target with its priority (higher wins).
#[derive(Debug, Clone)]
pub struct Entry {
    pub output: String,
    pub priority: u32,
}

#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    convert: HashMap<String, Entry>,
    protect: HashSet<String>,
}

impl Dictionary {
    /// Load the dictionaries shipped with the crate.
    pub fn load_default() -> Self {
        let mut dict = Dictionary::default();
        for src in [BASE, DEV] {
            dict.extend_convert(src);
        }
        dict.extend_protect(PROTECT);
        dict
    }

    /// Look up a romaji reading. Returns the highest-priority conversion, if any.
    pub fn lookup(&self, reading: &str) -> Option<&Entry> {
        self.convert.get(reading)
    }

    /// Whether a token is explicitly protected by the protect dictionary.
    pub fn is_protected(&self, word: &str) -> bool {
        self.protect.contains(&word.to_ascii_lowercase())
    }

    fn extend_convert(&mut self, src: &str) {
        for (input, output, priority) in parse_rows(src).filter_map(parse_convert_row) {
            let replace = self
                .convert
                .get(&input)
                .is_none_or(|e| priority >= e.priority);
            if replace {
                self.convert.insert(input, Entry { output, priority });
            }
        }
    }

    fn extend_protect(&mut self, src: &str) {
        for row in parse_rows(src) {
            if let Some(token) = row.first() {
                self.protect.insert(token.to_ascii_lowercase());
            }
        }
    }
}

/// Yield non-empty, non-comment rows split into columns by TAB.
fn parse_rows(src: &str) -> impl Iterator<Item = Vec<&str>> {
    src.lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').collect())
}

fn parse_convert_row(cols: Vec<&str>) -> Option<(String, String, u32)> {
    let input = cols.first()?.trim();
    let output = cols.get(1)?.trim();
    if input.is_empty() || output.is_empty() {
        return None;
    }
    let priority = cols.get(3).and_then(|p| p.trim().parse().ok()).unwrap_or(50);
    Some((input.to_string(), output.to_string(), priority))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_up_dev_vocab() {
        let d = Dictionary::load_default();
        assert_eq!(d.lookup("kansuu").unwrap().output, "関数");
        assert_eq!(d.lookup("modoriti").unwrap().output, "戻り値");
    }

    #[test]
    fn protects_lowercase_code_words() {
        let d = Dictionary::load_default();
        assert!(d.is_protected("cache"));
        assert!(d.is_protected("arctx"));
        assert!(!d.is_protected("kansuu"));
    }

    #[test]
    fn unknown_reading_is_none() {
        let d = Dictionary::load_default();
        assert!(d.lookup("zzz").is_none());
    }
}
