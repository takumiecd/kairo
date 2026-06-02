//! A backend that never produces kanji — it only transliterates romaji to kana.
//!
//! Useful as a baseline, for testing the pipeline without dictionary effects,
//! and as the "kana only" mode (no kana->kanji conversion at all).

use super::{Candidate, KanaKanjiBackend, Segment};
use crate::romaji;

#[derive(Debug, Default)]
pub struct NullBackend;

impl KanaKanjiBackend for NullBackend {
    fn convert(&self, segment: &Segment) -> Vec<Candidate> {
        vec![Candidate::new(romaji::to_kana(&segment.reading), 1.0)]
    }

    fn name(&self) -> &str {
        "null"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transliterates_only() {
        let c = NullBackend.convert(&Segment::new("kansuu"));
        assert_eq!(c[0].text, "かんすう");
    }
}
