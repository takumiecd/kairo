//! TSV-backed dictionaries.
//!
//! Two kinds of data:
//! - **convert**: `input(romaji) -> output(japanese)` with a priority for conflict
//!   resolution. Built from the embedded `base.tsv` / `dev.tsv`.
//! - **protect**: a set of lowercase tokens that must never be converted.
//!
//! The shipped dictionaries are embedded via `include_str!` so the engine is
//! self-contained (no filesystem access, no dependencies). On top of that,
//! user/project TSVs can be merged from disk:
//! - user:    `~/.config/kairo/user.tsv` (honors `XDG_CONFIG_HOME`)
//! - project: `./.kairo.tsv` (current working directory)
//!
//! Merge order is `base -> dev -> user -> project`. **Within a source** the
//! higher priority wins; **across sources** the later source wins unconditionally
//! (so a user entry overrides an embedded one even at a lower priority).
//!
//! ## User/project file format
//!
//! A line with a single column is a **protect** token. A line with a mapping
//! (`input<TAB>output[<TAB>type[<TAB>priority]]`) is a **convert** entry.
//!
//! ```text
//! # ~/.config/kairo/user.tsv
//! oira       おいら            # convert: oira -> おいら
//! mit        見て        verb  90
//! MyProduct                    # protect: keep "MyProduct" verbatim
//! widget                       # protect: keep "widget" verbatim
//! ```

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

const BASE: &str = include_str!("../dict/base.tsv");
const DEV: &str = include_str!("../dict/dev.tsv");
const PROTECT: &str = include_str!("../dict/protect.tsv");

/// Priority used when a convert row omits the priority column.
const DEFAULT_PRIORITY: u32 = 50;

/// A conversion target with its priority (higher wins within a source).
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
    /// Load only the dictionaries shipped with the crate (deterministic).
    pub fn load_default() -> Self {
        let mut dict = Dictionary::default();
        dict.merge_convert(parse_rows(BASE).filter_map(parse_convert_row));
        dict.merge_convert(parse_rows(DEV).filter_map(parse_convert_row));
        dict.add_protect_tokens(parse_rows(PROTECT).filter_map(|r| first_token(&r)));
        dict
    }

    /// Look up a romaji reading. Returns the conversion, if any.
    pub fn lookup(&self, reading: &str) -> Option<&Entry> {
        self.convert.get(reading)
    }

    /// Whether a token is explicitly protected by the protect dictionary.
    pub fn is_protected(&self, word: &str) -> bool {
        self.protect.contains(&word.to_ascii_lowercase())
    }

    /// Merge a user/project TSV from disk (unified convert+protect format).
    ///
    /// Returns `Ok(true)` if the file existed and was merged, `Ok(false)` if it
    /// was absent, and `Err` only on a real I/O error.
    pub fn merge_file(&mut self, path: &Path) -> io::Result<bool> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        self.merge_unified(&text);
        Ok(true)
    }

    fn merge_unified(&mut self, text: &str) {
        let mut converts = Vec::new();
        let mut protects = Vec::new();
        for cols in parse_rows(text) {
            match classify_unified_row(&cols) {
                Some(UnifiedRow::Convert(input, output, priority)) => {
                    converts.push((input, output, priority))
                }
                Some(UnifiedRow::Protect(token)) => protects.push(token),
                None => {}
            }
        }
        self.merge_convert(converts.into_iter());
        self.add_protect_tokens(protects.into_iter());
    }

    /// Merge one convert source. Within the source the highest priority wins;
    /// then the whole source overwrites existing keys (later source wins).
    fn merge_convert(&mut self, rows: impl Iterator<Item = (String, String, u32)>) {
        let mut source: HashMap<String, Entry> = HashMap::new();
        for (input, output, priority) in rows {
            let replace = source.get(&input).is_none_or(|e| priority >= e.priority);
            if replace {
                source.insert(input, Entry { output, priority });
            }
        }
        for (key, entry) in source {
            self.convert.insert(key, entry); // unconditional: later source wins
        }
    }

    fn add_protect_tokens(&mut self, tokens: impl Iterator<Item = String>) {
        for token in tokens {
            self.protect.insert(token.to_ascii_lowercase());
        }
    }
}

/// A file under the kairo config dir (`$XDG_CONFIG_HOME/kairo` or `~/.config/kairo`).
/// `None` if neither `XDG_CONFIG_HOME` nor `HOME` is set.
fn config_file_path(name: &str) -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg).join("kairo").join(name));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("kairo").join(name))
}

/// `~/.config/kairo/user.tsv`, honoring `XDG_CONFIG_HOME`. `None` if `HOME` unset.
/// Manually registered words.
pub fn user_dictionary_path() -> Option<PathBuf> {
    config_file_path("user.tsv")
}

/// `~/.config/kairo/accepted.tsv`, honoring `XDG_CONFIG_HOME`. `None` if `HOME` unset.
/// Auto-generated from confirmed feedback (see kairo-ai docs/FEEDBACK_SCHEMA.md).
pub fn accepted_dictionary_path() -> Option<PathBuf> {
    config_file_path("accepted.tsv")
}

/// `./.kairo.tsv` in the current working directory.
pub fn project_dictionary_path() -> PathBuf {
    PathBuf::from(".kairo.tsv")
}

/// `~/.config/kairo/profile_bias.tsv`, honoring `XDG_CONFIG_HOME`. `None` if
/// `HOME` unset. Compiled by kairo-ai's `user_profile.export_bias` from the
/// user's profile (see [`crate::profile`]).
pub fn profile_bias_path() -> Option<PathBuf> {
    config_file_path("profile_bias.tsv")
}

enum UnifiedRow {
    Convert(String, String, u32),
    Protect(String),
}

/// One column (or empty output) -> protect token; a mapping -> convert entry.
fn classify_unified_row(cols: &[&str]) -> Option<UnifiedRow> {
    let input = cols.first()?.trim();
    if input.is_empty() {
        return None;
    }
    let output = cols.get(1).map(|s| s.trim()).unwrap_or("");
    if output.is_empty() {
        return Some(UnifiedRow::Protect(input.to_string()));
    }
    let priority = cols
        .get(3)
        .and_then(|p| p.trim().parse().ok())
        .unwrap_or(DEFAULT_PRIORITY);
    Some(UnifiedRow::Convert(input.to_string(), output.to_string(), priority))
}

/// Yield non-empty, non-comment rows split into columns by TAB.
///
/// `pub(crate)` so other TSV-backed loaders in this crate (e.g.
/// [`crate::profile::ProfileBias`]) can reuse the same comment/blank-line
/// handling instead of re-implementing it.
pub(crate) fn parse_rows(src: &str) -> impl Iterator<Item = Vec<&str>> {
    src.lines()
        .map(strip_comment)
        .filter(|line| !line.is_empty())
        .map(|line| line.split('\t').collect())
}

/// Drop a trailing `# ...` comment and surrounding whitespace.
fn strip_comment(line: &str) -> &str {
    let line = match line.find('#') {
        Some(pos) => &line[..pos],
        None => line,
    };
    line.trim_end()
}

fn parse_convert_row(cols: Vec<&str>) -> Option<(String, String, u32)> {
    let input = cols.first()?.trim();
    let output = cols.get(1)?.trim();
    if input.is_empty() || output.is_empty() {
        return None;
    }
    let priority = cols
        .get(3)
        .and_then(|p| p.trim().parse().ok())
        .unwrap_or(DEFAULT_PRIORITY);
    Some((input.to_string(), output.to_string(), priority))
}

fn first_token(cols: &[&str]) -> Option<String> {
    let token = cols.first()?.trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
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

    #[test]
    fn merges_user_file_convert_and_protect() {
        let path = std::env::temp_dir().join("kairo_test_user_dict_1.tsv");
        std::fs::write(&path, "oira\tおいら\tnoun\t100\nwidget\n# comment\n").unwrap();

        let mut d = Dictionary::load_default();
        assert!(d.merge_file(&path).unwrap());
        assert_eq!(d.lookup("oira").unwrap().output, "おいら");
        assert!(d.is_protected("widget"));

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn user_entry_overrides_embedded_even_at_lower_priority() {
        let path = std::env::temp_dir().join("kairo_test_user_dict_2.tsv");
        // priority 10 < embedded 100, but later source wins unconditionally.
        std::fs::write(&path, "kansuu\tファンクション\tnoun\t10\n").unwrap();

        let mut d = Dictionary::load_default();
        d.merge_file(&path).unwrap();
        assert_eq!(d.lookup("kansuu").unwrap().output, "ファンクション");

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_file_is_ok_false() {
        let mut d = Dictionary::load_default();
        let path = std::env::temp_dir().join("kairo_definitely_missing_zzz.tsv");
        assert!(!d.merge_file(&path).unwrap());
    }

    #[test]
    fn inline_comments_are_stripped() {
        let mut d = Dictionary::default();
        d.merge_unified("foo\tフー  # trailing comment\nbar  # protect this\n");
        assert_eq!(d.lookup("foo").unwrap().output, "フー");
        assert!(d.is_protected("bar"));
    }
}
