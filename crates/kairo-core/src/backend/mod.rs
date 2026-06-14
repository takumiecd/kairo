//! The kana->kanji conversion seam — the *only* swappable stage in Kairo.
//!
//! Everything before this (tokenizer, protector, romaji normalizer, typo
//! corrector) and after it (scorer, join) is fixed and owns Kairo's behavior.
//! A backend only answers one question: "given this reading, what are the
//! candidate Japanese spellings?"
//!
//! Because protected tokens never reach a backend, swapping in an aggressive
//! general-purpose engine (AzooKey, mozc) can never corrupt code. Those live
//! behind feature flags in later versions; v0 ships [`dict::DictBackend`] (the
//! default) and [`null::NullBackend`].

pub mod dict;
pub mod null;
#[cfg(feature = "remote")]
pub mod overrides;
#[cfg(feature = "remote")]
pub mod remote;

/// A unit of text to convert, plus enough context for future scorers.
#[derive(Debug, Clone)]
pub struct Segment {
    /// The reading to convert (romaji or kana), already typo-corrected.
    pub reading: String,
    /// Context to the left of this segment (committed text).
    pub left_context: String,
    /// True if the user explicitly requested candidates (e.g., arrow keys or reconversion).
    pub is_explicit: bool,
}

impl Segment {
    pub fn new(reading: impl Into<String>) -> Self {
        Segment {
            reading: reading.into(),
            left_context: String::new(),
            is_explicit: false,
        }
    }

    pub fn with_context(mut self, left_context: impl Into<String>) -> Self {
        self.left_context = left_context.into();
        self
    }

    pub fn explicit(mut self, is_explicit: bool) -> Self {
        self.is_explicit = is_explicit;
        self
    }
}

/// One possible conversion, with a score for the scorer to rank.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "remote", derive(serde::Deserialize))]
pub struct Candidate {
    pub text: String,
    pub score: f32,
}

impl Candidate {
    pub fn new(text: impl Into<String>, score: f32) -> Self {
        Candidate {
            text: text.into(),
            score,
        }
    }
}

/// A kana->kanji conversion strategy.
pub trait KanaKanjiBackend {
    /// Produce candidates for a segment, best-effort and possibly empty.
    fn convert(&self, segment: &Segment) -> Vec<Candidate>;
    /// Human-readable backend name (for diagnostics/config).
    fn name(&self) -> &str;
}
