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
`~/Library/Input Methods/` に配置 → LaunchServices 登録、までを行います。その後:

1. **ログアウト → 再ログイン**(または再起動)。
   入力ソースの一覧は**ログイン時にスキャン**されるため、これが最も確実です。
   `TISRegisterInputSource` は開発中の反復インストールで重複表示を残すことがあるため、
   Kairo の install script では使いません。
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

## AI backend を IME で使う

`../kairo-ai/artifacts/rnnt-trf-v2` を使う場合は、ローカル推論サーバを launchd に登録し、
IME が読む remote backend URL を `~/.config/kairo/remote_backend_url` に書きます。

```console
$ ../../tools/install_kairo_ai_launch_agent.sh
$ ./Scripts/install.sh
```

`install_kairo_ai_launch_agent.sh` はデフォルトで beam を狭めて起動します:

```text
beam_width=5
expansion_width=5
```

推論サーバが動いているかは次で確認できます:

```console
$ curl http://127.0.0.1:8765/health
```

IME 側は `kairo_converter_new()` の初期化時に、まず `KAIRO_REMOTE_BACKEND_URL`、次に
`~/.config/kairo/remote_backend_url` を読みます。設定がなければ従来の辞書 backend、
設定が不正なら辞書 backend に戻ります。

IME は入力が止まってから約250ms後に top-1 を自動表示します。↑/↓ は未確定入力が
ある時だけ beam 候補を巡回し、未入力時はアプリの通常カーソル移動に渡します。

Enter は「表示中の変換候補があれば即確定、まだ表示されていなければ今の raw を即時変換
してから確定」します。raw と異なる変換結果を Enter または候補選択で明示確定した場合は
feedback として保存されます。候補外の正解を登録したい場合だけ、候補ウィンドウ末尾の
「自分で入力する」を使います:

```text
~/.config/kairo/feedback.jsonl       # append-only イベント列(正準スキーマ)
~/.config/kairo/feedback_counts.json # 上記の集計(context|input -> {output: count})
~/.config/kairo/accepted.tsv         # 高頻度確定を昇格した登録辞書(自動生成)
~/.config/kairo/client_id            # 匿名の安定 ID(anon-<uuid>)
```

`feedback.jsonl` は唯一の正準ソースで、スキーマは kairo-ai の
`docs/FEEDBACK_SCHEMA.md` に定義。`feedback_counts.json` と `accepted.tsv` は
そこからの派生です。`accepted.tsv` は同じ (input → output) を一定回数以上・かつ
最頻出が一意に確定したときだけ昇格し、次回起動時に neural backend を**hard-override**
する登録辞書として読み込まれます(手動の `user.tsv` が常に優先)。

### プロファイルの定期更新(profile.json / profile_bias.tsv)

`accepted.tsv` の hard-override とは別に、`feedback.jsonl` はユーザープロファイル
(kairo-ai `docs/PROFILE.md`)の入力にもなります。プロファイルの構築・TSV 書き出しは
Python (kairo-ai) 側でしか行えないため、IME 自身(Swift)ではなく **launchd の定期ジョブ**
で回します:

```text
~/.config/kairo/feedback.jsonl
  -> (kairo-ai) python -m user_profile.refresh   # 15分間隔で定期実行
  -> ~/.config/kairo/profile.json                # 構築済みプロファイル
  -> ~/.config/kairo/profile_bias.tsv            # kairo-core が読むスコア融合用 TSV
```

インストール(kairo-ai の checkout パスが必要):

```bash
KAIRO_AI_REPO=/path/to/kairo-ai ./tools/install_profile_refresh_agent.sh
./tools/install_profile_refresh_agent.sh --dry-run   # 何も変更せずインストール先を確認するだけ
./tools/install_profile_refresh_agent.sh --uninstall # 削除
```

`profile_bias.tsv` は kairo-core が `Converter::with_standard_dictionaries()` /
`with_standard_dictionaries_and_remote_backend()` の初期化時に自動で読み込みます
(未生成・不正な内容でも no-op にフォールバックするため、プロファイルを一度も
構築していないユーザーの挙動は変わりません)。

## 操作(状態機械)

```text
Idle → Composing → Converted → Committed
```

| キー | Composing 中 | Converted 中 |
|------|------------|-------------|
| 文字 | バッファに追加、自動変換を予約 | raw に戻して継続 |
| Space | バッファに追加(raw の一部)、自動変換を予約 | raw に戻して継続 |
| ↑ / ↓ | 候補選択(候補なしなら即時変換)。未入力時は通常カーソル移動 | 前後候補へ移動 |
| Enter | 即時変換して確定 | 変換結果を確定 |
| Esc | キャンセル | raw に戻す |
| Backspace | 末尾削除 | raw に戻して削除 |

## 既知の制約

- 候補ウィンドウなし。上下矢印で marked text 上の候補は切り替わるが、候補リスト表示は未実装。
- 文全体を一括で neural backend に渡す pipeline は未実装(ロードマップ参照)。
