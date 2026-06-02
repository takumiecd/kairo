import Cocoa
import InputMethodKit

// InputMethodKit サーバを起動し、実行ループに入る。
// 接続名は Info.plist の InputMethodConnectionName と一致させる。

let connectionName =
    Bundle.main.infoDictionary?["InputMethodConnectionName"] as? String ?? "KairoConnection"
let bundleIdentifier = Bundle.main.bundleIdentifier ?? "com.kairo.inputmethod"

guard let server = IMKServer(name: connectionName, bundleIdentifier: bundleIdentifier) else {
    fatalError("Kairo: IMKServer の起動に失敗しました")
}

// server をアプリ生存期間中保持する。
_ = server

NSApplication.shared.run()
