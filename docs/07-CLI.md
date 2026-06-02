# 07 — `kairo` CLI

CLI(`crates/kairo-cli`)は、IME が存在する前にエンジンを育て・デバッグする主役
です。`kairo_core::Converter` の薄いラッパーです。

## 使い方

```text
kairo [TEXT]        TEXT(全引数をスペース連結)を変換して出力。
kairo               標準入力を1行ずつ読み、各行を変換して出力。

  -h, --help        ヘルプを表示。
  -V, --version     バージョンを表示。
```

## 例

```console
$ kairo "kono kansuu wo naosite"
この関数を直して

$ echo "src/main.rs no error wo naosite" | kairo
src/main.rs の error を直して

$ printf 'getUserData no modoriti wo cache suru youni site\n' | kairo
getUserData の戻り値を cache するようにして
```

## 入出力仕様

- **引数モード:** 全引数をスペース1つで連結し、一度変換し、末尾改行付きで出力。
- **標準入力モード(引数なし):** 1行入力 → 1行変換出力をストリーミング。パイプや
  ケースファイルの一括検証に便利。
- 成功時は終了コード `0`、I/O エラー時は非ゼロ(stderr に `kairo:` メッセージ)。

## ソースから実行

```console
$ cargo run -q -p kairo-cli -- "kono kansuu wo naosite"
```
