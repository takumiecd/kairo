#!/usr/bin/env bash
# Kairo が入力ソース DB(TIS)に登録されているか確認する。
# 「FOUND」が出れば、システム設定の入力ソース「+」一覧に Kairo が現れるはず。

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
TMP_SWIFT="$(mktemp -t kairo_tis_check).swift"
cat > "$TMP_SWIFT" <<'SWIFT'
import Carbon
let list = TISCreateInputSourceList(nil, true).takeRetainedValue() as NSArray
var found = false
for case let src as TISInputSource in list {
    if let ptr = TISGetInputSourceProperty(src, kTISPropertyInputSourceID) {
        let id = Unmanaged<CFString>.fromOpaque(ptr).takeUnretainedValue() as String
        if id.lowercased().contains("kairo") { print("FOUND: \(id)"); found = true }
    }
}
if !found {
    print("NOT REGISTERED — まだ TIS に登録されていません。")
    print("ログアウト→再ログイン(または再起動)してから再度確認してください。")
}
SWIFT

swift "$TMP_SWIFT"
rm -f "$TMP_SWIFT"
