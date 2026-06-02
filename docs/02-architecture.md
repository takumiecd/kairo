# 02 — Architecture

## Two layers

```text
Kairo.app / InputMethod (Swift, InputMethodKit)   ← v1+, not in this repo yet
        │  (FFI)
        ▼
kairo-core (Rust)   ← the conversion engine; shared by CLI and IME
        ▲
        │
kairo-cli (Rust)    ← `kairo "..."`, how we grow & debug the engine first
```

The IME shell must be Swift (InputMethodKit is Obj-C/Swift only). The conversion
engine is Rust so it can be reused by the CLI today and by other platforms later.
We grow the engine through the CLI first because debugging a resident IME is slow.

> Language decision: **Rust core + Swift IME**, chosen because Kairo is expected
> to ship beyond macOS. The cost is a Rust↔Swift FFI boundary at v2
> (see [09-roadmap](09-roadmap.md)).

## The pipeline

```text
input string
  → tokenizer     split into words + whitespace; keep code spans intact
  → protector     mark code / identifiers / English as Protected
  → typo          correct mistyped romaji (dictionary-based)
  → backend       reading → candidates          ← the ONLY swappable stage
  → scorer        pick the best candidate
  → join          reassemble; drop spaces only between two Japanese pieces
output string
```

### The one swappable seam

Only **kana→kanji** (the `backend`) is replaceable. Everything that defines
Kairo's behavior — tokenization, protection, scoring, spacing — is fixed and
owned by the engine.

**Invariant:** protected tokens never reach a backend. Therefore *no* backend,
including an aggressive general-purpose engine, can corrupt code. This is what
lets us later borrow AzooKey/mozc's vocabulary for kanji *without* giving up
Kairo's "don't convert code" guarantee. See [04-backend](04-backend.md).

## Repository layout

```text
kairo/
├── Cargo.toml                 # workspace
├── crates/
│   ├── kairo-core/            # engine (lib, dependency-free)
│   │   ├── src/
│   │   │   ├── lib.rs         # Converter public API + join()
│   │   │   ├── token.rs       # Token / TokenKind / Piece
│   │   │   ├── tokenizer.rs
│   │   │   ├── protector.rs
│   │   │   ├── romaji.rs      # romaji→kana fallback
│   │   │   ├── typo.rs
│   │   │   ├── dictionary.rs
│   │   │   ├── scorer.rs
│   │   │   └── backend/       # KanaKanjiBackend + DictBackend + NullBackend
│   │   ├── dict/              # base/dev/typo/protect .tsv (embedded at build)
│   │   └── tests/             # conversion + protection integration tests
│   └── kairo-cli/             # `kairo` binary
├── docs/                      # this directory
└── tests/                     # workspace-level golden case TSVs
```

## Data types (engine)

```rust
// backend/mod.rs
pub struct Segment   { pub reading: String }
pub struct Candidate { pub text: String, pub score: f32 }
pub trait KanaKanjiBackend {
    fn convert(&self, seg: &Segment) -> Vec<Candidate>;
    fn name(&self) -> &str;
}

// lib.rs
pub struct Converter { /* dict, typo, backend */ }
impl Converter {
    pub fn new() -> Self;                                   // DictBackend + shipped dicts
    pub fn with_backend(b: Box<dyn KanaKanjiBackend>) -> Self;
    pub fn convert(&self, input: &str) -> String;
}
```
