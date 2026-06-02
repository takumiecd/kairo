# 04 — The kana→kanji backend

## Why a seam here, and only here

The hard, vocabulary-heavy part of Japanese input is **kana→kanji**. macOS has no
public API for it, but excellent open-source engines exist (notably
`AzooKeyKanaKanjiConverter` in Swift; also mozc, Anthy/libskk). We want to be
able to borrow that vocabulary — *without* inheriting their behavior, because a
general engine over-converts and would mangle code.

The resolution: make **only** kana→kanji swappable. Tokenization, protection,
scoring and spacing stay fixed and own Kairo's behavior.

```rust
pub trait KanaKanjiBackend {
    fn convert(&self, seg: &Segment) -> Vec<Candidate>;
    fn name(&self) -> &str;
}
```

**Invariant:** the protector runs *before* the backend, so protected tokens never
reach it. No backend — built-in or external — can corrupt code.

## v0 backends

| Backend | Module | Behavior |
|---------|--------|----------|
| `DictBackend` (default) | `backend/dict.rs` | dictionary hit, else romaji→kana fallback |
| `NullBackend` | `backend/null.rs` | romaji→kana only (no kanji); baseline / "kana mode" |

Select a backend via `Converter::with_backend(...)`.

## Don't replace — compose (planned)

The point of "both self-built and delegated" is **not** an either/or switch. The
self-built dictionary should keep winning on the vocabulary Kairo cares about,
and an external engine should only fill gaps. That's a composing backend:

```text
HybridBackend {
    primary:  DictBackend       // dev vocab (modoriti → 戻り値) always wins
    fallback: AzooKeyBackend    // unknown general words borrow external vocab
    policy:   dict_first | external_first | merge
}
```

The scorer makes the final call, so external candidates are still subject to
Kairo's ranking. Self-built-only, delegated, and hybrid are all the *same*
mechanism — different `KanaKanjiBackend` implementations — so there is no
either/or design debt.

## Feature-flag strategy

External engines carry heavy dependencies. They are opt-in at compile time so the
default build stays dependency-free and `cargo build`-able by anyone:

```toml
# crates/kairo-core/Cargo.toml (planned)
[features]
default = []          # DictBackend + NullBackend only, zero deps
azookey = [...]        # adds AzooKeyBackend (Swift-side / FFI)
mozc    = [...]        # adds MozcBackend
```

A planned `offline_only` config flag hard-disables any networked/external engine,
so the IME can be trusted to stay local with one switch.
