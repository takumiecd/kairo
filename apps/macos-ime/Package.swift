// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "KairoIME",
    platforms: [.macOS(.v13)],
    products: [
        // 変換エンジン(純 Swift・テスト可能)。v1 は kairo-core を FFI せず、
        // 同じ挙動を Swift に移植して仮置きする(v2 で FFI に置き換え予定)。
        .library(name: "KairoConverter", targets: ["KairoConverter"]),
        // IME 本体(InputMethodKit)。
        .executable(name: "KairoIME", targets: ["KairoIME"]),
    ],
    targets: [
        .target(name: "KairoConverter"),
        .executableTarget(
            name: "KairoIME",
            dependencies: ["KairoConverter"]
        ),
        .testTarget(
            name: "KairoConverterTests",
            dependencies: ["KairoConverter"]
        ),
    ]
)
