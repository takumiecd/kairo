# Kairo macOS IME (v1)

Kairo の macOS 入力メソッド本体です。InputMethodKit を使い、ローマ字のまま打った
日本語をその場で変換します。

> v1 の方針: FFI を避けるため、変換ロジック(`KairoConverter`)は Rust の
> `kairo-core` の挙動を Swift へ移植した仮実装です。spec ch.23 の 5 ケースは
> Rust 側と同じ結果を返します。v2 で `kairo-core` を FFI して一本化する予定です
> ([../../docs/09-ロードマップ.md](../../docs/09-ロードマップ.md))。

## 構成

```text
apps/macos-ime/
├── Package.swift
├── Sources/
│   ├── KairoConverter/        変換エンジン(純 Swift・テスト可能)
│   │   ├── Converter.swift        パイプライン本体
│   │   ├── KairoDictionary.swift  同梱辞書(dict/*.tsv を移植)
│   │   └── RomajiNormalizer.swift ローマ字→かな フォールバック
│   └── KairoIME/              IME 本体(InputMethodKit)
│       ├── main.swift             IMKServer 起動
│       └── KairoInputController.swift  状態機械とキー処理
├── Resources/Info.plist      IME バンドルの Info.plist
├── Scripts/install.sh        ビルド & インストール
└── Tests/                    変換エンジンのテスト
```

## ビルドとテスト

```console
$ swift build          # KairoConverter + KairoIME をビルド
$ swift test           # 変換エンジンのテスト(spec 5 ケース含む)
```

## インストール

```console
$ ./Scripts/install.sh
```

スクリプトは release ビルドし、`Kairo.app` を組み立てて
`~/Library/Input Methods/` にインストールします。その後:

1. システム設定 > キーボード > 入力ソース > 「+」
2. 「日本語」カテゴリから **Kairo** を追加
3. メニューバーの入力ソースから Kairo を選択

初回は反映にログアウト/再ログインが必要な場合があります。

## 操作(状態機械)

```text
Idle → Composing → Converted → Committed
```

| キー | Composing 中 | Converted 中 |
|------|------------|-------------|
| 文字 | バッファに追加 | 確定後、新規入力 |
| Space | 変換 | (将来: 次候補) |
| Enter | raw のまま確定 | 変換結果を確定 |
| Esc | キャンセル | raw に戻す |
| Backspace | 末尾削除 | raw に戻して削除 |
| Shift+Space | raw のまま確定 | raw のまま確定 |

## 既知の制約(v1)

- 候補ウィンドウなし(一発変換)。
- 変換辞書は `kairo-core` のサブセットを Swift に移植したもの(v2 で FFI 統合)。
- Option+Space の強変換、文脈による曖昧性解決は未実装(ロードマップ参照)。
