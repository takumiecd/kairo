//! End-to-end check that `profile_bias.tsv` (as produced by kairo-ai's
//! `user_profile.export_bias`, and refreshed periodically by
//! `user_profile.refresh` / `tools/install_profile_refresh_agent.sh`) actually
//! changes `Converter`'s output — not just that `ProfileBias::parse` can read
//! the file (see `profile.rs`'s own unit tests for that).
//!
//! This can only be observed through the public `Converter` API when there is
//! more than one candidate for a reading, since the default `DictBackend`
//! always emits exactly one. The `remote` backend can return several, so this
//! test stands up a tiny local HTTP fixture server (no real network access,
//! no external dependencies beyond what `--features remote` already pulls in)
//! that always answers with two fixed candidates for the reading "kansuu",
//! then compares `Converter::with_standard_dictionaries_and_remote_backend`'s
//! output with and without a `profile_bias.tsv` placed under
//! `$XDG_CONFIG_HOME/kairo/`.
//!
//! Reuses `tests/fixtures/profile_bias_golden.tsv` — the same golden fixture
//! that `profile.rs`'s unit tests parse and that kairo-ai's
//! `ExportBiasGoldenTest` produces — so the numbers driving this test are the
//! same numbers already pinned as a cross-repo contract, not a new ad hoc set.
//!
//! Only compiled under `--features remote`; both `kairo-cli` and `kairo-ffi`
//! depend on `kairo-core` with that feature enabled, so `cargo test
//! --workspace` unifies it in and this test actually runs (it isn't silently
//! skipped).

#![cfg(feature = "remote")]

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::thread;

use kairo_core::Converter;

/// The two fixed candidates our fake remote backend always returns for
/// "kansuu": a low-effort katakana rendering with the higher raw score, and
/// the kanji "関数" with a lower raw score. Without a profile, the higher raw
/// score wins. `profile_bias_golden.tsv` gives "関数" (reading "kansuu") an
/// explicit bonus B_exp=0.693147; with LAMBDA_EXP=2.0 (kairo-core's
/// `scorer::LAMBDA_EXP`) that's a fused-score bump of ~1.386, enough to flip
/// the ranking (9.0 + 1.386 > 10.0).
const FIXED_CANDIDATES_JSON: &str =
    r#"[{"text":"カンスウ","score":10.0},{"text":"関数","score":9.0}]"#;

/// Spawn a background thread serving a fixed JSON candidates response to any
/// POST request, forever (until the test process exits). Returns the
/// `.../convert` URL to hand to `Converter::with_standard_dictionaries_and_remote_backend`.
fn spawn_fixed_candidate_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind fixture server");
    let addr = listener.local_addr().expect("local_addr");
    let body = format!(r#"{{"candidates":{FIXED_CANDIDATES_JSON}}}"#);

    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            // We don't need to parse the request: this fixture always answers
            // the same fixed candidates regardless of what was asked. Just
            // drain enough of the request so the client's write doesn't block.
            let mut buf = [0u8; 8192];
            let _ = stream.read(&mut buf);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });

    format!("http://{addr}/convert")
}

/// A unique-per-run temp dir to use as `$XDG_CONFIG_HOME`, so `kairo/profile_bias.tsv`
/// resolves under it (see `dictionary::config_file_path`).
fn make_xdg_dir(name: &str) -> PathBuf {
    let dir = env::temp_dir().join(name);
    fs::create_dir_all(dir.join("kairo")).expect("create xdg kairo dir");
    dir
}

#[test]
fn profile_bias_tsv_changes_converter_output_end_to_end() {
    // Single test function (rather than several `#[test]` fns) deliberately:
    // it mutates the process-wide `XDG_CONFIG_HOME` env var, and cargo runs
    // `#[test]` functions within one binary on parallel threads by default,
    // which would race on that env var if split across tests.
    let url = spawn_fixed_candidate_server();

    // -- Baseline: no profile_bias.tsv present at all. --
    let baseline_xdg = make_xdg_dir("kairo_it_profile_bias_baseline_xdg");
    env::set_var("XDG_CONFIG_HOME", &baseline_xdg);
    let baseline = Converter::with_standard_dictionaries_and_remote_backend(&url)
        .expect("construct baseline converter");
    let baseline_out = baseline.convert("kansuu", "");
    assert_eq!(
        baseline_out, "カンスウ",
        "without a profile, the higher raw-score candidate should win"
    );

    // -- Personalized: profile_bias.tsv (the golden fixture) is present. --
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/profile_bias_golden.tsv");
    let personalized_xdg = make_xdg_dir("kairo_it_profile_bias_personalized_xdg");
    fs::copy(&golden, personalized_xdg.join("kairo/profile_bias.tsv"))
        .expect("copy golden profile_bias.tsv fixture");
    env::set_var("XDG_CONFIG_HOME", &personalized_xdg);
    let personalized = Converter::with_standard_dictionaries_and_remote_backend(&url)
        .expect("construct personalized converter");
    let personalized_out = personalized.convert("kansuu", "");
    assert_eq!(
        personalized_out, "関数",
        "the explicit B_exp bonus for 関数 (kansuu) in the golden fixture should flip the ranking"
    );

    assert_ne!(
        baseline_out, personalized_out,
        "placing profile_bias.tsv under $XDG_CONFIG_HOME/kairo should change the conversion result"
    );

    let _ = fs::remove_dir_all(&baseline_xdg);
    let _ = fs::remove_dir_all(&personalized_xdg);
}
