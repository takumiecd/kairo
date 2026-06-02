# 09 — Roadmap

## Versions

### v0 — CLI prototype *(this repo)*
Rust `kairo-core` + `kairo` CLI. Validates the engine: dictionary design, typo
correction, code protection, spacing. Dependency-free, fully local.

```console
$ kairo "kono kansuu wo naosite"   →   この関数を直して
```

### v1 — macOS IME MVP
Swift IME via InputMethodKit. Registered as a system input source.
Space = convert, Enter = commit, Esc = revert to romaji. No candidate window, no
LLM. May reimplement a minimal engine in Swift to avoid FFI at first.

State machine: `Idle → Composing → Converted → Committed`.

### v2 — coding-prompt hardening + Rust core via FFI
Wire the Swift IME to `kairo-core` over FFI so CLI and IME share one engine.
CamelCase/snake_case/path protection, dev vocabulary, project dictionary.

### v3 — typo correction & disambiguation
Edit distance, frequency-weighted typo dictionary, and contextual `site → して`
vs English `site` in the scorer.

### v4 — candidate window
Show multiple candidates (`site → して / site`, `model → model / モデル`).

### v5 — AI-assisted strong conversion
Optional local-LLM or API backend for aggressive conversion — but normal
conversion stays local. Implemented as a `KanaKanjiBackend`
([04-backend](04-backend.md)), opt-in behind a feature flag.

## Key technical bets

- **Rust core + Swift IME** because Kairo is expected to ship beyond macOS. The
  cost is the v2 FFI boundary; v1 sidesteps it.
- **CLI-first** because debugging a resident IME is slow — grow the engine where
  it's cheap to test.
- **One swappable seam** (kana→kanji) so external vocabulary can be borrowed
  later without surrendering code protection.

## Success criteria (from the spec)

- Actually usable on top of Codex / Claude Code.
- Fewer switches to the Japanese IME.
- Never breaks code vocabulary.
- Common prompts convert naturally.
- A wrong conversion is one Esc away from the original romaji.
