# Kairo

**コーディングエージェントのための、ローマ字→かな/日本語 IME。**

Kairo は、**入力モードを切り替えずに**ローマ字のまま日本語プロンプトを打てる
macOS 向け IME です。Codex / Claude Code / ターミナル / AI コーディング作業の
ために設計されています。英字レイアウトのままローマ字で打つと、Kairo が日本語の
部分だけを日本語にし、**コードはそのまま残します**。

```text
kono kansuu no nmae wo wakariyasuku site
```

は次のようになります:

```text
この関数の名前を分かりやすくして
```

Kairo はコードらしい token を保護します:

```text
getUserData no modoriti wo cache suru youni site
```

は次のようになります:

```text
getUserData の戻り値を cache するようにして
```

基本方針: **迷ったら変換しない。** 識別子・パス・予約語・選んだ英単語はそのまま
残します。既定の変換は**完全にローカルで依存ゼロ**です。IME は打鍵のたびに走る
ので、ネットワークに依存させません。

> ステータス: **v2** — Rust 変換エンジン(`kairo-core`)+ CLI(`kairo`)、
> C ABI(`kairo-ffi`)、macOS IME(`apps/macos-ime`, Swift/InputMethodKit)。
> IME は FFI 経由で `kairo-core` を呼ぶため、変換ロジックは一本化されている。
> 詳細は [docs/09-ロードマップ](docs/09-ロードマップ.md)。

## 試す

CLI:

```console
$ cargo run -q -p kairo-cli -- "kono kansuu wo naosite"
この関数を直して

$ echo "src/main.rs no error wo naosite" | cargo run -q -p kairo-cli
src/main.rs の error を直して
```

バイナリをインストール:

```console
$ cargo install --path crates/kairo-cli
$ kairo "arctx no transition ni payload wo tuika site"
arctx の transition に payload を追加して
```

macOS IME (v1):

```console
$ cd apps/macos-ime && swift build
```

ビルドと登録の手順は [apps/macos-ime/README.md](apps/macos-ime/README.md) を参照。

## しくみ

```text
入力
  → tokenizer   単語と空白に分割（コード span はそのまま保持）
  → protector   コード/識別子/英単語をそのまま残す
  → typo        打ち間違いローマ字を補正
  → backend     かな → 漢字            ← 唯一差し替え可能なステージ
  → scorer      最良の候補を選ぶ
  → join        日本語どうしの間の空白だけを落とす
出力
```

差し替え可能なのは**かな→漢字**(`backend`)だけで、Kairo の挙動を決める部分は
固定です。protector が backend より先に走るので、保護された token は backend に
渡らず、外部エンジン(後述・任意)を足してもコードが壊れません。設計の全体は
[docs/](docs/) を参照。

## ライブラリとして使う

```rust
use kairo_core::Converter;

let kairo = Converter::new();
assert_eq!(kairo.convert("kono kansuu wo naosite", ""), "この関数を直して");
```

## 開発

```console
$ cargo build
$ cargo test          # ユニット + golden(spec ケース含む) + コード保護の回帰
```

変換の挙動はデータ駆動です。`tests/conversion_cases.tsv` に1行追加し、必要なら
`crates/kairo-core/dict/` に最小限の辞書エントリを足します。詳しくは
[docs/08-テスト](docs/08-テスト.md)。

## 構成

```text
crates/kairo-core        変換エンジン（Rust・依存ゼロ）
crates/kairo-cli         `kairo` コマンド
crates/kairo-ffi         C ABI（libkairo_ffi.a）。Swift から FFI で呼ぶ
crates/kairo-core/dict   埋め込みの TSV 辞書
apps/macos-ime           macOS IME（Swift / InputMethodKit・FFI で kairo-core を呼ぶ）
docs/                    設計ドキュメント
tests/                   ワークスペース共通の golden ケース
```

## ライセンス

MIT — [LICENSE](LICENSE) を参照。
