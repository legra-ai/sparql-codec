use std::collections::HashSet;

use sparql_ast::{
    Declaration,
    PrefixName,
    Prologue,
    QueryForm,
    Span,
    StatementHead,
    UpdateOperationKind,
};

use crate::scan::{
    Cursor,
    Word,
};
use crate::{
    HeadError,
    HeadErrorKind,
};

/// Reads the prologue and the deciding keywords of a SPARQL 1.2 statement.
///
/// The text after those keywords is not looked at, so a successful read does
/// not mean the statement is well formed.
///
/// ```
/// use sparql_codec::HeadReader;
/// use sparql_codec::sparql_ast::{
///     StatementKind,
///     UpdateOperationKind,
/// };
///
/// let text = "PREFIX ex: <http://example.org/> INSERT DATA { ex:a ex:b ex:c }";
/// let head = HeadReader::new(text).read()?;
/// assert_eq!(
///     head.kind(),
///     StatementKind::Update(UpdateOperationKind::InsertData)
/// );
/// # Ok::<(), sparql_codec::HeadError>(())
/// ```
pub struct HeadReader<'a> {
    cursor: Cursor<'a>,
    declarations: Vec<Declaration>,
    prefixes: HashSet<PrefixName>,
}

/// The keywords that each decide a kind on their own.
const SINGLE_KEYWORD_OPERATIONS: [(&str, UpdateOperationKind); 8] = [
    ("LOAD", UpdateOperationKind::Load),
    ("CLEAR", UpdateOperationKind::Clear),
    ("DROP", UpdateOperationKind::Drop),
    ("ADD", UpdateOperationKind::Add),
    ("MOVE", UpdateOperationKind::Move),
    ("COPY", UpdateOperationKind::Copy),
    ("CREATE", UpdateOperationKind::Create),
    ("WITH", UpdateOperationKind::Modify),
];

impl<'a> HeadReader<'a> {
    /// A reader over the whole text of a statement.
    ///
    /// Time and memory grow linearly with the text, so limit its size before
    /// reading input you do not trust.
    #[must_use]
    pub fn new(source: &'a str) -> Self {
        Self {
            cursor: Cursor::new(source),
            declarations: Vec::new(),
            prefixes: HashSet::new(),
        }
    }

    /// Reads the head.
    ///
    /// # Errors
    ///
    /// Returns [`HeadError`] when a declaration is malformed or no statement
    /// keyword follows the prologue.
    pub fn read(mut self) -> Result<StatementHead, HeadError> {
        loop {
            self.cursor.skip_trivia();
            if self.cursor.peek().is_none() {
                return Ok(StatementHead::empty_update(Prologue::new(
                    self.declarations,
                )));
            }
            let start = self.cursor.offset();
            let Some(word) = self.cursor.word() else {
                return Err(self.cursor.error_here(HeadErrorKind::ExpectedStatement));
            };
            if word.is("BASE") {
                self.base(start)?;
            } else if word.is("PREFIX") {
                self.prefix(start)?;
            } else if word.is("VERSION") {
                self.version(start)?;
            } else {
                return self.statement(word);
            }
        }
    }

    fn base(&mut self, start: usize) -> Result<(), HeadError> {
        self.cursor.skip_trivia();
        let iri_start = self.cursor.offset();
        let iri = self.cursor.iri_reference()?;
        if !iri.has_scheme() {
            return Err(self
                .cursor
                .error_from(iri_start, HeadErrorKind::RelativeBase));
        }
        let span = self.cursor.span_from(start);
        self.declarations.push(Declaration::Base { iri, span });
        Ok(())
    }

    fn prefix(&mut self, start: usize) -> Result<(), HeadError> {
        self.cursor.skip_trivia();
        let name_start = self.cursor.offset();
        let rest = self.cursor.rest();
        let end = rest
            .find([':', ' ', '\t', '\r', '\n', '<', '#'])
            .filter(|&end| rest[end..].starts_with(':'));
        let Some(end) = end else {
            return Err(self.cursor.error_here(HeadErrorKind::ExpectedPrefix));
        };
        while self.cursor.offset() < name_start + end {
            self.cursor.bump();
        }
        let prefix = PrefixName::try_new(&rest[..end]).map_err(|error| {
            self.cursor
                .error_from(name_start, HeadErrorKind::InvalidPrefix(error))
        })?;
        self.cursor.bump();
        if !self.prefixes.insert(prefix.clone()) {
            return Err(self
                .cursor
                .error_from(name_start, HeadErrorKind::DuplicatePrefix));
        }
        self.cursor.skip_trivia();
        let iri = self.cursor.iri_reference()?;
        let span = self.cursor.span_from(start);
        self.declarations
            .push(Declaration::Prefix { prefix, iri, span });
        Ok(())
    }

    fn version(&mut self, start: usize) -> Result<(), HeadError> {
        self.cursor.skip_trivia();
        let label = self.cursor.version_label()?;
        let span = self.cursor.span_from(start);
        self.declarations.push(Declaration::Version { label, span });
        Ok(())
    }

    fn statement(mut self, word: Word<'a>) -> Result<StatementHead, HeadError> {
        let span = word.span();
        if let Some(form) = QueryForm::ALL
            .into_iter()
            .find(|form| word.is(form.keyword()))
        {
            let prologue = Prologue::new(self.declarations);
            return Ok(StatementHead::query(prologue, form, span));
        }
        let (operation, span) = if word.is("INSERT") {
            self.insert_form(span)?
        } else if word.is("DELETE") {
            self.delete_form(span)?
        } else {
            let operation = SINGLE_KEYWORD_OPERATIONS
                .into_iter()
                .find_map(|(keyword, operation)| word.is(keyword).then_some(operation))
                .ok_or_else(|| HeadError::new(HeadErrorKind::ExpectedStatement, span))?;
            (operation, span)
        };
        let prologue = Prologue::new(self.declarations);
        Ok(StatementHead::update(prologue, operation, span))
    }

    fn insert_form(&mut self, insert: Span) -> Result<(UpdateOperationKind, Span), HeadError> {
        self.cursor.skip_trivia();
        if self.cursor.peek() == Some('{') {
            return Ok((UpdateOperationKind::Modify, insert));
        }
        match self.cursor.word() {
            Some(word) if word.is("DATA") => {
                Ok((UpdateOperationKind::InsertData, insert.cover(word.span())))
            }
            Some(word) => Err(HeadError::new(
                HeadErrorKind::ExpectedInsertForm,
                word.span(),
            )),
            None => Err(self.cursor.error_here(HeadErrorKind::ExpectedInsertForm)),
        }
    }

    fn delete_form(&mut self, delete: Span) -> Result<(UpdateOperationKind, Span), HeadError> {
        self.cursor.skip_trivia();
        if self.cursor.peek() == Some('{') {
            return Ok((UpdateOperationKind::Modify, delete));
        }
        match self.cursor.word() {
            Some(word) if word.is("DATA") => {
                Ok((UpdateOperationKind::DeleteData, delete.cover(word.span())))
            }
            Some(word) if word.is("WHERE") => {
                Ok((UpdateOperationKind::DeleteWhere, delete.cover(word.span())))
            }
            Some(word) => Err(HeadError::new(
                HeadErrorKind::ExpectedDeleteForm,
                word.span(),
            )),
            None => Err(self.cursor.error_here(HeadErrorKind::ExpectedDeleteForm)),
        }
    }
}
