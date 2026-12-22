//! The tokens a statement head is made of. Every scanner is a loop over the
//! input; nothing recurses.

mod cursor;
mod escape;
mod iri;
mod string;
mod word;

pub(crate) use cursor::Cursor;
pub(crate) use word::Word;
