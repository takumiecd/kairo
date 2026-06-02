# 08 — Testing

## Layers

| Layer | Location | What it guards |
|-------|----------|----------------|
| Unit tests | `#[cfg(test)]` in each `src/*.rs` | per-stage behavior (tokenizer, romaji, protector, dictionary, typo, scorer, backends) |
| Golden conversion | `crates/kairo-core/tests/conversion.rs` + `tests/*.tsv` | end-to-end conversions, incl. the spec ch.23 success criteria |
| Protection regression | `crates/kairo-core/tests/protection.rs` | the "never corrupt code" promise |
| Doctest | `lib.rs` example | the public API example stays correct |

## Golden case files

Data-driven, so cases are added by editing TSV, not Rust:

```text
tests/conversion_cases.tsv   # input <TAB> expected
tests/typo_cases.tsv         # input <TAB> expected (mistyped romaji)
```

`#` lines and blanks are ignored. `conversion.rs` reads these via
`CARGO_MANIFEST_DIR/../../tests/...` and asserts each row.

The five spec success cases are mandatory and live at the top of
`conversion_cases.tsv`:

```text
kono kansuu wo naosite                              → この関数を直して
kono kansuu no nmae wo wakariyasuku site            → この関数の名前を分かりやすくして
getUserData no modoriti wo cache suru youni site    → getUserData の戻り値を cache するようにして
src/main.rs no error wo naosite                     → src/main.rs の error を直して
arctx no transition ni payload wo tuika site        → arctx の transition に payload を追加して
```

## Running

```console
$ cargo test                      # everything
$ cargo test --test conversion    # golden cases only
$ cargo test --test protection    # protection regression only
```

## Adding a case

1. Add a `input <TAB> expected` row to the relevant TSV.
2. If it needs new vocabulary, add a minimal entry to `dict/*.tsv` — but weigh it
   against "when in doubt, don't convert." Prefer the smallest dictionary that
   makes real prompts work.
3. `cargo test`.
