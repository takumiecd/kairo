//! Data-driven golden tests over the workspace-level case files.
//! These include the spec ch.23 success criteria, which must all pass.

use kairo_core::Converter;

fn cases(file: &str) -> Vec<(String, String)> {
    let path = format!("{}/../../tests/{}", env!("CARGO_MANIFEST_DIR"), file);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    text.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            let mut cols = l.split('\t');
            let input = cols.next().expect("input column").to_string();
            let expected = cols.next().expect("expected column").to_string();
            (input, expected)
        })
        .collect()
}

#[test]
fn conversion_golden_cases() {
    let kairo = Converter::new();
    for (input, expected) in cases("conversion_cases.tsv") {
        assert_eq!(kairo.convert(&input, ""), expected, "input: {input:?}");
    }
}

#[test]
fn typo_golden_cases() {
    let kairo = Converter::new();
    for (input, expected) in cases("typo_cases.tsv") {
        assert_eq!(kairo.convert(&input, ""), expected, "input: {input:?}");
    }
}
