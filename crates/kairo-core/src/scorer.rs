//! Selects the final candidate from a backend's output.
//!
//! v0 is intentionally simple: pick the highest score. The scorer is the place
//! where richer disambiguation lands later (e.g. the `site -> して` vs English
//! `site` decision based on surrounding context — see docs/06). Keeping it a
//! distinct stage means those rules can grow without touching the backends.

use crate::backend::Candidate;

/// Choose the best candidate, or `None` if there were none.
pub fn select(candidates: Vec<Candidate>) -> Option<Candidate> {
    candidates.into_iter().max_by(|a, b| {
        a.score
            .partial_cmp(&b.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_highest_score() {
        let best = select(vec![
            Candidate::new("低", 1.0),
            Candidate::new("高", 100.0),
        ]);
        assert_eq!(best.unwrap().text, "高");
    }

    #[test]
    fn empty_is_none() {
        assert!(select(vec![]).is_none());
    }
}
