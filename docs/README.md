# Kairo 設計ドキュメント

**Kairo** — AI コーディングエージェントのためのローマ字→日本語入力メソッド —
の設計ドキュメントです。エンジンが*なぜ*この形なのかを記し、`crates/` の実装を
小さく、ルールを明確に保つことを目的とします。

| # | ドキュメント | 内容 |
|---|----------|----------------|
| 01 | [概要](01-概要.md) | Kairo とは何か、対象、名前の由来、中心思想 |
| 02 | [アーキテクチャ](02-アーキテクチャ.md) | パイプライン、リポジトリ構成、唯一の差し替え点 |
| 03 | [パイプライン](03-パイプライン.md) | 各ステージの詳細: tokenizer → … → scorer → join |
| 04 | [バックエンド](04-バックエンド.md) | `KanaKanjiBackend`、ハイブリッド戦略、feature flag 計画 |
| 05 | [辞書](05-辞書.md) | TSV スキーマ、同梱辞書、ロード順 |
| 06 | [token分類](06-token分類.md) | Protected / Romaji / Ambiguous / Symbol の判定規則 |
| 07 | [CLI](07-CLI.md) | `kairo` コマンドの入出力仕様と例 |
| 08 | [テスト](08-テスト.md) | テスト戦略と golden ケース TSV の形式 |
| 09 | [ロードマップ](09-ロードマップ.md) | v0 → v5、Swift IME、Rust↔Swift FFI 計画 |
| 10 | [kairo-ai 導入ガイド](10-kairo-ai導入ガイド.md) | kairo-ai モデルの接続手順（CLI・IME・launchd） |

## 要約

Kairo は、英字レイアウトのまま打ったローマ字日本語を、**入力モードを切り替えずに**
日本語プロンプトへ変換します。その際、**コード・識別子・英単語はそのまま残します**。

```text
kono kansuu no nmae wo wakariyasuku site   →   この関数の名前を分かりやすくして
getUserData no modoriti wo cache suru youni site
                                           →   getUserData の戻り値を cache するようにして
```

基本方針: **迷ったら変換しない。**
