//! Selects the final candidate from a backend's output.
//!
//! v0 is intentionally simple: pick the highest score, after adding the
//! user-profile score-fusion bonus (段階A, kairo-ai `docs/PROFILE.md` §3).
//! The scorer is the place where richer disambiguation lands later (e.g. the
//! `site -> して` vs English `site` decision based on surrounding context —
//! see docs/06). Keeping it a distinct stage means those rules can grow
//! without touching the backends.

use crate::backend::Candidate;
use crate::profile::ProfileBias;

/// lambda_exp, lambda_imp — weights for the profile bonus terms in the score
/// fusion sum (kairo-ai `docs/PROFILE.md` §3 / kairo `docs/12-パーソナライズ.md`
/// §3). Kept as constants in this one spot so they're easy to make
/// configurable later without touching call sites.
const LAMBDA_EXP: f32 = 2.0;
const LAMBDA_IMP: f32 = 1.0;

/// `score + lambda_exp * B_exp(surface) + lambda_imp * B_imp(surface)`.
///
/// With an empty [`ProfileBias`] (no profile built yet, or the file is
/// absent) both bonuses are `(0.0, 0.0)` for every surface, so this is
/// exactly `candidate.score` — i.e. behavior is unchanged from before
/// profile fusion existed.
pub fn fused_score(candidate: &Candidate, profile: &ProfileBias) -> f32 {
    let (b_exp, b_imp) = profile.bonus_for_surface(&candidate.text);
    candidate.score + LAMBDA_EXP * b_exp + LAMBDA_IMP * b_imp
}

/// Choose the best candidate by fused score, or `None` if there were none.
pub fn select(candidates: Vec<Candidate>, profile: &ProfileBias) -> Option<Candidate> {
    candidates.into_iter().max_by(|a, b| {
        fused_score(a, profile)
            .partial_cmp(&fused_score(b, profile))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_highest_score() {
        let best = select(
            vec![Candidate::new("低", 1.0), Candidate::new("高", 100.0)],
            &ProfileBias::default(),
        );
        assert_eq!(best.unwrap().text, "高");
    }

    #[test]
    fn empty_is_none() {
        assert!(select(vec![], &ProfileBias::default()).is_none());
    }

    #[test]
    fn profile_bonus_can_flip_the_ranking() {
        // Candidate B has the lower raw score, but a strong explicit-signal
        // bonus should let it win once fused (this is what recovers the old
        // hard-override behavior in the lambda_exp -> infinity limit).
        let bias = ProfileBias::parse("B\t\t10.0\t0.0\n");
        let best = select(
            vec![Candidate::new("A", 5.0), Candidate::new("B", 4.0)],
            &bias,
        );
        assert_eq!(best.unwrap().text, "B");
    }

    #[test]
    fn no_bonus_leaves_ranking_unchanged() {
        let bias = ProfileBias::default();
        let best = select(
            vec![Candidate::new("A", 5.0), Candidate::new("B", 4.0)],
            &bias,
        );
        assert_eq!(best.unwrap().text, "A");
    }
}
