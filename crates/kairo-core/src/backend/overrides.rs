//! A composing backend that hard-overrides specific readings.
//!
//! Registered user words (`user.tsv` / project `.kairo.tsv` / the generated
//! `accepted.tsv`) must win **deterministically** over the neural backend.
//! [`OverrideBackend`] wraps an inner backend (e.g. [`super::remote::RemoteBackend`])
//! and, when the segment's reading matches a registered entry, short-circuits to
//! that conversion. Otherwise it defers entirely to the inner backend.
//!
//! The *shipped* dictionary is intentionally **not** part of the overrides: the
//! neural backend still owns everything the user has not explicitly taught, so
//! only user-registered words become hard, immediate conversions.

use std::rc::Rc;

use super::{Candidate, KanaKanjiBackend, Segment};
use crate::dictionary::Dictionary;

pub struct OverrideBackend {
    overrides: Rc<Dictionary>,
    inner: Box<dyn KanaKanjiBackend>,
}

impl OverrideBackend {
    pub fn new(overrides: Rc<Dictionary>, inner: Box<dyn KanaKanjiBackend>) -> Self {
        OverrideBackend { overrides, inner }
    }
}

impl KanaKanjiBackend for OverrideBackend {
    fn convert(&self, segment: &Segment) -> Vec<Candidate> {
        if let Some(entry) = self.overrides.lookup(&segment.reading) {
            // entry.priority is well above any neural probability score, so the
            // scorer keeps this as the winning candidate.
            return vec![Candidate::new(entry.output.clone(), entry.priority as f32)];
        }
        self.inner.convert(segment)
    }

    fn name(&self) -> &str {
        "override"
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;

    use super::*;

    /// An inner backend that always returns a fixed, recognizable candidate.
    struct StubBackend;
    impl KanaKanjiBackend for StubBackend {
        fn convert(&self, _segment: &Segment) -> Vec<Candidate> {
            vec![Candidate::new("INNER", 0.99)]
        }
        fn name(&self) -> &str {
            "stub"
        }
    }

    fn overrides_from(tsv: &str, name: &str) -> Rc<Dictionary> {
        let mut path: PathBuf = std::env::temp_dir();
        path.push(name);
        fs::write(&path, tsv).unwrap();
        let mut dict = Dictionary::default();
        dict.merge_file(&path).unwrap();
        let _ = fs::remove_file(&path);
        Rc::new(dict)
    }

    #[test]
    fn registered_reading_short_circuits_inner() {
        let overrides = overrides_from("oira\tおいら\tnoun\t100\n", "kairo_ut_override_hit.tsv");
        let backend = OverrideBackend::new(overrides, Box::new(StubBackend));
        let c = backend.convert(&Segment::new("oira"));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].text, "おいら");
        assert!(c[0].score > 0.99);
    }

    #[test]
    fn unregistered_reading_defers_to_inner() {
        let overrides = overrides_from("oira\tおいら\tnoun\t100\n", "kairo_ut_override_miss.tsv");
        let backend = OverrideBackend::new(overrides, Box::new(StubBackend));
        let c = backend.convert(&Segment::new("neko"));
        assert_eq!(c[0].text, "INNER");
    }
}
