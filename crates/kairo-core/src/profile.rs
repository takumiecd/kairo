//! User-profile score-fusion bonuses (段階A, kairo-ai `docs/PROFILE.md` §3).
//!
//! kairo-core stays dependency-free, so it never parses the user's profile
//! JSON directly. Instead, kairo-ai's `user_profile.export_bias` compiles the
//! profile (with lazy decay already baked in) into a small TSV:
//!
//! ```text
//! # surface<TAB>reading<TAB>b_exp<TAB>b_imp
//! 猫<TAB>neko<TAB>0.000000<TAB>2.291759
//! 関数<TAB>kansuu<TAB>0.693147<TAB>0.000000
//! ```
//!
//! [`ProfileBias`] just parses that TSV and hands back the two bonuses for a
//! surface (or reading). It never touches the filesystem unless [`load_file`]
//! is called explicitly, and a missing/absent file behaves exactly like an
//! empty profile ([`ProfileBias::default`]) — so users who have never built a
//! profile see no behavior change at all.
//!
//! [`load_file`]: ProfileBias::load_file

use std::collections::HashMap;
use std::io;
use std::path::Path;

use crate::dictionary::{self, parse_rows};

/// surface/reading -> (B_exp, B_imp), as compiled by
/// `user_profile.export_bias` (kairo-ai `docs/PROFILE.md` §3).
#[derive(Debug, Clone, Default)]
pub struct ProfileBias {
    by_surface: HashMap<String, (f32, f32)>,
    by_reading: HashMap<String, (f32, f32)>,
}

impl ProfileBias {
    /// Load `~/.config/kairo/profile_bias.tsv` (honoring `XDG_CONFIG_HOME`),
    /// or an empty (no-op) bias if unset/absent/unreadable. Mirrors how
    /// `Converter::with_standard_dictionaries` treats `user.tsv`.
    pub fn load_standard() -> Self {
        match dictionary::profile_bias_path() {
            Some(path) => Self::load_file(&path).ok().flatten().unwrap_or_default(),
            None => ProfileBias::default(),
        }
    }

    /// Load and parse a `profile_bias.tsv` from an explicit path.
    ///
    /// Returns `Ok(Some(_))` if the file existed and was parsed, `Ok(None)`
    /// if it was absent, and `Err` only on a real I/O error (same contract
    /// as [`crate::dictionary::Dictionary::merge_file`]).
    pub fn load_file(path: &Path) -> io::Result<Option<Self>> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        Ok(Some(Self::parse(&text)))
    }

    /// `pub(crate)` so other modules' tests (e.g. `scorer`'s fusion tests)
    /// can build a `ProfileBias` inline without round-tripping through a
    /// temp file.
    pub(crate) fn parse(text: &str) -> Self {
        let mut bias = ProfileBias::default();
        for cols in parse_rows(text) {
            // surface, reading, b_exp, b_imp. Malformed rows are skipped
            // (same policy as the dictionary TSV loaders).
            if cols.len() < 4 {
                continue;
            }
            let surface = cols[0].trim();
            let reading = cols[1].trim();
            let (Ok(b_exp), Ok(b_imp)) =
                (cols[2].trim().parse::<f32>(), cols[3].trim().parse::<f32>())
            else {
                continue;
            };
            if surface.is_empty() {
                continue;
            }
            bias.by_surface.insert(surface.to_string(), (b_exp, b_imp));
            if !reading.is_empty() {
                bias.by_reading.insert(reading.to_string(), (b_exp, b_imp));
            }
        }
        bias
    }

    /// `(B_exp, B_imp)` for a candidate surface, or `(0.0, 0.0)` if the
    /// profile has no entry for it (a pure no-op in the score-fusion sum).
    pub fn bonus_for_surface(&self, surface: &str) -> (f32, f32) {
        self.by_surface.get(surface).copied().unwrap_or((0.0, 0.0))
    }

    /// Same as [`Self::bonus_for_surface`] but keyed by reading, for callers
    /// that only have the typed reading (not yet a candidate surface) —
    /// e.g. a future backend that wants to bias candidate *generation*
    /// rather than just re-ranking. Not yet wired into any call site (today's
    /// score fusion in `scorer::fused_score` only needs the surface lookup),
    /// kept as part of this module's API since `profile.rs` is private to the
    /// crate and would otherwise trip the dead-code lint.
    #[allow(dead_code)]
    pub fn bonus_for_reading(&self, reading: &str) -> (f32, f32) {
        self.by_reading.get(reading).copied().unwrap_or((0.0, 0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_temp(name: &str, contents: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(name);
        fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn parses_normal_rows() {
        let bias = ProfileBias::parse("# surface\treading\tb_exp\tb_imp\n猫\tneko\t0.1\t2.5\n");
        assert_eq!(bias.bonus_for_surface("猫"), (0.1, 2.5));
        assert_eq!(bias.bonus_for_reading("neko"), (0.1, 2.5));
    }

    #[test]
    fn missing_reading_is_surface_only() {
        let bias = ProfileBias::parse("word\t\t0.5\t0.0\n");
        assert_eq!(bias.bonus_for_surface("word"), (0.5, 0.0));
        assert_eq!(bias.bonus_for_reading(""), (0.0, 0.0));
    }

    #[test]
    fn malformed_rows_are_skipped() {
        let bias = ProfileBias::parse(
            "good\tg\t1.0\t2.0\n\
             too_few_cols\t1.0\n\
             not_a_number\tx\tabc\t2.0\n\
             \tempty_surface\t1.0\t2.0\n",
        );
        assert_eq!(bias.bonus_for_surface("good"), (1.0, 2.0));
        assert_eq!(bias.bonus_for_surface("too_few_cols"), (0.0, 0.0));
        assert_eq!(bias.bonus_for_surface("not_a_number"), (0.0, 0.0));
    }

    #[test]
    fn empty_file_is_empty_bias() {
        let bias = ProfileBias::parse("");
        assert_eq!(bias.bonus_for_surface("anything"), (0.0, 0.0));
    }

    #[test]
    fn missing_file_returns_ok_none() {
        let path = std::env::temp_dir().join("kairo_definitely_missing_profile_bias.tsv");
        assert!(ProfileBias::load_file(&path).unwrap().is_none());
    }

    #[test]
    fn loads_from_file() {
        let path = write_temp("kairo_ut_profile_bias_load.tsv", "猫\tneko\t0.5\t1.0\n");
        let bias = ProfileBias::load_file(&path).unwrap().unwrap();
        assert_eq!(bias.bonus_for_surface("猫"), (0.5, 1.0));
        let _ = fs::remove_file(&path);
    }

    /// Cross-repo numeric contract: this file is byte-for-byte mirrored at
    /// `kairo-ai/tests/fixtures/profile_bias_golden.tsv`, generated there by
    /// `tests.test_export_bias.ExportBiasGoldenTest`. If this test's expected
    /// numbers ever need to change, update both copies together.
    #[test]
    fn parses_golden_fixture_shared_with_kairo_ai() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profile_bias_golden.tsv");
        let bias = ProfileBias::load_file(&path).unwrap().unwrap();

        let (b_exp, b_imp) = bias.bonus_for_surface("猫");
        assert!((b_exp - 0.0).abs() < 1e-6);
        assert!((b_imp - 2.291759).abs() < 1e-6);
        assert_eq!(bias.bonus_for_reading("neko"), (b_exp, b_imp));

        let (b_exp, b_imp) = bias.bonus_for_surface("関数");
        assert!((b_exp - 0.693147).abs() < 1e-6);
        assert!((b_imp - 0.0).abs() < 1e-6);
        assert_eq!(bias.bonus_for_reading("kansuu"), (b_exp, b_imp));
    }
}
