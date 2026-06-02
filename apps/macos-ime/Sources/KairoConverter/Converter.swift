// Kairo 変換エンジン(Swift 版)。
// パイプライン: tokenizer → protector → typo → backend(辞書/かな) → scorer → join
// kairo-core(Rust)と同じ挙動・同じ golden ケースを通すように移植している。

/// 再結合のための分類。
private enum Piece {
    case protected(String)   // そのまま残す(コード/識別子/英語)
    case converted(String)   // 日本語へ変換済み
    case whitespace(String)  // 元の空白。両隣が converted のときだけ落とす
}

public struct Converter {
    private let dict: KairoDictionary

    public init() {
        dict = KairoDictionary.makeDefault()
    }

    /// ローマ字の1行を日本語プロンプトへ変換する。
    public func convert(_ input: String) -> String {
        let pieces = tokenize(input).map { token -> Piece in
            token.isWhitespace ? .whitespace(token.text) : convertWord(token.text)
        }
        return join(pieces)
    }

    // MARK: - パイプライン

    private func convertWord(_ word: String) -> Piece {
        // protector: コードらしい token は変換しない。
        if isProtected(word) {
            return .protected(word)
        }
        // typo 補正 → backend(辞書ヒット、無ければローマ字→かな) → scorer。
        let reading = dict.correctTypo(word) ?? word
        if let entry = dict.lookup(reading) {
            return .converted(entry.output)
        }
        return .converted(RomajiNormalizer.toKana(reading))
    }

    private func isProtected(_ word: String) -> Bool {
        if dict.isProtected(word) { return true }
        if word.contains(where: { $0.isUppercase }) { return true }   // CamelCase 等
        if word.contains("_") { return true }                          // snake_case
        if word.contains("/") { return true }                          // パス
        if word.contains(where: { $0.isNumber }) { return true }       // version2 等
        if hasExtension(word) { return true }                          // package.json
        return false
    }

    private func hasExtension(_ word: String) -> Bool {
        guard let dot = word.lastIndex(of: ".") else { return false }
        guard dot > word.startIndex else { return false }
        let ext = word[word.index(after: dot)...]
        return !ext.isEmpty && ext.allSatisfy { $0.isLetter || $0.isNumber }
    }

    // MARK: - tokenizer

    private struct Token {
        let text: String
        let isWhitespace: Bool
    }

    /// 空白と非空白の「最大連続」に分割する。コード span を壊さない。
    private func tokenize(_ input: String) -> [Token] {
        var tokens: [Token] = []
        var current = ""
        var currentIsWS: Bool? = nil

        for ch in input {
            let ws = ch.isWhitespace
            if currentIsWS == nil {
                currentIsWS = ws
            }
            if ws == currentIsWS {
                current.append(ch)
            } else {
                tokens.append(Token(text: current, isWhitespace: currentIsWS!))
                current = String(ch)
                currentIsWS = ws
            }
        }
        if let isWS = currentIsWS, !current.isEmpty {
            tokens.append(Token(text: current, isWhitespace: isWS))
        }
        return tokens
    }

    // MARK: - join

    /// 空白は、直前と直後の非空白がどちらも converted のときだけ落とす。
    /// 保護されたコード/英語に接する空白は残す。
    private func join(_ pieces: [Piece]) -> String {
        var out = ""
        for (i, piece) in pieces.enumerated() {
            switch piece {
            case .protected(let t), .converted(let t):
                out += t
            case .whitespace(let ws):
                if isConverted(neighbor(pieces, before: i)) && isConverted(neighbor(pieces, after: i)) {
                    // 落とす
                } else {
                    out += ws
                }
            }
        }
        return out
    }

    private func neighbor(_ pieces: [Piece], before i: Int) -> Piece? {
        var j = i - 1
        while j >= 0 {
            if case .whitespace = pieces[j] { j -= 1; continue }
            return pieces[j]
        }
        return nil
    }

    private func neighbor(_ pieces: [Piece], after i: Int) -> Piece? {
        var j = i + 1
        while j < pieces.count {
            if case .whitespace = pieces[j] { j += 1; continue }
            return pieces[j]
        }
        return nil
    }

    private func isConverted(_ piece: Piece?) -> Bool {
        if case .converted = piece { return true }
        return false
    }
}
