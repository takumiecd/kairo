# 07 — The `kairo` CLI

The CLI (`crates/kairo-cli`) is the primary way to grow and debug the engine
before the IME exists. It's a thin wrapper over `kairo_core::Converter`.

## Usage

```text
kairo [TEXT]        Convert TEXT (all args joined by spaces) and print the result.
kairo               Read stdin line by line; convert and print each line.

  -h, --help        Show help.
  -V, --version     Show version.
```

## Examples

```console
$ kairo "kono kansuu wo naosite"
この関数を直して

$ echo "src/main.rs no error wo naosite" | kairo
src/main.rs の error を直して

$ printf 'getUserData no modoriti wo cache suru youni site\n' | kairo
getUserData の戻り値を cache するようにして
```

## I/O contract

- **Argument mode:** all arguments are joined with single spaces, converted once,
  printed with a trailing newline.
- **stdin mode (no args):** one line in → one converted line out, streaming. Good
  for piping and for batch-checking case files.
- Exit code `0` on success; non-zero on an I/O error (with a `kairo:` message on
  stderr).

## Run from source

```console
$ cargo run -q -p kairo-cli -- "kono kansuu wo naosite"
```
