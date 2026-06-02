#!/usr/bin/env bash
# Kairo IME を release ビルドし、Kairo.app を組み立てて
# ~/Library/Input Methods/ にインストールする。
#
# 使い方:
#   ./Scripts/install.sh
#
# インストール後、システム設定 > キーボード > 入力ソース で「Kairo」を
# 追加して有効化する(初回はログアウト/再ログインが必要な場合がある)。

set -euo pipefail

PKG_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="Kairo.app"
INSTALL_DIR="$HOME/Library/Input Methods"
BUILD_APP="$PKG_DIR/.build/$APP_NAME"
EXECUTABLE="KairoIME"

echo "==> Rust core(kairo-ffi)をビルドして配置"
"$PKG_DIR/Scripts/build-core.sh"

echo "==> release ビルド"
swift build -c release --package-path "$PKG_DIR"

BIN_PATH="$(swift build -c release --package-path "$PKG_DIR" --show-bin-path)/$EXECUTABLE"
if [[ ! -x "$BIN_PATH" ]]; then
    echo "エラー: 実行ファイルが見つかりません: $BIN_PATH" >&2
    exit 1
fi

echo "==> $APP_NAME を組み立て"
rm -rf "$BUILD_APP"
mkdir -p "$BUILD_APP/Contents/MacOS"
cp "$PKG_DIR/Resources/Info.plist" "$BUILD_APP/Contents/Info.plist"
cp "$BIN_PATH" "$BUILD_APP/Contents/MacOS/$EXECUTABLE"

echo "==> $INSTALL_DIR へインストール"
mkdir -p "$INSTALL_DIR"
rm -rf "$INSTALL_DIR/$APP_NAME"
cp -R "$BUILD_APP" "$INSTALL_DIR/$APP_NAME"

# 入力ソースとして登録(可能なら)。
REGISTER="/System/Library/Frameworks/Carbon.framework/Frameworks/HIToolbox.framework/Support/registerIM"
if [[ -x "$REGISTER" ]]; then
    "$REGISTER" "$INSTALL_DIR/$APP_NAME" || true
fi

cat <<'EOF'

インストール完了。

次の手順:
  1. システム設定 > キーボード > 入力ソース > 「+」
  2. 「日本語」カテゴリから「Kairo」を追加
  3. メニューバーの入力ソースから Kairo を選択

うまく出てこない場合は、一度ログアウト/再ログインしてから再試行してください。
EOF
