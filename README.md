# Kairo

**Romaji to Kana/Japanese for coding agents.**

Kairo lets you type Japanese prompts in romaji **without switching input modes**.
It's built for Codex, Claude Code, terminals, and AI coding workflows — you stay
in the English layout, type romaji, and Kairo turns the Japanese parts into
Japanese while **leaving your code alone**.

```text
kono kansuu no nmae wo wakariyasuku site
```

becomes:

```text
この関数の名前を分かりやすくして
```

Kairo preserves code-like tokens:

```text
getUserData no modoriti wo cache suru youni site
```

becomes:

```text
getUserData の戻り値を cache するようにして
```

Guiding rule: **when in doubt, don't convert.** Identifiers, paths, keywords and
chosen English words are kept verbatim. The default conversion is **fully local
and dependency-free** — an IME runs on every keystroke and must not depend on the
network.

> Status: **v0** — the Rust conversion engine (`kairo-core`) and a CLI (`kairo`).
> The macOS IME is the next milestone. See [docs/09-roadmap](docs/09-roadmap.md).

## Try it

```console
$ cargo run -q -p kairo-cli -- "kono kansuu wo naosite"
この関数を直して

$ echo "src/main.rs no error wo naosite" | cargo run -q -p kairo-cli
src/main.rs の error を直して
```

Install the binary:

```console
$ cargo install --path crates/kairo-cli
$ kairo "arctx no transition ni payload wo tuika site"
arctx の transition に payload を追加して
```

## How it works

```text
input
  → tokenizer   split into words + whitespace (code spans kept intact)
  → protector   keep code / identifiers / English verbatim
  → typo        correct mistyped romaji
  → backend     kana → kanji        ← the only swappable stage
  → scorer      pick the best candidate
  → join        drop spaces only between two Japanese pieces
output
```

Only **kana→kanji** is swappable; everything that defines Kairo's behavior is
fixed. Because protected tokens never reach a backend, an external engine
(AzooKey/mozc, later and optional) can add vocabulary **without** ever corrupting
code. Full design: [docs/](docs/).

## Use as a library

```rust
use kairo_core::Converter;

let kairo = Converter::new();
assert_eq!(kairo.convert("kono kansuu wo naosite"), "この関数を直して");
```

## Develop

```console
$ cargo build
$ cargo test          # unit + golden (incl. spec cases) + protection regression
```

Conversion behavior is data-driven — add a row to `tests/conversion_cases.tsv`
and (if needed) a minimal dictionary entry under `crates/kairo-core/dict/`. See
[docs/08-testing](docs/08-testing.md).

## Project layout

```text
crates/kairo-core   the conversion engine (Rust, dependency-free)
crates/kairo-cli    the `kairo` command
crates/kairo-core/dict   embedded TSV dictionaries
docs/               design documents
tests/              workspace-level golden cases
```

## License

MIT — see [LICENSE](LICENSE).
