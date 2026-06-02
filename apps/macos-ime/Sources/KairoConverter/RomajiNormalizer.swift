// ローマ字 → ひらがな の正規化(辞書に無い読みのフォールバック)。
// kairo-core の romaji.rs を Swift へ移植したもの。訓令式(si/ti/tu)と
// ヘボン式(shi/chi/tsu)の両方、促音(子音重ね→っ)、単独 n→ん に対応。
// 網羅的ではなく実用本位。辞書にエントリがあれば常にそちらを優先する。

enum RomajiNormalizer {
    static func toKana(_ romaji: String) -> String {
        let chars = Array(romaji.lowercased())
        var out = ""
        var i = 0

        while i < chars.count {
            // 促音: 母音/n 以外の子音が重なったら っ。
            if i + 1 < chars.count, chars[i] == chars[i + 1], isConsonant(chars[i]) {
                out.append("っ")
                i += 1
                continue
            }

            // 最長一致(3 → 2 → 1 文字)。
            var matched = false
            var len = 3
            while len >= 1 {
                if i + len <= chars.count {
                    let chunk = String(chars[i..<i + len])
                    if let kana = syllable(chunk) {
                        out += kana
                        i += len
                        matched = true
                        break
                    }
                }
                len -= 1
            }
            if matched { continue }

            // 単独の n → ん。
            if chars[i] == "n" {
                out.append("ん")
                i += 1
                continue
            }

            out.append(chars[i])
            i += 1
        }

        return out
    }

    private static func isConsonant(_ c: Character) -> Bool {
        c.isLetter && !"aiueon".contains(c)
    }

    private static func syllable(_ s: String) -> String? {
        table[s]
    }

    private static let table: [String: String] = [
        // 母音
        "a": "あ", "i": "い", "u": "う", "e": "え", "o": "お",
        // k
        "ka": "か", "ki": "き", "ku": "く", "ke": "け", "ko": "こ",
        "kya": "きゃ", "kyu": "きゅ", "kyo": "きょ",
        // g
        "ga": "が", "gi": "ぎ", "gu": "ぐ", "ge": "げ", "go": "ご",
        "gya": "ぎゃ", "gyu": "ぎゅ", "gyo": "ぎょ",
        // s
        "sa": "さ", "si": "し", "shi": "し", "su": "す", "se": "せ", "so": "そ",
        "sya": "しゃ", "sha": "しゃ", "syu": "しゅ", "shu": "しゅ",
        "syo": "しょ", "sho": "しょ",
        // z
        "za": "ざ", "zi": "じ", "ji": "じ", "zu": "ず", "ze": "ぜ", "zo": "ぞ",
        "zya": "じゃ", "ja": "じゃ", "zyu": "じゅ", "ju": "じゅ",
        "zyo": "じょ", "jo": "じょ",
        // t
        "ta": "た", "ti": "ち", "chi": "ち", "tu": "つ", "tsu": "つ",
        "te": "て", "to": "と",
        "tya": "ちゃ", "cha": "ちゃ", "tyu": "ちゅ", "chu": "ちゅ",
        "tyo": "ちょ", "cho": "ちょ",
        // d
        "da": "だ", "di": "ぢ", "du": "づ", "de": "で", "do": "ど",
        // n
        "na": "な", "ni": "に", "nu": "ぬ", "ne": "ね", "no": "の",
        "nya": "にゃ", "nyu": "にゅ", "nyo": "にょ", "nn": "ん",
        // h
        "ha": "は", "hi": "ひ", "hu": "ふ", "fu": "ふ", "he": "へ", "ho": "ほ",
        "hya": "ひゃ", "hyu": "ひゅ", "hyo": "ひょ",
        // b
        "ba": "ば", "bi": "び", "bu": "ぶ", "be": "べ", "bo": "ぼ",
        "bya": "びゃ", "byu": "びゅ", "byo": "びょ",
        // p
        "pa": "ぱ", "pi": "ぴ", "pu": "ぷ", "pe": "ぺ", "po": "ぽ",
        "pya": "ぴゃ", "pyu": "ぴゅ", "pyo": "ぴょ",
        // m
        "ma": "ま", "mi": "み", "mu": "む", "me": "め", "mo": "も",
        "mya": "みゃ", "myu": "みゅ", "myo": "みょ",
        // y
        "ya": "や", "yu": "ゆ", "yo": "よ",
        // r
        "ra": "ら", "ri": "り", "ru": "る", "re": "れ", "ro": "ろ",
        "rya": "りゃ", "ryu": "りゅ", "ryo": "りょ",
        // w
        "wa": "わ", "wo": "を",
    ]
}
