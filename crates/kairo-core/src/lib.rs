//! # kairo-core
//!
//! Romaji-to-Japanese conversion engine for AI-coding-agent prompts.
//!
//! Kairo converts romaji typed in an English layout into a Japanese prompt while
//! **preserving code, identifiers and English words**. Its guiding rule is
//! *when in doubt, don't convert.*
//!
//! ```
//! use kairo_core::Converter;
//! let kairo = Converter::new();
//! assert_eq!(kairo.convert("kono kansuu wo naosite"), "この関数を直して");
//! ```
//!
//! ## Pipeline
//!
//! ```text
//! input
//!   -> tokenizer   split into words + whitespace (code spans kept intact)
//!   -> protector   mark code/identifiers/English as Protected (kept verbatim)
//!   -> typo        correct mistyped romaji (dictionary-based)
//!   -> backend     reading -> candidates   <-- the only swappable stage
//!   -> scorer      pick the best candidate
//!   -> join        reassemble, dropping spaces only between two Japanese pieces
//! output
//! ```

mod dictionary;
mod protector;
mod romaji;
mod scorer;
mod token;
mod tokenizer;
mod typo;

pub mod backend;

use std::path::Path;
use std::rc::Rc;

use backend::dict::DictBackend;
use backend::{KanaKanjiBackend, Segment};
use dictionary::Dictionary;
use token::{Piece, TokenKind};
use typo::TypoCorrector;

pub use backend::dict::DictBackend as DefaultBackend;
pub use backend::null::NullBackend;
pub use backend::remote::RemoteBackend;

/// The Kairo conversion engine.
pub struct Converter {
    dict: Rc<Dictionary>,
    typo: TypoCorrector,
    backend: Box<dyn KanaKanjiBackend>,
}

impl Converter {
    /// A converter using only the shipped dictionaries and the default
    /// [`DictBackend`]. Deterministic — does not touch the filesystem.
    pub fn new() -> Self {
        Self::from_dictionary(Dictionary::load_default())
    }

    /// Shipped dictionaries plus the standard user/project files, if present:
    /// `~/.config/kairo/user.tsv` then `./.kairo.tsv`. This is what the CLI and
    /// the IME (via FFI) use. Missing files are ignored.
    pub fn with_standard_dictionaries() -> Self {
        let mut dict = Dictionary::load_default();
        if let Some(user) = dictionary::user_dictionary_path() {
            let _ = dict.merge_file(&user);
        }
        let _ = dict.merge_file(&dictionary::project_dictionary_path());
        Self::from_dictionary(dict)
    }

    /// Standard dictionaries plus a localhost-style remote AI backend. If the
    /// remote call fails or returns no candidates, conversion falls back to the
    /// shipped/user/project dictionaries.
    pub fn with_standard_dictionaries_and_remote_backend(
        url: impl AsRef<str>,
    ) -> Result<Self, String> {
        let mut dict = Dictionary::load_default();
        if let Some(user) = dictionary::user_dictionary_path() {
            let _ = dict.merge_file(&user);
        }
        let _ = dict.merge_file(&dictionary::project_dictionary_path());
        Self::from_dictionary_with_remote_backend(dict, url)
    }

    /// Shipped dictionaries plus explicit extra TSV paths (for tests / custom
    /// setups). Missing files are ignored.
    pub fn with_extra_dictionaries<P: AsRef<Path>>(paths: &[P]) -> Self {
        let mut dict = Dictionary::load_default();
        for path in paths {
            let _ = dict.merge_file(path.as_ref());
        }
        Self::from_dictionary(dict)
    }

    /// A converter with a custom kana->kanji backend (protection/scoring unchanged).
    pub fn with_backend(backend: Box<dyn KanaKanjiBackend>) -> Self {
        let dict = Rc::new(Dictionary::load_default());
        Converter {
            dict,
            typo: TypoCorrector::load_default(),
            backend,
        }
    }

    fn from_dictionary(dict: Dictionary) -> Self {
        let dict = Rc::new(dict);
        let backend = Box::new(DictBackend::new(Rc::clone(&dict)));
        Converter {
            dict,
            typo: TypoCorrector::load_default(),
            backend,
        }
    }

    fn from_dictionary_with_remote_backend(
        dict: Dictionary,
        url: impl AsRef<str>,
    ) -> Result<Self, String> {
        let dict = Rc::new(dict);
        let fallback = Box::new(DictBackend::new(Rc::clone(&dict)));
        let backend = Box::new(RemoteBackend::with_fallback(url, fallback)?);
        Ok(Converter {
            dict,
            typo: TypoCorrector::load_default(),
            backend,
        })
    }

    /// The active backend's name (for diagnostics).
    pub fn backend_name(&self) -> &str {
        self.backend.name()
    }

    /// Convert a romaji line into a Japanese prompt.
    pub fn convert(&self, input: &str) -> String {
        let pieces = tokenizer::tokenize(input)
            .into_iter()
            .map(|t| match t.kind {
                TokenKind::Whitespace => Piece::Whitespace(t.text),
                TokenKind::Word => self.convert_word(&t.text),
            })
            .collect::<Vec<_>>();
        join(&pieces)
    }

    fn convert_word(&self, word: &str) -> Piece {
        if protector::is_protected(word, &self.dict) {
            return Piece::Protected(word.to_string());
        }
        let reading = self.typo.correct(word).unwrap_or(word);
        let candidates = self.backend.convert(&Segment::new(reading));
        match scorer::select(candidates) {
            Some(c) => Piece::Converted(c.text),
            None => Piece::Protected(word.to_string()),
        }
    }
}

impl Default for Converter {
    fn default() -> Self {
        Converter::new()
    }
}

/// Reassemble pieces. A whitespace piece is dropped *only* when both of its
/// nearest non-whitespace neighbors are `Converted` Japanese — so spacing around
/// preserved code/English (`getUserData の`, `cache する`) is kept.
fn join(pieces: &[Piece]) -> String {
    let mut out = String::new();
    for (i, piece) in pieces.iter().enumerate() {
        match piece {
            Piece::Protected(t) | Piece::Converted(t) => out.push_str(t),
            Piece::Whitespace(ws) => {
                let drop = is_converted(neighbor(pieces, i, Dir::Back))
                    && is_converted(neighbor(pieces, i, Dir::Fwd));
                if !drop {
                    out.push_str(ws);
                }
            }
        }
    }
    out
}

enum Dir {
    Back,
    Fwd,
}

fn neighbor(pieces: &[Piece], i: usize, dir: Dir) -> Option<&Piece> {
    match dir {
        Dir::Back => pieces[..i].iter().rev().find(|p| !is_ws(p)),
        Dir::Fwd => pieces[i + 1..].iter().find(|p| !is_ws(p)),
    }
}

fn is_ws(p: &Piece) -> bool {
    matches!(p, Piece::Whitespace(_))
}

fn is_converted(p: Option<&Piece>) -> bool {
    matches!(p, Some(Piece::Converted(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_basic() {
        assert_eq!(
            Converter::new().convert("kono kansuu wo naosite"),
            "この関数を直して"
        );
    }

    #[test]
    fn preserves_code_and_spacing() {
        assert_eq!(
            Converter::new().convert("src/main.rs no error wo naosite"),
            "src/main.rs の error を直して"
        );
    }

    #[test]
    fn empty_input() {
        assert_eq!(Converter::new().convert(""), "");
    }
}
