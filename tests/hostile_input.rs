//! No input makes the reader panic or recurse.

use std::fmt::Write;

use proptest::prelude::*;
use sparql_codec::HeadReader;
use sparql_codec::sparql_ast::{
    Declaration,
    Span,
    StatementKind,
};

/// Reads `text` and checks that whatever comes back points inside it.
fn check(text: &str) {
    let inside = |span: Span| span.text(text).is_some();
    match HeadReader::new(text).read() {
        Ok(head) => {
            assert!(head.keyword_span().is_none_or(inside), "{text:?}");
            assert!(
                head.prologue()
                    .declarations()
                    .iter()
                    .map(Declaration::span)
                    .all(inside),
                "{text:?}"
            );
        }
        Err(error) => {
            assert!(inside(error.span()), "{text:?}: {error}");
            assert!(error.position(text).line() >= 1);
        }
    }
}

const PIECES: &[&str] = &[
    "BASE", "PREFIX", "VERSION", "SELECT", "INSERT", "DELETE", "DATA", "WHERE", "<", ">", "\\",
    "u", "U", "D800", "0041", "\"", "'", ":", "a", ".", "#", " ", "\n", "\r", "{", "é", "😀", "-",
    "_",
];

proptest! {
    #[test]
    fn arbitrary_text(text in any::<String>()) {
        check(&text);
    }

    #[test]
    fn jumbled_tokens(pieces in prop::collection::vec(prop::sample::select(PIECES), 0..40)) {
        check(&pieces.concat());
    }

    #[test]
    fn generated_prologues_read_back(
        prefixes in prop::collection::btree_set("[a-z][a-z0-9]{0,6}", 0..8),
        gap in prop::sample::select(&[" ", "\n", "\t# c\r\n"][..]),
    ) {
        let mut text = String::new();
        for prefix in &prefixes {
            write!(text, "PREFIX{gap}{prefix}:{gap}<urn:{prefix}>{gap}").unwrap();
        }
        text.push_str("SELECT * {}");
        let head = HeadReader::new(&text).read().unwrap();
        let read: Vec<String> = head
            .prologue()
            .declarations()
            .iter()
            .filter_map(|declaration| match declaration {
                Declaration::Prefix { prefix, iri, .. } => Some(format!("{prefix}: {iri}")),
                _ => None,
            })
            .collect();
        let written: Vec<String> = prefixes.iter().map(|p| format!("{p}: <urn:{p}>")).collect();
        prop_assert_eq!(read, written);
    }
}

#[test]
fn every_truncation_of_a_full_head() {
    let text = "VERSION \"1.2\\u0041\" BASE <http://é.example/\\U0001F600> # c\r\nPREFIX é: <a#> DELETE WHERE {}";
    for (end, _) in text.char_indices() {
        check(&text[..end]);
    }
    check(text);
}

#[test]
fn large_inputs_are_read_without_recursion() {
    let comments = "#\n".repeat(500_000) + "ASK {}";
    let braces = "INSERT ".to_owned() + &"{".repeat(1_000_000);
    let mut prologue = String::new();
    for index in 0..50_000 {
        writeln!(prologue, "PREFIX p{index}: <urn:{index}>").unwrap();
    }
    for text in [&comments, &braces, &prologue] {
        check(text);
    }
    let head = HeadReader::new(&prologue).read().unwrap();
    assert_eq!(head.prologue().declarations().len(), 50_000);
    assert_eq!(head.kind(), StatementKind::EmptyUpdate);
}
