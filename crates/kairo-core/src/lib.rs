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
//! assert_eq!(kairo.convert("kono kansuu wo naosite", ""), "この関数を直して");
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
mod profile;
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
#[cfg(feature = "remote")]
use backend::overrides::OverrideBackend;
use backend::{KanaKanjiBackend, Segment};
use dictionary::Dictionary;
use profile::ProfileBias;
use token::{Piece, TokenKind};
use typo::TypoCorrector;

pub use backend::dict::DictBackend as DefaultBackend;
pub use backend::null::NullBackend;
#[cfg(feature = "remote")]
pub use backend::remote::RemoteBackend;

/// The Kairo conversion engine.
pub struct Converter {
    dict: Rc<Dictionary>,
    typo: TypoCorrector,
    backend: Box<dyn KanaKanjiBackend>,
    /// User-profile score-fusion bonuses (段階A). Empty ([`ProfileBias::default`])
    /// unless loaded from `~/.config/kairo/profile_bias.tsv`, in which case
    /// this is a pure no-op and behavior is unchanged from before profiles
    /// existed.
    profile: ProfileBias,
}

impl Converter {
    /// A converter using only the shipped dictionaries and the default
    /// [`DictBackend`]. Deterministic — does not touch the filesystem.
    pub fn new() -> Self {
        Self::from_dictionary(Dictionary::load_default())
    }

    /// Shipped dictionaries plus the standard user/project files, if present:
    /// `~/.config/kairo/user.tsv` then `./.kairo.tsv`. Also loads
    /// `~/.config/kairo/profile_bias.tsv` (§3 score fusion) if present — a
    /// missing file is a no-op, so this is what the CLI and the IME (via FFI)
    /// use regardless of whether the user has built a profile yet.
    pub fn with_standard_dictionaries() -> Self {
        let mut dict = Dictionary::load_default();
        if let Some(user) = dictionary::user_dictionary_path() {
            let _ = dict.merge_file(&user);
        }
        let _ = dict.merge_file(&dictionary::project_dictionary_path());
        Self::from_dictionary_with_profile(dict, ProfileBias::load_standard())
    }

    /// Standard dictionaries plus a localhost-style remote AI backend. If the
    /// remote call fails or returns no candidates, conversion falls back to the
    /// shipped/user/project dictionaries.
    #[cfg(feature = "remote")]
    pub fn with_standard_dictionaries_and_remote_backend(
        url: impl AsRef<str>,
    ) -> Result<Self, String> {
        let mut dict = Dictionary::load_default();
        // `overrides` holds *only* user-registered entries (user/project/accepted),
        // which hard-override the neural backend. The shipped dictionary stays in
        // `dict` as the remote backend's fallback but does not override neural.
        //
        // Merge order matters: a later source wins unconditionally, so we layer
        // auto-promoted feedback (accepted.tsv) first, then project, then the
        // manual user.tsv last — manual registrations always beat auto ones.
        let mut overrides = Dictionary::default();
        if let Some(accepted) = dictionary::accepted_dictionary_path() {
            let _ = overrides.merge_file(&accepted);
        }
        let project = dictionary::project_dictionary_path();
        let _ = dict.merge_file(&project);
        let _ = overrides.merge_file(&project);
        if let Some(user) = dictionary::user_dictionary_path() {
            let _ = dict.merge_file(&user);
            let _ = overrides.merge_file(&user);
        }
        Self::from_dictionary_with_remote_backend(
            dict,
            overrides,
            ProfileBias::load_standard(),
            url,
        )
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
            profile: ProfileBias::default(),
        }
    }

    fn from_dictionary(dict: Dictionary) -> Self {
        Self::from_dictionary_with_profile(dict, ProfileBias::default())
    }

    fn from_dictionary_with_profile(dict: Dictionary, profile: ProfileBias) -> Self {
        let dict = Rc::new(dict);
        let backend = Box::new(DictBackend::new(Rc::clone(&dict)));
        Converter {
            dict,
            typo: TypoCorrector::load_default(),
            backend,
            profile,
        }
    }

    #[cfg(feature = "remote")]
    fn from_dictionary_with_remote_backend(
        dict: Dictionary,
        overrides: Dictionary,
        profile: ProfileBias,
        url: impl AsRef<str>,
    ) -> Result<Self, String> {
        let dict = Rc::new(dict);
        let fallback = Box::new(DictBackend::new(Rc::clone(&dict)));
        let remote = Box::new(RemoteBackend::with_fallback(url, fallback)?);
        let overrides = Rc::new(overrides);
        let backend = Box::new(OverrideBackend::new(overrides, remote));
        Ok(Converter {
            dict,
            typo: TypoCorrector::load_default(),
            backend,
            profile,
        })
    }

    /// The active backend's name (for diagnostics).
    pub fn backend_name(&self) -> &str {
        self.backend.name()
    }

    /// Convert a romaji line into a Japanese prompt.
    pub fn convert(&self, input: &str, left_context: &str) -> String {
        let mut pieces = Vec::new();
        for t in tokenizer::tokenize(input) {
            match t.kind {
                TokenKind::Whitespace => pieces.push(Piece::Whitespace(t.text)),
                TokenKind::Word => {
                    let mut ctx = left_context.to_string();
                    ctx.push_str(&join(&pieces));
                    pieces.push(self.convert_word(&t.text, &ctx, false));
                }
            }
        }
        join(&pieces)
    }

    /// Convert a line and keep alternative backend candidates when available.
    ///
    /// The first item is the same top choice as [`Self::convert`]. Further
    /// items are conservative one-segment substitutions, which is enough for a
    /// single neural segment and keeps code/protected spans intact.
    pub fn convert_candidates(&self, input: &str, left_context: &str, is_explicit: bool, limit: usize) -> Vec<String> {
        if limit == 0 {
            return Vec::new();
        }

        let mut slots = Vec::new();
        let mut local_pieces = Vec::new();
        for t in tokenizer::tokenize(input) {
            match t.kind {
                TokenKind::Whitespace => {
                    let ws = Piece::Whitespace(t.text);
                    slots.push(vec![ws.clone()]);
                    local_pieces.push(ws);
                }
                TokenKind::Word => {
                    let mut ctx = left_context.to_string();
                    ctx.push_str(&join(&local_pieces));
                    let cands = self.convert_word_candidates(&t.text, &ctx, is_explicit);
                    local_pieces.push(cands.first().cloned().unwrap_or(Piece::Protected(t.text.clone())));
                    slots.push(cands);
                }
            }
        }

        if slots.is_empty() {
            return Vec::new();
        }

        let top = slots.iter().map(|slot| slot[0].clone()).collect::<Vec<_>>();
        let mut out = Vec::new();
        push_unique(&mut out, join(&top), limit);

        for (slot_index, slot) in slots.iter().enumerate() {
            for candidate in slot.iter().skip(1) {
                let mut variant = top.clone();
                variant[slot_index] = candidate.clone();
                if push_unique(&mut out, join(&variant), limit) {
                    return out;
                }
            }
        }

        out
    }

    fn convert_word(&self, word: &str, left_context: &str, is_explicit: bool) -> Piece {
        if protector::is_protected(word, &self.dict) {
            return Piece::Protected(word.to_string());
        }
        let reading = self.typo.correct(word).unwrap_or(word);
        let segment = Segment::new(reading)
            .with_context(left_context)
            .explicit(is_explicit);
        let candidates = self.backend.convert(&segment);
        match scorer::select(candidates, &self.profile) {
            Some(c) => Piece::Converted(c.text),
            None => Piece::Protected(word.to_string()),
        }
    }

    fn convert_word_candidates(&self, word: &str, left_context: &str, is_explicit: bool) -> Vec<Piece> {
        if protector::is_protected(word, &self.dict) {
            return vec![Piece::Protected(word.to_string())];
        }

        let reading = self.typo.correct(word).unwrap_or(word);
        let segment = Segment::new(reading)
            .with_context(left_context)
            .explicit(is_explicit);
        let mut candidates = self.backend.convert(&segment);
        candidates.sort_by(|a, b| {
            scorer::fused_score(b, &self.profile)
                .partial_cmp(&scorer::fused_score(a, &self.profile))
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut out = Vec::new();
        for candidate in candidates {
            let piece = Piece::Converted(candidate.text);
            if !out.contains(&piece) {
                out.push(piece);
            }
        }

        if out.is_empty() {
            out.push(Piece::Protected(word.to_string()));
        }
        out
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

fn push_unique(out: &mut Vec<String>, value: String, limit: usize) -> bool {
    if !out.contains(&value) {
        out.push(value);
    }
    out.len() >= limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_basic() {
        assert_eq!(
            Converter::new().convert("kono kansuu wo naosite", ""),
            "この関数を直して"
        );
    }

    #[test]
    fn preserves_code_and_spacing() {
        assert_eq!(
            Converter::new().convert("src/main.rs no error wo naosite", ""),
            "src/main.rs の error を直して"
        );
    }

    #[test]
    fn empty_input() {
        assert_eq!(Converter::new().convert("", ""), "");
    }

    #[test]
    fn candidates_include_top_choice() {
        let candidates = Converter::new().convert_candidates("kono kansuu", "", false, 5);
        assert_eq!(candidates[0], "この関数");
    }
}
