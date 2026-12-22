//! Codepoint escapes are decoded where the SPARQL 1.2 grammar has them, in
//! IRIs and strings, and nowhere else.

use sparql_codec::sparql_ast::{
    Declaration,
    IriReference,
    LocalName,
    PrefixName,
    QueryForm,
    StatementKind,
    VariableName,
    VersionLabel,
};
use sparql_codec::{
    HeadError,
    HeadErrorKind,
    HeadReader,
};

fn kind_of_error(text: &str) -> Option<HeadErrorKind> {
    HeadReader::new(text).read().err().map(|error| error.kind())
}

#[test]
fn keywords_cannot_be_written_with_escapes() {
    use HeadErrorKind as Kind;
    let cases = [
        (
            r"\u0041\u0053\u004B\u0020\u007B\u007D",
            Kind::ExpectedStatement,
        ),
        (r"\U00000041SK {}", Kind::ExpectedStatement),
        (r"A\u0053K {}", Kind::ExpectedStatement),
        (r"INSERT \u0044ATA {}", Kind::ExpectedInsertForm),
        (r"DELETE \u007B} WHERE {}", Kind::ExpectedDeleteForm),
    ];
    for (text, kind) in cases {
        assert_eq!(kind_of_error(text), Some(kind), "{text}");
    }
}

#[test]
fn white_space_and_delimiters_cannot_be_written_with_escapes() {
    use HeadErrorKind as Kind;
    let cases = [
        (r"\u0020ASK {}", Kind::ExpectedStatement),
        (r"BASE\u0020<a:b> ASK {}", Kind::ExpectedIri),
        (r"BASE \u003Ca:b> ASK {}", Kind::ExpectedIri),
        (r"VERSION \u00221.2' ASK {}", Kind::ExpectedVersionLabel),
    ];
    for (text, kind) in cases {
        assert_eq!(kind_of_error(text), Some(kind), "{text}");
    }
}

#[test]
fn prefixes_cannot_be_written_with_escapes() {
    for text in [r"PREFIX \u0061: <a:b>", r"PREFIX a\u003A <a:b>"] {
        assert!(
            matches!(
                kind_of_error(text),
                Some(HeadErrorKind::InvalidPrefix(_) | HeadErrorKind::ExpectedPrefix)
            ),
            "{text}"
        );
    }
}

#[test]
fn escapes_in_comments_are_ordinary_characters() -> Result<(), HeadError> {
    // An escaped line end does not end the comment.
    let head = HeadReader::new(r"# \u000A ASK {}").read()?;
    assert_eq!(head.kind(), StatementKind::EmptyUpdate);
    let head = HeadReader::new("# \\uD800 \\q\nASK {}").read()?;
    assert_eq!(head.kind(), StatementKind::Query(QueryForm::Ask));
    Ok(())
}

#[test]
fn iris_and_strings_are_decoded_once() -> Result<(), HeadError> {
    // `\\` is one backslash, so what follows it is not an escape.
    let head = HeadReader::new(r#"VERSION "\\u0041" ASK {}"#).read()?;
    let label = head.prologue().version().map(VersionLabel::as_str);
    assert_eq!(label, Some(r"\u0041"));

    // An escape that yields a backslash does not start a second escape.
    let head = HeadReader::new(r#"VERSION "\u005Cu0041" ASK {}"#).read()?;
    let label = head.prologue().version().map(VersionLabel::as_str);
    assert_eq!(label, Some(r"\u0041"));

    // An IRI cannot hold the backslash an escape yields.
    assert!(matches!(
        kind_of_error(r"BASE <a:\u005Cu0041>"),
        Some(HeadErrorKind::InvalidIri(_))
    ));

    // Percent encodings that escapes spell are not decoded.
    let head = HeadReader::new(r"PREFIX a: <a:\u00253A> ASK {}").read()?;
    let iris: Vec<&str> = head
        .prologue()
        .declarations()
        .iter()
        .filter_map(|declaration| match declaration {
            Declaration::Prefix { iri, .. } => Some(iri.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(iris, ["a:%3A"]);
    Ok(())
}

/// The `sparql-ast` constructors take text that is already decoded. They must
/// not decode escapes again.
#[test]
fn ast_constructors_do_not_decode_escapes() {
    let escape = r"a\u0041";
    assert!(IriReference::try_new(escape).is_err());
    assert!(PrefixName::try_new(escape).is_err());
    assert!(VariableName::try_new(escape).is_err());
    assert!(LocalName::try_new(escape).is_err());
    let label = VersionLabel::new(escape);
    assert_eq!(label.as_str(), escape);
}

#[test]
fn invalid_escapes_and_surrogates_are_rejected() {
    for text in [
        r"BASE <a:\u12>",
        r"BASE <a:\U1F600>",
        r"BASE <a:\x41>",
        r"BASE <a:\uD800>",
        r"BASE <a:\uDFFF>",
        r"BASE <a:\uD83D\uDE00>",
        r"BASE <a:\U0000D800>",
        r"BASE <a:\U00110000>",
        r#"VERSION "\uD800""#,
        r#"VERSION "\u00""#,
    ] {
        assert_eq!(
            kind_of_error(text),
            Some(HeadErrorKind::InvalidEscape),
            "{text}"
        );
    }
}

#[test]
fn error_positions_refer_to_the_text_as_written() {
    let text = "PREFIX a: <a:\\u00E9\\U0001F600>\nBASE <\\u0061:\\uD800>";
    let error = HeadReader::new(text).read().err();
    assert_eq!(error.and_then(|e| e.span().text(text)), Some(r"\uD800"));
    let position = error.map(|error| error.position(text));
    assert_eq!(
        position.map(|position| (position.line(), position.column())),
        Some((2, 14))
    );
}
