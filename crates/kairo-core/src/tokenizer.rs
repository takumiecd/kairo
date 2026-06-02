//! Splits the input into words and whitespace, preserving everything.
//!
//! A token is a *maximal run* of either whitespace or non-whitespace. This keeps
//! code-like spans intact (`src/main.rs`, `getUserData`, `package.json`) so the
//! protector can later inspect them as single units.

use crate::token::{Token, TokenKind};

pub fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&first) = chars.peek() {
        let is_ws = first.is_whitespace();
        let mut text = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() == is_ws {
                text.push(c);
                chars.next();
            } else {
                break;
            }
        }
        tokens.push(Token {
            text,
            kind: if is_ws { TokenKind::Whitespace } else { TokenKind::Word },
        });
    }

    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_words_and_spaces() {
        let t = tokenize("kono kansuu");
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].text, "kono");
        assert_eq!(t[1].kind, TokenKind::Whitespace);
        assert_eq!(t[2].text, "kansuu");
    }

    #[test]
    fn keeps_code_spans_intact() {
        let t = tokenize("src/main.rs no error");
        assert_eq!(t[0].text, "src/main.rs");
    }

    #[test]
    fn preserves_multiple_spaces() {
        let t = tokenize("a  b");
        assert_eq!(t[1].text, "  ");
    }
}
