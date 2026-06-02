//! The default, dependency-free backend: dictionary lookup with a kana fallback.
//!
//! - If the reading is in the dictionary, emit that conversion with the entry's
//!   priority as its score.
//! - Otherwise fall back to a plain romaji->kana reading at a low score, so an
//!   unknown romaji token still becomes readable kana rather than staying as
//!   latin letters.

use std::rc::Rc;

use super::{Candidate, KanaKanjiBackend, Segment};
use crate::dictionary::Dictionary;
use crate::romaji;

/// Score given to the romaji->kana fallback. Below every real dictionary
/// priority, so dictionary hits always win.
const FALLBACK_SCORE: f32 = 1.0;

pub struct DictBackend {
    dict: Rc<Dictionary>,
}

impl DictBackend {
    pub fn new(dict: Rc<Dictionary>) -> Self {
        DictBackend { dict }
    }
}

impl KanaKanjiBackend for DictBackend {
    fn convert(&self, segment: &Segment) -> Vec<Candidate> {
        if let Some(entry) = self.dict.lookup(&segment.reading) {
            return vec![Candidate::new(entry.output.clone(), entry.priority as f32)];
        }
        vec![Candidate::new(romaji::to_kana(&segment.reading), FALLBACK_SCORE)]
    }

    fn name(&self) -> &str {
        "dict"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backend() -> DictBackend {
        DictBackend::new(Rc::new(Dictionary::load_default()))
    }

    #[test]
    fn dictionary_hit_wins() {
        let c = backend().convert(&Segment::new("kansuu"));
        assert_eq!(c[0].text, "関数");
        assert!(c[0].score > FALLBACK_SCORE);
    }

    #[test]
    fn unknown_falls_back_to_kana() {
        let c = backend().convert(&Segment::new("neko"));
        assert_eq!(c[0].text, "ねこ");
        assert_eq!(c[0].score, FALLBACK_SCORE);
    }
}
