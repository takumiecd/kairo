// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "KairoIME",
    platforms: [.macOS(.v13)],
    products: [
        // 変換エンジンの Swift ラッパー。中身は FFI 経由で Rust の kairo-core を呼ぶ。
        .library(name: "KairoConverter", targets: ["KairoConverter"]),
        // IME 本体(InputMethodKit)。
        .executable(name: "KairoIME", targets: ["KairoIME"]),
    ],
    targets: [
        // C ABI(kairo.h)を Swift へ公開し、libkairo_ffi.a を静的リンクする。
        // ライブラリは Scripts/build-core.sh が Sources/CKairoCore/lib/ に配置する。
        .target(
            name: "CKairoCore",
            linkerSettings: [
                .unsafeFlags(["-LSources/CKairoCore/lib", "-lkairo_ffi"])
            ]
        ),
        .target(name: "KairoConverter", dependencies: ["CKairoCore"]),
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
