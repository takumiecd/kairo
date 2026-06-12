import XCTest
@testable import KairoConverter

final class ConverterTests: XCTestCase {
    let kairo = Converter()

    /// spec ch.23 の成功条件。Rust 側 tests/conversion_cases.tsv と一致させる。
    func testSpecGoldenCases() {
        let cases: [(String, String)] = [
            ("kono kansuu wo naosite", "この関数を直して"),
            ("kono kansuu no nmae wo wakariyasuku site", "この関数の名前を分かりやすくして"),
            ("getUserData no modoriti wo cache suru youni site",
             "getUserData の戻り値を cache するようにして"),
            ("src/main.rs no error wo naosite", "src/main.rs の error を直して"),
            ("arctx no transition ni payload wo tuika site",
             "arctx の transition に payload を追加して"),
        ]
        for (input, expected) in cases {
            XCTAssertEqual(kairo.convert(input), expected, "input: \(input)")
        }
    }

    func testTypoAbsorption() {
        XCTAssertEqual(kairo.convert("nmae"), "名前")
        XCTAssertEqual(kairo.convert("kono kansuu no nmae"), "この関数の名前")
    }

    /// コードらしい token は必ずそのまま残る。
    func testCodeProtection() {
        let cases: [(String, String)] = [
            ("getUserData wo yobu", "getUserData"),
            ("snake_case wo tukutte", "snake_case"),
            ("package.json wo mite", "package.json"),
            ("README wo mite", "README"),
            ("cache wo tuika site", "cache"),
            ("version2 wo mite", "version2"),
        ]
        for (input, mustKeep) in cases {
            XCTAssertTrue(kairo.convert(input).contains(mustKeep),
                          "\(mustKeep) missing from \(kairo.convert(input))")
        }
    }

    func testEmpty() {
        XCTAssertEqual(kairo.convert(""), "")
    }

    func testRomajiFallback() {
        // 辞書に無い読みはかなになる(ラテン文字のまま残さない)。
        XCTAssertEqual(kairo.convert("neko"), "ねこ")
    }

    func testCandidatesIncludeTopChoice() {
        XCTAssertTrue(kairo.candidates("kono kansuu", limit: 5).contains("この関数"))
    }
}
