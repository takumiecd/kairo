# 10 — kairo-ai 導入ガイド

このドキュメントは、`kairo-ai` の学習済みモデルを `kairo`（CLI / macOS IME）に
接続するまでの手順を 0 からまとめたものです。

> **⚠️ 現在のモデルの制限について:**
> 現在公開している AI モデルは、まだコマンド名やプログラミングの専門用語に特化した学習を行っていません。
> そのため、一部の技術用語が正しく変換されない場合がありますが、これは今後のアップデートで改善される予定です。

## 前提

```text
~/Desktop/dev/
├── kairo/        ← このリポジトリ
└── kairo-ai/     ← AI モデルリポジトリ（隣に clone）
```

- macOS（Apple Silicon / Intel）
- [uv](https://docs.astral.sh/uv/) がインストール済み
- Rust ツールチェイン（`cargo`）がインストール済み

## 1. kairo-ai を用意する

### 1-1. clone

```bash
cd ~/Desktop/dev
git clone https://github.com/takumiecd/kairo-ai.git
cd kairo-ai
```

### 1-2. Python 依存のインストール

```bash
uv sync
```

`uv.lock` がコミットされているため、依存バージョンが完全に再現されます。

### 1-3. 学習済みモデルのダウンロード

```bash
uv run hf download takumiecd/kairo-rnnt-trf-v2 \
  --local-dir artifacts/rnnt-trf-v2
```

> **注:** Hugging Face CLI は `uv sync` で入る `huggingface_hub` に同梱されています。
> 別途インストールは不要です。

### 1-4. 動作確認（推論テスト）

```bash
uv run python -m decode.greedy \
  --artifact-dir artifacts/rnnt-trf-v2 \
  --input "wagahaihanekodearu."
# => 吾輩は猫である。
```

ここまでで kairo-ai 側の準備は完了です。

---

## 2. CLI で接続する（手動起動）

最もシンプルな確認方法です。ターミナルを2つ使います。

### ターミナル 1: AI サーバを起動

```bash
cd ~/Desktop/dev/kairo-ai
uv run python ../kairo/tools/kairo_ai_server.py \
  --artifact-dir artifacts/rnnt-trf-v2 \
  --host 127.0.0.1 \
  --port 8765
```

`kairo-ai server listening on http://127.0.0.1:8765` と表示されれば OK。

### ターミナル 2: kairo CLI から呼ぶ

```bash
cd ~/Desktop/dev/kairo
cargo run -p kairo-cli -- \
  --remote http://127.0.0.1:8765/convert \
  "wagahaihanekodearu."
# => 吾輩は猫である。
```

環境変数でも指定できます:

```bash
export KAIRO_REMOTE_BACKEND_URL=http://127.0.0.1:8765/convert
cargo run -p kairo-cli -- "kono kansuu wo naosite"
```

> **フォールバック:** サーバが落ちている場合や候補が空の場合、`RemoteBackend` は
> 自動で辞書 backend に戻ります。CLI が固まることはありません。

---

## 3. IME で接続する（launchd 常駐）

IME で使うには、AI サーバを macOS の launchd に常駐登録します。

### 3-1. インストールスクリプトを実行

```bash
cd ~/Desktop/dev/kairo
./tools/install_kairo_ai_launch_agent.sh
```

このスクリプトは以下を自動で行います:

1. `kairo-ai` リポジトリと artifact の存在を確認
2. `~/Library/LaunchAgents/dev.kairo.ai-server.plist` を生成
3. launchd に登録（ログイン時自動起動 + クラッシュ時自動再起動）
4. `~/.config/kairo/remote_backend_url` に URL を書き込み

### 3-2. サーバ起動を確認

```bash
curl http://127.0.0.1:8765/health
# => {"ok": true, "model": "/Users/.../artifacts/rnnt-trf-v2"}
```

### 3-3. IME をリビルド・再登録

```bash
cd apps/macos-ime
./Scripts/install.sh
```

IME は起動時に `~/.config/kairo/remote_backend_url` を読み、自動で
`RemoteBackend` を使います。設定がなければ従来の辞書 backend で動きます。

---

## 4. カスタマイズ

### 環境変数でオーバーライド

| 変数 | デフォルト | 説明 |
|---|---|---|
| `KAIRO_AI_REPO` | `../kairo-ai` | kairo-ai の場所 |
| `ARTIFACT_DIR` | `$KAIRO_AI_REPO/artifacts/rnnt-trf-v2` | モデル artifact |
| `HOST` | `127.0.0.1` | バインドアドレス |
| `PORT` | `8765` | ポート番号 |
| `BEAM_WIDTH` | `5` | ビームサーチ幅 |
| `EXPANSION_WIDTH` | `5` | ビーム拡張幅 |

```bash
PORT=9999 ./tools/install_kairo_ai_launch_agent.sh
```

### ログの確認

```bash
tail -f ~/.config/kairo/logs/ai-server.out.log
tail -f ~/.config/kairo/logs/ai-server.err.log
```

---

## 5. トラブルシューティング

### サーバが起動しない

```bash
# launchd のステータスを確認
launchctl print gui/$(id -u)/dev.kairo.ai-server

# 手動で再起動
launchctl kickstart -k gui/$(id -u)/dev.kairo.ai-server
```

### `uv` が見つからない

```bash
# install スクリプトは $PATH から uv を探します。
# 見つからない場合は UV_BIN で明示指定:
UV_BIN=/opt/homebrew/bin/uv ./tools/install_kairo_ai_launch_agent.sh
```

### IME が辞書 backend のまま

1. `~/.config/kairo/remote_backend_url` の中身を確認
2. `curl http://127.0.0.1:8765/health` でサーバが応答するか確認
3. IME のリビルド・再登録（`./Scripts/install.sh`）を忘れていないか確認
4. kairo-ffi は起動時にしか設定を読まないため、IME の再起動が必要

### サーバへの接続が遅い

`RemoteBackend` のデフォルトタイムアウトは **5秒** です。初回推論はモデルロードで
時間がかかることがあります。2回目以降はモデルがメモリに乗っているため高速です。

---

## 6. アーキテクチャの全体像

```text
┌───────────────────────────────────────────┐
│  kairo (Rust)                             │
│                                           │
│  CLI / IME                                │
│    → tokenizer → protector → typo         │
│    → RemoteBackend ─── HTTP ───┐          │
│         ↓ fallback             │          │
│      DictBackend               │          │
│    → scorer → join             │          │
└────────────────────────────────┼──────────┘
                                 │
                    localhost:8765│
                                 ▼
┌───────────────────────────────────────────┐
│  kairo-ai (Python)                        │
│                                           │
│  kairo_ai_server.py                       │
│    → decode.beam.beam_search_decode       │
│    → rnnt-trf-v2 (PyTorch)               │
│    → JSON { candidates: [{text, score}] } │
└───────────────────────────────────────────┘
```

保護された token（コード、識別子）は `RemoteBackend` に**渡りません**。
protector が先に走るため、AI モデルがどんな出力をしてもコードは壊れません。

---

## 7. 次のステップ（ロードマップ）

現在の構成はあくまで **HTTP ブリッジ**（Python サーバ経由）です。
将来的には:

1. モデルを ONNX / Safetensors にエクスポート
2. Rust 側で直接推論（`ort` crate 等）
3. Python プロセスが不要になり、IME 単体で完結

詳細は [09-ロードマップ](09-ロードマップ.md) の v5 を参照。
