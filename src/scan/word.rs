use sparql_ast::Span;

use super::Cursor;

/// A run of ASCII letters that may be a keyword.
#[derive(Clone, Copy)]
pub(crate) struct Word<'a> {
    text: &'a str,
    span: Span,
}

impl Word<'_> {
    /// Keywords are matched without regard to case.
    pub(crate) fn is(&self, keyword: &str) -> bool {
        self.text.eq_ignore_ascii_case(keyword)
    }

    pub(crate) const fn span(&self) -> Span {
        self.span
    }
}

impl<'a> Cursor<'a> {
    /// Reads a keyword candidate. Returns `None`, without moving, when no
    /// letter is next or when the letters are part of a longer name such as
    /// `ask:x` or `SELECTED`.
    pub(crate) fn word(&mut self) -> Option<Word<'a>> {
        let rest = self.rest();
        let length = rest
            .find(|character: char| !character.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        if length == 0 {
            return None;
        }
        let tail = &rest[length..];
        let joined = tail
            .chars()
            .next()
            .is_some_and(|next| next == '_' || next.is_alphanumeric());
        let prefixed = tail
            .chars()
            .find(|&next| !(next.is_alphanumeric() || matches!(next, '_' | '-' | '.')))
            == Some(':');
        if joined || prefixed {
            return None;
        }
        let start = self.offset();
        for _ in 0..length {
            self.bump();
        }
        Some(Word {
            text: &rest[..length],
            span: self.span_from(start),
        })
    }
}
