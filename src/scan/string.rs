use sparql_ast::VersionLabel;

use super::Cursor;
use crate::{
    HeadError,
    HeadErrorKind,
};

impl Cursor<'_> {
    /// Reads the `STRING_LITERAL1` or `STRING_LITERAL2` of a `VERSION`
    /// declaration.
    pub(crate) fn version_label(&mut self) -> Result<VersionLabel, HeadError> {
        let start = self.offset();
        let Some(quote @ ('"' | '\'')) = self.peek() else {
            return Err(self.error_here(HeadErrorKind::ExpectedVersionLabel));
        };
        let long = if quote == '"' { "\"\"\"" } else { "'''" };
        if self.rest().starts_with(long) {
            return Err(self.error_here(HeadErrorKind::ExpectedVersionLabel));
        }
        self.bump();
        let mut value = String::new();
        loop {
            let here = self.offset();
            match self.peek() {
                None | Some('\r' | '\n') => {
                    return Err(self.error_from(start, HeadErrorKind::UnterminatedString));
                }
                Some('\\') => {
                    self.bump();
                    value.push(self.string_escape(here)?);
                }
                Some(character) => {
                    self.bump();
                    if character == quote {
                        return Ok(VersionLabel::new(value));
                    }
                    value.push(character);
                }
            }
        }
    }

    /// Decodes an `ECHAR` or `UCHAR` whose `\` started at `start`.
    fn string_escape(&mut self, start: usize) -> Result<char, HeadError> {
        let decoded = match self.peek() {
            Some('t') => '\t',
            Some('b') => '\u{0008}',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('f') => '\u{000C}',
            Some(same @ ('\\' | '"' | '\'')) => same,
            _ => return self.numeric_escape(start),
        };
        self.bump();
        Ok(decoded)
    }
}
