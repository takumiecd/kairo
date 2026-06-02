// 同梱辞書(kairo-core の dict/*.tsv を Swift へ移植)。
// v1 は FFI を避けるため、辞書データをここに埋め込む。v2 で kairo-core を
// FFI して、この重複を解消する予定。
//
// 整備の原則は Rust 側と同じ: 小さく意図的に。エントリの追加は「何かを変換する」
// という判断であり、「迷ったら変換しない」と天秤にかける。

struct DictEntry {
    let output: String
    let priority: Int
}

struct KairoDictionary {
    private let convert: [String: DictEntry]
    private let protect: Set<String>
    private let typo: [String: String]

    /// 読みを引く。最高 priority の変換を返す。
    func lookup(_ reading: String) -> DictEntry? { convert[reading] }

    /// 保護対象(変換してはいけない)か。大文字小文字は無視。
    func isProtected(_ word: String) -> Bool { protect.contains(word.lowercased()) }

    /// 打ち間違いを正しいローマ字へ。未知なら nil。
    func correctTypo(_ word: String) -> String? { typo[word] }

    static func makeDefault() -> KairoDictionary {
        var convert: [String: DictEntry] = [:]
        func add(_ input: String, _ output: String, _ priority: Int) {
            if let existing = convert[input], existing.priority > priority { return }
            convert[input] = DictEntry(output: output, priority: priority)
        }

        // base: 文法・助詞・頻出フレーズ/動詞
        add("kono", "この", 100); add("sono", "その", 100); add("ano", "あの", 100)
        add("no", "の", 100); add("wo", "を", 100); add("ni", "に", 100)
        add("ga", "が", 100); add("wa", "は", 100); add("to", "と", 90); add("de", "で", 90)
        add("suru", "する", 90); add("site", "して", 70)
        add("naosite", "直して", 100); add("tukutte", "作って", 100); add("mite", "見て", 90)
        add("youni", "ように", 90); add("wakariyasuku", "分かりやすく", 100)

        // dev: 開発者語彙
        add("kansuu", "関数", 100); add("namae", "名前", 100); add("modoriti", "戻り値", 100)
        add("hikisuu", "引数", 100); add("nyuryoku", "入力", 100); add("syutsuryoku", "出力", 100)
        add("syori", "処理", 100); add("tuika", "追加", 100); add("sakujo", "削除", 100)
        add("syuusei", "修正", 100); add("bunkatu", "分割", 100); add("henkan", "変換", 100)
        add("puroguramu", "プログラム", 90)

        // protect: ルールベースで拾えない小文字のコード/開発語
        let protect: Set<String> = [
            "cache", "commit", "branch", "merge", "error", "test", "file", "line",
            "model", "agent", "token", "payload", "transition", "arctx",
            "null", "true", "false", "none",
        ]

        // typo: 打ち間違い → 正しいローマ字
        let typo: [String: String] = [
            "nmae": "namae", "nyuryok": "nyuryoku", "purogurm": "puroguramu",
            "kansu": "kansuu", "tuik": "tuika",
        ]

        return KairoDictionary(convert: convert, protect: protect, typo: typo)
    }
}
