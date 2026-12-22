use std::fmt;

use sparql_ast::{
    Span,
    SyntaxNameError,
};

/// Why the head of a statement could not be read.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum HeadErrorKind {
    /// Something other than a declaration or a statement keyword stands where
    /// one is required.
    #[error("expected a declaration or a statement keyword")]
    ExpectedStatement,
    /// `INSERT` is not followed by `DATA` or `{`.
    #[error("expected DATA or '{{' after INSERT")]
    ExpectedInsertForm,
    /// `DELETE` is not followed by `DATA`, `WHERE` or `{`.
    #[error("expected DATA, WHERE or '{{' after DELETE")]
    ExpectedDeleteForm,
    /// `BASE` or `PREFIX` lacks its `<...>`.
    #[error("expected an IRI between '<' and '>'")]
    ExpectedIri,
    /// The text ends, or a forbidden character appears, before the `>`.
    #[error("the IRI is not closed by '>'")]
    UnterminatedIri,
    /// The IRI is not a valid IRI reference.
    #[error("invalid IRI: {0}")]
    InvalidIri(SyntaxNameError),
    /// The IRI of a `BASE` declaration has no scheme.
    #[error("the BASE IRI must be absolute")]
    RelativeBase,
    /// `PREFIX` is not followed by a name ending in `:`.
    #[error("expected a prefix ending in ':'")]
    ExpectedPrefix,
    /// The prefix is not a valid prefix.
    #[error("invalid prefix: {0}")]
    InvalidPrefix(SyntaxNameError),
    /// The prologue declares a prefix a second time.
    #[error("the prefix is declared twice")]
    DuplicatePrefix,
    /// `VERSION` is not followed by a string in single or double quotes.
    /// Triple-quoted strings are not allowed here.
    #[error("expected a version label in single or double quotes")]
    ExpectedVersionLabel,
    /// The text or the line ends before the closing quote.
    #[error("the string is not closed")]
    UnterminatedString,
    /// A `\` does not start an escape that is allowed here, or the escape
    /// names a surrogate or a number beyond U+10FFFF.
    #[error("invalid escape sequence")]
    InvalidEscape,
}

/// An error with the place it was found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadError {
    kind: HeadErrorKind,
    span: Span,
}

/// A one-based line and column. Columns count characters.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LineColumn {
    line: usize,
    column: usize,
}

impl HeadError {
    pub(crate) const fn new(kind: HeadErrorKind, span: Span) -> Self {
        Self { kind, span }
    }

    /// What went wrong.
    #[must_use]
    pub const fn kind(&self) -> HeadErrorKind {
        self.kind
    }

    /// The bytes of the source the error is about. It is empty when the text
    /// ended too early.
    #[must_use]
    pub const fn span(&self) -> Span {
        self.span
    }

    /// The line and column where the span starts, given the text that was
    /// read. Lines end with LF, CR or CR LF.
    #[must_use]
    pub fn position(&self, source: &str) -> LineColumn {
        let mut position = LineColumn { line: 1, column: 1 };
        let mut characters = source
            .char_indices()
            .take_while(|&(offset, _)| offset < self.span.start())
            .map(|(_, character)| character)
            .peekable();
        while let Some(character) = characters.next() {
            let ends_line = match character {
                '\n' => true,
                '\r' => characters.peek() != Some(&'\n'),
                _ => false,
            };
            if ends_line {
                position.line += 1;
                position.column = 1;
            } else {
                position.column += 1;
            }
        }
        position
    }
}

impl fmt::Display for HeadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} at byte {}", self.kind, self.span.start())
    }
}

impl std::error::Error for HeadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.kind {
            HeadErrorKind::InvalidIri(error) | HeadErrorKind::InvalidPrefix(error) => Some(error),
            _ => None,
        }
    }
}

impl LineColumn {
    /// The line, starting at 1.
    #[must_use]
    pub const fn line(self) -> usize {
        self.line
    }

    /// The column, starting at 1.
    #[must_use]
    pub const fn column(self) -> usize {
        self.column
    }
}

impl fmt::Display for LineColumn {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "line {}, column {}", self.line, self.column)
    }
}
