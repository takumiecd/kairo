# 05 — Dictionaries

All dictionaries are TSV. v0 embeds the shipped files into the binary with
`include_str!`, so the engine has **no filesystem dependency** and works offline.

## Files (`crates/kairo-core/dict/`)

| File | Purpose | Columns |
|------|---------|---------|
| `base.tsv` | grammar, particles, common phrases/verbs | `input output type priority` |
| `dev.tsv` | developer vocabulary (関数 / 戻り値 / 入力 …) | `input output type priority` |
| `typo.tsv` | mistyped romaji → corrected romaji | `input corrected type priority` |
| `protect.tsv` | lowercase tokens to never convert | `token type` |

## Schema

Conversion rows (`base`, `dev`):

```tsv
input        output    type      priority
kono         この      phrase    100
kansuu       関数      noun      100
modoriti     戻り値    noun      100
site         して      verb      70
```

- `input` is **romaji** (kunrei-friendly: `si`/`ti`/`tu` welcome).
- `priority` resolves conflicts — higher wins. The romaji→kana fallback scores
  below all real entries (so dictionary hits always win).
- `type` is currently informational (noun/verb/particle/phrase/typo); future
  scorers may use it.

Protect rows (`protect.tsv`) are lowercase tokens that rule-based protection
would miss because they have no uppercase/underscore/slash/digit/dot — e.g.
`cache`, `error`, `arctx`, `null`. Matching is case-insensitive.

## Load order

```text
base → dev → (typo: separate map) → [later] user → project
```

Later sources override earlier ones on the same key (higher priority still wins
within a source). Planned, not in v0:

- **user**: `~/.config/kairo/user.tsv`
- **project**: `./.kairo.tsv` (per-repo terms — your identifiers, product names)

## Curation principle

Keep dictionaries **small and deliberate**. Every entry is a decision to convert
something, which runs against "when in doubt, don't convert." The shipped set is
sized to cover the spec's success cases plus core developer vocabulary — not to
maximize coverage. Breadth is what an external backend ([04](04-backend.md)) is
for.
