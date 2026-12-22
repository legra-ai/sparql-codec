//! What the head reader accepts and rejects.

use std::error::Error;

use sparql_codec::sparql_ast::{
    Declaration,
    IriReference,
    PrefixName,
    QueryForm,
    StatementHead,
    StatementKind,
    UpdateOperationKind,
};
use sparql_codec::{
    HeadError,
    HeadErrorKind,
    HeadReader,
};

fn read(text: &str) -> Result<StatementHead, HeadError> {
    HeadReader::new(text).read()
}

fn kind_of_error(text: &str) -> Option<HeadErrorKind> {
    read(text).err().map(|error| error.kind())
}

#[test]
fn every_statement_kind_is_recognised() -> Result<(), HeadError> {
    use UpdateOperationKind as Update;
    let cases: [(&str, StatementKind); 18] = [
        ("SELECT * WHERE {}", QueryForm::Select.into()),
        ("select?x{}", QueryForm::Select.into()),
        ("Construct WHERE {}", QueryForm::Construct.into()),
        ("DESCRIBE <a:b>", QueryForm::Describe.into()),
        ("ask{}", QueryForm::Ask.into()),
        ("LOAD <a:b>", Update::Load.into()),
        ("CLEAR ALL", Update::Clear.into()),
        ("DROP SILENT GRAPH <a:b>", Update::Drop.into()),
        ("ADD DEFAULT TO <a:b>", Update::Add.into()),
        ("MOVE DEFAULT TO <a:b>", Update::Move.into()),
        ("COPY DEFAULT TO <a:b>", Update::Copy.into()),
        ("CREATE GRAPH <a:b>", Update::Create.into()),
        ("INSERT DATA {}", Update::InsertData.into()),
        ("insert#comment\r\ndata{}", Update::InsertData.into()),
        ("DELETE DATA {}", Update::DeleteData.into()),
        ("DELETE WHERE {}", Update::DeleteWhere.into()),
        ("DELETE {} WHERE {}", Update::Modify.into()),
        ("WITH <a:b> DELETE {} WHERE {}", Update::Modify.into()),
    ];
    for (text, kind) in cases {
        assert_eq!(read(text)?.kind(), kind, "{text}");
    }
    assert_eq!(read("INSERT{} WHERE {}")?.kind(), Update::Modify.into());
    Ok(())
}

#[test]
fn prologue_only_text_is_an_empty_update() -> Result<(), HeadError> {
    for text in ["", "  \n# only a comment", "BASE <http://example.org/>"] {
        assert_eq!(read(text)?.kind(), StatementKind::EmptyUpdate, "{text:?}");
    }
    Ok(())
}

#[test]
fn declarations_are_read_with_their_spans() -> Result<(), Box<dyn Error>> {
    let text =
        "# c\nVERSION '1.2'\nbase<http://example.org/>\nPrEfIx : <a#>\nPREFIX é.x: <b/> ASK{}";
    let head = read(text)?;
    let written: Vec<&str> = head
        .prologue()
        .declarations()
        .iter()
        .filter_map(|declaration| declaration.span().text(text))
        .collect();
    assert_eq!(
        written,
        [
            "VERSION '1.2'",
            "base<http://example.org/>",
            "PrEfIx : <a#>",
            "PREFIX é.x: <b/>",
        ]
    );
    let namespace = head.prologue().namespace(&PrefixName::try_new("é.x")?);
    assert_eq!(namespace.map(IriReference::as_str), Some("b/"));
    assert_eq!(
        head.keyword_span().and_then(|span| span.text(text)),
        Some("ASK")
    );
    Ok(())
}

#[test]
fn escapes_are_decoded_while_reading() -> Result<(), HeadError> {
    let head = read("PREFIX x: <a:\\u00E9\\U0001F600>\nVERSION \"1\\u002E2\\t\\u005Cn\"\nASK {}")?;
    let decoded: Vec<String> = head
        .prologue()
        .declarations()
        .iter()
        .map(|declaration| match declaration {
            Declaration::Base { iri, .. } | Declaration::Prefix { iri, .. } => {
                iri.as_str().to_owned()
            }
            Declaration::Version { label, .. } => label.as_str().to_owned(),
        })
        .collect();
    assert_eq!(decoded, ["a:é😀", "1.2\t\\n"]);
    Ok(())
}

#[test]
fn malformed_heads_have_typed_errors() {
    use HeadErrorKind as Kind;
    let cases = [
        ("FETCH", Kind::ExpectedStatement),
        ("{}", Kind::ExpectedStatement),
        ("SELECTED", Kind::ExpectedStatement),
        ("ask:x", Kind::ExpectedStatement),
        ("ask-x:y", Kind::ExpectedStatement),
        ("\u{FEFF}ASK {}", Kind::ExpectedStatement),
        ("\\u0041SK {}", Kind::ExpectedStatement),
        ("PREFIXex: <a:b> ASK {}", Kind::ExpectedStatement),
        ("INSERT", Kind::ExpectedInsertForm),
        ("INSERT WHERE {}", Kind::ExpectedInsertForm),
        ("DELETE <a:b>", Kind::ExpectedDeleteForm),
        ("BASE ex:", Kind::ExpectedIri),
        ("BASE <a:b", Kind::UnterminatedIri),
        ("BASE <a b>", Kind::UnterminatedIri),
        ("BASE <relative> ASK {}", Kind::RelativeBase),
        ("BASE <a:\\n>", Kind::InvalidEscape),
        ("BASE <a:\\uD800>", Kind::InvalidEscape),
        ("BASE <a:\\U00110000>", Kind::InvalidEscape),
        ("BASE <a:\\u12>", Kind::InvalidEscape),
        ("PREFIX ex <a:b>", Kind::ExpectedPrefix),
        (
            "PREFIX a: <a:b> PREFIX a: <a:c> ASK {}",
            Kind::DuplicatePrefix,
        ),
        ("VERSION 1.2", Kind::ExpectedVersionLabel),
        ("VERSION \"\"\"1.2\"\"\"", Kind::ExpectedVersionLabel),
        ("VERSION '1.2", Kind::UnterminatedString),
        ("VERSION '1\n2'", Kind::UnterminatedString),
        ("VERSION '\\q'", Kind::InvalidEscape),
    ];
    for (text, kind) in cases {
        assert_eq!(kind_of_error(text), Some(kind), "{text:?}");
    }
    assert!(matches!(
        kind_of_error("PREFIX 1: <a:b>"),
        Some(Kind::InvalidPrefix(_))
    ));
    assert!(matches!(
        kind_of_error("BASE <a:\\u0020>"),
        Some(Kind::InvalidIri(_))
    ));
}

#[test]
fn errors_point_at_a_line_and_column() {
    let text = "# é\r\nPREFIX a: <a:b>\rBASE é";
    let error = read(text).err();
    let position = error.map(|error| error.position(text));
    assert_eq!(
        position.map(|position| (position.line(), position.column())),
        Some((3, 6))
    );
    assert_eq!(error.and_then(|error| error.span().text(text)), Some("é"));
}
