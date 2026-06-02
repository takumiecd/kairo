# 03 — Pipeline stages

Each stage is a small module in `crates/kairo-core/src/`. Data flows as a list of
`Piece`s (`Protected` / `Converted` / `Whitespace`) reassembled at the end.

## 1. tokenizer (`tokenizer.rs`)

Splits the input into **maximal runs** of whitespace and non-whitespace. A word
token is a single non-whitespace run, which keeps code spans whole:
`src/main.rs`, `getUserData`, `package.json` are each one token. Whitespace runs
are preserved verbatim so the join stage can reproduce or drop them.

## 2. protector (`protector.rs`)

Marks a word token as **Protected** (kept verbatim, never converted) when any of:

- contains an uppercase letter — `getUserData`, `README`, `UPPER_CASE`
- contains `_` — `snake_case`
- contains `/` — `src/main.rs`
- contains a digit — `version2`, `sha1`
- has an alphanumeric `.ext` suffix — `package.json`, `main.rs`
- is listed in the protect dictionary — `cache`, `error`, `arctx`, `null`, …

Protected tokens skip the rest of the pipeline. This is the guarantee from
[02-architecture](02-architecture.md): no backend can corrupt them.

## 3. typo corrector (`typo.rs`)

Dictionary-based for v0: `typo.tsv` maps a mistyped spelling to corrected
*romaji* (`nmae → namae`), which is then converted normally. Edit-distance /
scored correction is a later version. See [05-dictionary](05-dictionary.md).

## 4. backend — kana→kanji (`backend/`)

The only swappable stage. Given a `Segment { reading }` it returns scored
`Candidate`s. The default `DictBackend`:

- dictionary hit → the conversion at the entry's priority as score;
- miss → romaji→kana fallback (`romaji.rs`) at a low score.

So an unknown romaji token still becomes readable kana instead of latin letters.
See [04-backend](04-backend.md).

## 5. romaji normalizer (`romaji.rs`)

The fallback used by backends for readings not in the dictionary. Supports both
kunrei (`si`/`ti`/`tu`) and Hepburn (`shi`/`chi`/`tsu`) since developers mix
them, plus sokuon (doubled consonant → っ) and standalone `n` → ん. The table is
pragmatic, not exhaustive; the dictionary is always preferred when it has an entry.

## 6. scorer (`scorer.rs`)

v0: pick the highest-scoring candidate. This is the future home of richer
disambiguation (e.g. the `site → して` vs English `site` decision based on
neighbors — see [06-token-classification](06-token-classification.md)). Keeping
it separate means those rules grow without touching backends.

## 7. join (`lib.rs::join`)

Reassembles pieces in order. A whitespace piece is dropped **only** when both of
its nearest non-whitespace neighbors are `Converted` Japanese. So:

```text
getUserData の戻り値を cache するようにして
└Protected┘└Converted──┘└Protected┘└Converted┘
   keep space          keep spaces
```

Spaces between two Japanese pieces vanish; spaces touching preserved
code/English are kept. This single rule produces all the spec spacing examples.
