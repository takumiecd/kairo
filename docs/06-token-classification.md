# 06 — Token classification

After tokenizing, every word token falls into one of four classes. v0 implements
A, B and D fully; C (Ambiguous) is handled by a simple default now, with the real
mechanism (the scorer) reserved for later.

## A. Protected

Never converted; kept verbatim. Detected by `protector.rs` via rules **or** the
protect dictionary:

```text
getUserData   src/main.rs   package.json   README   UPPER_CASE   sha1
cache   error   commit   branch   payload   transition   arctx   null   true
```

Rules: contains uppercase / `_` / `/` / a digit / a `.ext` suffix, or is in
`protect.tsv`.

## B. Romaji Japanese

The conversion target. Plain lowercase romaji that maps to Japanese:

```text
kono   kansuu   namae   modoriti   suru   site   naosite   tuika   sakujo
```

Plus typo'd forms that `typo.tsv` repairs first (`nmae → namae`).

## C. Ambiguous

Context-dependent — could be Japanese or an English word:

```text
site   model   agent   file   error   test   cache   line   commit
```

`site` is the canonical example:

```text
kono kansuu wo naosite   →   site = して
web site wo mite         →   site stays "site"
```

**v0 policy:** disambiguation is dictionary-driven, not contextual. Tokens we want
kept as English (`cache`, `error`, `file`, `test`, …) are in `protect.tsv` and
therefore class A. Tokens we want converted (`site → して`) are in the conversion
dictionary. This resolves every spec case correctly without context analysis.

**Later (v3+):** true context disambiguation lives in `scorer.rs` — e.g. prefer
`して` when neighbors are romaji-Japanese, keep `site` when neighbors are English.
The architecture already routes the decision through the scorer, so adding it
doesn't disturb tokenization or backends.

## D. Symbol / whitespace

Whitespace runs are preserved by the tokenizer and handled by the join rule (drop
only between two converted pieces — see [03-pipeline](03-pipeline.md)). Other
punctuation rides along inside word tokens for v0; dedicated symbol handling is a
later refinement.
