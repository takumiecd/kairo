#!/usr/bin/env bash
# Rust の kairo-ffi(C ABI)を release ビルドし、生成物を Swift パッケージへ
# 配置する:
#   - libkairo_ffi.a  → Sources/CKairoCore/lib/
#   - kairo.h         → Sources/CKairoCore/include/(常に最新へ同期)
#
# swift build / swift test の前に一度実行すること。

set -euo pipefail

PKG_DIR="$(cd "$(dirname "$0")/.." && pwd)"
REPO_ROOT="$(cd "$PKG_DIR/../.." && pwd)"

echo "==> kairo-ffi を release ビルド"
cargo build --release -p kairo-ffi --manifest-path "$REPO_ROOT/Cargo.toml"

LIB_SRC="$REPO_ROOT/target/release/libkairo_ffi.a"
HEADER_SRC="$REPO_ROOT/crates/kairo-ffi/include/kairo.h"

if [[ ! -f "$LIB_SRC" ]]; then
    echo "エラー: 静的ライブラリが見つかりません: $LIB_SRC" >&2
    exit 1
fi

mkdir -p "$PKG_DIR/Sources/CKairoCore/lib"
cp "$LIB_SRC" "$PKG_DIR/Sources/CKairoCore/lib/libkairo_ffi.a"
cp "$HEADER_SRC" "$PKG_DIR/Sources/CKairoCore/include/kairo.h"

echo "==> 配置完了:"
echo "    $PKG_DIR/Sources/CKairoCore/lib/libkairo_ffi.a"
echo "    $PKG_DIR/Sources/CKairoCore/include/kairo.h"
