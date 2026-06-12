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
pub mod remote;

/// A unit of text to convert, plus enough context for future scorers.
#[derive(Debug, Clone)]
pub struct Segment {
    /// The reading to convert (romaji or kana), already typo-corrected.
    pub reading: String,
}

impl Segment {
    pub fn new(reading: impl Into<String>) -> Self {
        Segment {
            reading: reading.into(),
        }
    }
}

/// One possible conversion, with a score for the scorer to rank.
#[derive(Debug, Clone, PartialEq)]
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
