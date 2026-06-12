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
INSTALL_DIR="${KAIRO_IME_INSTALL_DIR:-$HOME/Library/Input Methods}"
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
mkdir -p "$BUILD_APP/Contents/Resources"
cp "$PKG_DIR/Resources/Info.plist" "$BUILD_APP/Contents/Info.plist"
cp "$BIN_PATH" "$BUILD_APP/Contents/MacOS/$EXECUTABLE"
# アイコンファイルを Resources にコピー
if [[ -f "$PKG_DIR/Resources/kairo.tiff" ]]; then
    cp "$PKG_DIR/Resources/kairo.tiff" "$BUILD_APP/Contents/Resources/kairo.tiff"
fi

echo "==> $INSTALL_DIR へインストール"
mkdir -p "$INSTALL_DIR"
rm -rf "$INSTALL_DIR/$APP_NAME"
cp -R "$BUILD_APP" "$INSTALL_DIR/$APP_NAME"

INSTALLED="$INSTALL_DIR/$APP_NAME"

# バンドル全体を ad-hoc 署名する。署名が無い/壊れていると、入力メソッドとして
# ロード・登録されない。
echo "==> ad-hoc 署名"
codesign --force --deep --sign - "$INSTALLED"

# LaunchServices と入力ソース DB へ登録。
echo "==> 入力ソースとして登録"
LSREGISTER="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
[[ -x "$LSREGISTER" ]] && "$LSREGISTER" -f "$INSTALLED" || true
"$PKG_DIR/Scripts/register.swift" "$INSTALLED" 2>/dev/null || true
# 一度起動して IMKServer に接続させる(登録の確定を助ける)。
open "$INSTALLED" || true

cat <<EOF

インストール完了: $INSTALLED

次の手順:
  1. システム設定 > キーボード > 入力ソース > 「編集...」または「+」
  2. 「日本語」カテゴリから「Kairo」を追加
  3. メニューバーの入力ソースから Kairo を選択

「Kairo」が一覧に出てこない場合:
  - 一度 **ログアウト → 再ログイン**(または再起動)してから再試行。
    入力ソースの一覧はログイン時にスキャンされるため、これが最も確実です。
  - 登録状態は次で確認できます:
      ./Scripts/check-registration.sh
EOF
