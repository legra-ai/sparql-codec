use sparql_ast::Span;

use crate::{
    HeadError,
    HeadErrorKind,
};

/// A position in the source text.
pub(crate) struct Cursor<'a> {
    source: &'a str,
    offset: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) const fn new(source: &'a str) -> Self {
        Self { source, offset: 0 }
    }

    pub(crate) const fn offset(&self) -> usize {
        self.offset
    }

    pub(crate) fn rest(&self) -> &'a str {
        &self.source[self.offset..]
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub(crate) fn bump(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.offset += character.len_utf8();
        Some(character)
    }

    /// Moves past `expected` if it is next.
    pub(crate) fn eat(&mut self, expected: char) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.offset += expected.len_utf8();
        }
        found
    }

    /// Moves past white space and comments.
    pub(crate) fn skip_trivia(&mut self) {
        while let Some(character) = self.peek() {
            match character {
                ' ' | '\t' | '\r' | '\n' => {
                    self.bump();
                }
                '#' => while self.bump().is_some_and(|next| next != '\r' && next != '\n') {},
                _ => break,
            }
        }
    }

    /// The span from `start` to the current position.
    pub(crate) fn span_from(&self, start: usize) -> Span {
        Span::empty_at(start).cover(Span::empty_at(self.offset))
    }

    /// An error covering `start` to the current position.
    pub(crate) fn error_from(&self, start: usize, kind: HeadErrorKind) -> HeadError {
        HeadError::new(kind, self.span_from(start))
    }

    /// An error about the next character, or about the end of the text.
    pub(crate) fn error_here(&self, kind: HeadErrorKind) -> HeadError {
        let length = self.peek().map_or(0, char::len_utf8);
        let span = Span::empty_at(self.offset).cover(Span::empty_at(self.offset + length));
        HeadError::new(kind, span)
    }
}
