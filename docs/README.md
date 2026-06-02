# Kairo design docs

Detailed design for **Kairo**, a romaji-to-Japanese input method for AI coding
agents. These documents describe *why* the engine is shaped the way it is, so
the implementation in `crates/` stays small and the rules stay explicit.

| # | Document | What it covers |
|---|----------|----------------|
| 01 | [overview](01-overview.md) | What Kairo is, who it's for, the name, the core philosophy |
| 02 | [architecture](02-architecture.md) | The pipeline, repo layout, the one swappable seam |
| 03 | [pipeline](03-pipeline.md) | Each stage in detail: tokenizer → … → scorer → join |
| 04 | [backend](04-backend.md) | `KanaKanjiBackend`, hybrid strategy, feature-flag plan |
| 05 | [dictionary](05-dictionary.md) | TSV schema, the shipped dictionaries, load order |
| 06 | [token classification](06-token-classification.md) | Protected / Romaji / Ambiguous / Symbol rules |
| 07 | [cli](07-cli.md) | The `kairo` command: I/O contract and examples |
| 08 | [testing](08-testing.md) | Test strategy and the golden-case TSV format |
| 09 | [roadmap](09-roadmap.md) | v0 → v5, the Swift IME, and the Rust↔Swift FFI plan |

## TL;DR

Kairo converts romaji typed in an English layout into a Japanese prompt **without
switching input modes**, while **preserving code, identifiers and English words**.

```text
kono kansuu no nmae wo wakariyasuku site   →   この関数の名前を分かりやすくして
getUserData no modoriti wo cache suru youni site
                                           →   getUserData の戻り値を cache するようにして
```

Guiding rule: **when in doubt, don't convert.**
