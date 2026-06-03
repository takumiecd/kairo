# Kairo macOS IME (v1 / v2)

Kairo の macOS 入力メソッド本体です。InputMethodKit を使い、ローマ字のまま打った
日本語をその場で変換します。

> v2 の構成: 変換ロジックは Rust の `kairo-core` 一本。Swift 側(`KairoConverter`)
> は FFI(C ABI, `crates/kairo-ffi`)経由で呼ぶだけの薄いラッパーで、ロジックの
> 重複はありません。`libkairo_ffi.a` を静的リンクするため、実行時に追加の dylib は
> 不要です([../../docs/09-ロードマップ.md](../../docs/09-ロードマップ.md))。

## 構成

```text
apps/macos-ime/
├── Package.swift
├── Sources/
│   ├── CKairoCore/           Rust の C ABI(kairo.h)を Swift へ公開する C ターゲット
│   │   ├── include/kairo.h        C ヘッダ(crates/kairo-ffi と同期)
│   │   ├── include/module.modulemap
│   │   └── lib/                   libkairo_ffi.a(build-core.sh が配置・git 管理外)
│   ├── KairoConverter/       変換エンジンの Swift ラッパー
│   │   └── Converter.swift        FFI 呼び出しのみ(kairo-core を呼ぶ)
│   └── KairoIME/             IME 本体(InputMethodKit)
│       ├── main.swift             IMKServer 起動
│       └── KairoInputController.swift  状態機械とキー処理
├── Resources/Info.plist      IME バンドルの Info.plist
├── Scripts/build-core.sh     Rust core をビルドして配置
├── Scripts/install.sh        ビルド & インストール
└── Tests/                    変換エンジンのテスト
```

## ビルドとテスト

```console
$ ./Scripts/build-core.sh   # まず Rust core(libkairo_ffi.a)をビルド & 配置
$ swift build               # CKairoCore + KairoConverter + KairoIME をビルド
$ swift test                # FFI 経由で kairo-core を検証(spec 5 ケース含む)
```

`build-core.sh` は `cargo build --release -p kairo-ffi` を実行し、`libkairo_ffi.a`
と `kairo.h` を `Sources/CKairoCore/` に配置します。`swift build`/`swift test` の
前に一度実行してください(`install.sh` は内部で自動実行します)。

## インストール

```console
$ ./Scripts/install.sh
```

スクリプトは release ビルド → `Kairo.app` を組み立て → **ad-hoc 署名** →
`~/Library/Input Methods/` に配置 → 入力ソースとして登録、までを行います。その後:

1. **ログアウト → 再ログイン**(または再起動)。
   入力ソースの一覧は**ログイン時にスキャン**されるため、これが最も確実です。
   実行時の登録 API は新規 IME を即時反映しないことがあります。
2. システム設定 > キーボード > 入力ソース > 「編集...」/「+」
3. 「日本語」カテゴリから **Kairo** を追加
4. メニューバーの入力ソースから Kairo を選択

登録できているかは次で確認できます(`FOUND` が出れば一覧に現れます):

```console
$ ./Scripts/check-registration.sh
```

> 必須メモ: IME の Info.plist には `NSPrincipalClass = NSApplication` が必要です
> (これが無いとログインスキャンで弾かれ、一覧に出ません)。`Resources/Info.plist`
> に含めてあります。また plist を変更したら必ず ad-hoc 署名し直す必要があります
> (`install.sh` が自動でやります)。

## 操作(状態機械)

```text
Idle → Composing → Converted → Committed
```

| キー | Composing 中 | Converted 中 |
|------|------------|-------------|
| 文字 | バッファに追加 | 確定後、新規入力 |
| Space | バッファに追加(raw の一部) | 確定後、新規入力 |
| ↑ / ↓ | 変換候補を表示 | 前後候補へ移動(現状は top-1 のみ) |
| Enter | raw のまま確定 | 変換結果を確定 |
| Esc | キャンセル | raw に戻す |
| Backspace | 末尾削除 | raw に戻して削除 |

## 既知の制約

- 候補ウィンドウなし。上下矢印は現状 top-1 変換の表示だけを行う。
- AI backend による beam 候補、文脈による曖昧性解決は未実装(ロードマップ参照)。
