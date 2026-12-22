use sparql_ast::IriReference;

use super::Cursor;
use crate::{
    HeadError,
    HeadErrorKind,
};

impl Cursor<'_> {
    /// Reads an `IRIREF`, decoding its numeric escapes.
    pub(crate) fn iri_reference(&mut self) -> Result<IriReference, HeadError> {
        let start = self.offset();
        if !self.eat('<') {
            return Err(self.error_here(HeadErrorKind::ExpectedIri));
        }
        let mut value = String::new();
        loop {
            let here = self.offset();
            match self.peek() {
                Some('>') => break,
                Some('\\') => {
                    self.bump();
                    value.push(self.numeric_escape(here)?);
                }
                Some(character)
                    if character > ' '
                        && !matches!(character, '<' | '"' | '{' | '}' | '|' | '^' | '`') =>
                {
                    self.bump();
                    value.push(character);
                }
                _ => return Err(self.error_from(start, HeadErrorKind::UnterminatedIri)),
            }
        }
        self.bump();
        IriReference::try_new(value)
            .map_err(|error| self.error_from(start, HeadErrorKind::InvalidIri(error)))
    }
}
