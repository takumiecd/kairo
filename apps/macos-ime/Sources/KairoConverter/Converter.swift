// Kairo 変換エンジンの Swift ラッパー。
//
// v2 以降、変換ロジックは Rust の kairo-core 一本。ここは FFI(C ABI, kairo.h)
// 経由で呼ぶだけの薄い層で、Swift 側にロジックの重複はない。
// ライブラリのビルド/配置は Scripts/build-core.sh を参照。

import CKairoCore

/// Rust の kairo-core を呼び出す変換器。
public struct Converter {
    // 不透明ハンドルの寿命を ARC で管理する(struct のコピーは共有)。
    private let handle: Handle

    public init() {
        handle = Handle()
    }

    /// ローマ字の1行を日本語プロンプトへ変換する。
    public func convert(_ input: String, leftContext: String = "") -> String {
        guard let out = kairo_convert(handle.pointer, input, leftContext) else { return "" }
        defer { kairo_string_free(out) }
        return String(cString: out)
    }

    /// ローマ字の1行を日本語プロンプト候補へ変換する。
    public func candidates(_ input: String, leftContext: String = "", isExplicit: Bool = false, limit: Int = 5) -> [String] {
        guard let out = kairo_convert_candidates(handle.pointer, input, leftContext, isExplicit, UInt(limit)) else {
            return []
        }
        defer { kairo_string_free(out) }
        return String(cString: out)
            .split(separator: "\n", omittingEmptySubsequences: true)
            .map(String.init)
    }
}

/// kairo_converter_new/free の所有権を持つ参照型。
private final class Handle {
    let pointer: UnsafeMutableRawPointer

    init() {
        guard let ptr = kairo_converter_new() else {
            fatalError("Kairo: kairo_converter_new() が NULL を返しました")
        }
        pointer = ptr
    }

    deinit {
        kairo_converter_free(pointer)
    }
}
