//! Token types produced by the tokenizer and threaded through the pipeline.

/// A lexical token: either a run of non-whitespace (`Word`) or whitespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub kind: TokenKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// A maximal run of non-whitespace characters (a word, identifier, path, ...).
    Word,
    /// A maximal run of whitespace characters, preserved verbatim.
    Whitespace,
}

/// Classification of a word after the protector/converter have run.
/// Drives the spacing rule in [`crate::join`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Kept verbatim (code, identifier, English word).
    Protected(String),
    /// Converted to Japanese.
    Converted(String),
    /// Original whitespace; may be dropped when both neighbors are `Converted`.
    Whitespace(String),
}
