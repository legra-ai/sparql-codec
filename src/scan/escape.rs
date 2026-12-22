use super::Cursor;
use crate::{
    HeadError,
    HeadErrorKind,
};

impl Cursor<'_> {
    /// Decodes the rest of a `UCHAR` whose `\` started at `start`: `uXXXX` or
    /// `UXXXXXXXX`. Surrogates are not code points that may be written.
    pub(crate) fn numeric_escape(&mut self, start: usize) -> Result<char, HeadError> {
        let digits = match self.bump() {
            Some('u') => 4,
            Some('U') => 8,
            _ => return Err(self.error_from(start, HeadErrorKind::InvalidEscape)),
        };
        let mut code = 0_u32;
        for _ in 0..digits {
            let Some(digit) = self.peek().and_then(|next| next.to_digit(16)) else {
                return Err(self.error_from(start, HeadErrorKind::InvalidEscape));
            };
            self.bump();
            code = code * 16 + digit;
        }
        char::from_u32(code).ok_or_else(|| self.error_from(start, HeadErrorKind::InvalidEscape))
    }
}
