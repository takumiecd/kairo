//! Romaji -> hiragana normalization (the fallback when a token isn't in the
//! dictionary).
//!
//! Supports kunrei-style (`si`/`ti`/`tu`) and Hepburn-style (`shi`/`chi`/`tsu`)
//! spellings, since developers mix them freely. Longest-match first (3, then 2,
//! then 1 chars), with sokuon (doubled consonant -> っ) and standalone `n` -> ん.
//!
//! This table is deliberately pragmatic, not exhaustive: it only needs to give a
//! sane reading for tokens the dictionary doesn't cover. The dictionary backend
//! is always preferred when it has an entry.

/// Convert a romaji string to hiragana. Unknown characters pass through.
pub fn to_kana(romaji: &str) -> String {
    let chars: Vec<char> = romaji.to_ascii_lowercase().chars().collect();
    let mut out = String::new();
    let mut i = 0;

    while i < chars.len() {
        // Sokuon: a doubled (non-n) consonant before a vowel-led syllable.
        if i + 1 < chars.len() && chars[i] == chars[i + 1] && is_consonant(chars[i]) {
            out.push('っ');
            i += 1;
            continue;
        }

        // Longest-match against the syllable table.
        let mut matched = false;
        for len in (1..=3).rev() {
            if i + len > chars.len() {
                continue;
            }
            let chunk: String = chars[i..i + len].iter().collect();
            if let Some(kana) = syllable(&chunk) {
                out.push_str(kana);
                i += len;
                matched = true;
                break;
            }
        }
        if matched {
            continue;
        }

        // Standalone `n` -> ん (only when not the start of a na-row syllable,
        // which the table above already handled).
        if chars[i] == 'n' {
            out.push('ん');
            i += 1;
            continue;
        }

        out.push(chars[i]);
        i += 1;
    }

    out
}

fn is_consonant(c: char) -> bool {
    c.is_ascii_alphabetic() && !matches!(c, 'a' | 'i' | 'u' | 'e' | 'o' | 'n')
}

fn syllable(s: &str) -> Option<&'static str> {
    let kana = match s {
        // vowels
        "a" => "あ", "i" => "い", "u" => "う", "e" => "え", "o" => "お",
        // k
        "ka" => "か", "ki" => "き", "ku" => "く", "ke" => "け", "ko" => "こ",
        "kya" => "きゃ", "kyu" => "きゅ", "kyo" => "きょ",
        // g
        "ga" => "が", "gi" => "ぎ", "gu" => "ぐ", "ge" => "げ", "go" => "ご",
        "gya" => "ぎゃ", "gyu" => "ぎゅ", "gyo" => "ぎょ",
        // s
        "sa" => "さ", "si" => "し", "shi" => "し", "su" => "す", "se" => "せ", "so" => "そ",
        "sya" => "しゃ", "sha" => "しゃ", "syu" => "しゅ", "shu" => "しゅ",
        "syo" => "しょ", "sho" => "しょ",
        // z
        "za" => "ざ", "zi" => "じ", "ji" => "じ", "zu" => "ず", "ze" => "ぜ", "zo" => "ぞ",
        "zya" => "じゃ", "ja" => "じゃ", "zyu" => "じゅ", "ju" => "じゅ",
        "zyo" => "じょ", "jo" => "じょ",
        // t
        "ta" => "た", "ti" => "ち", "chi" => "ち", "tu" => "つ", "tsu" => "つ",
        "te" => "て", "to" => "と",
        "tya" => "ちゃ", "cha" => "ちゃ", "tyu" => "ちゅ", "chu" => "ちゅ",
        "tyo" => "ちょ", "cho" => "ちょ",
        // d
        "da" => "だ", "di" => "ぢ", "du" => "づ", "de" => "で", "do" => "ど",
        // n
        "na" => "な", "ni" => "に", "nu" => "ぬ", "ne" => "ね", "no" => "の",
        "nya" => "にゃ", "nyu" => "にゅ", "nyo" => "にょ", "nn" => "ん",
        // h
        "ha" => "は", "hi" => "ひ", "hu" => "ふ", "fu" => "ふ", "he" => "へ", "ho" => "ほ",
        "hya" => "ひゃ", "hyu" => "ひゅ", "hyo" => "ひょ",
        // b
        "ba" => "ば", "bi" => "び", "bu" => "ぶ", "be" => "べ", "bo" => "ぼ",
        "bya" => "びゃ", "byu" => "びゅ", "byo" => "びょ",
        // p
        "pa" => "ぱ", "pi" => "ぴ", "pu" => "ぷ", "pe" => "ぺ", "po" => "ぽ",
        "pya" => "ぴゃ", "pyu" => "ぴゅ", "pyo" => "ぴょ",
        // m
        "ma" => "ま", "mi" => "み", "mu" => "む", "me" => "め", "mo" => "も",
        "mya" => "みゃ", "myu" => "みゅ", "myo" => "みょ",
        // y
        "ya" => "や", "yu" => "ゆ", "yo" => "よ",
        // r
        "ra" => "ら", "ri" => "り", "ru" => "る", "re" => "れ", "ro" => "ろ",
        "rya" => "りゃ", "ryu" => "りゅ", "ryo" => "りょ",
        // w
        "wa" => "わ", "wo" => "を",
        _ => return None,
    };
    Some(kana)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_kunrei_and_hepburn() {
        assert_eq!(to_kana("si"), "し");
        assert_eq!(to_kana("shi"), "し");
        assert_eq!(to_kana("tu"), "つ");
        assert_eq!(to_kana("tsu"), "つ");
    }

    #[test]
    fn handles_words() {
        assert_eq!(to_kana("kansuu"), "かんすう");
        assert_eq!(to_kana("nyuryoku"), "にゅりょく");
    }

    #[test]
    fn handles_sokuon() {
        assert_eq!(to_kana("matte"), "まって");
    }
}
