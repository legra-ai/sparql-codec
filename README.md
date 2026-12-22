# sparql-codec

[![Crates.io](https://img.shields.io/crates/v/sparql-codec.svg)](https://crates.io/crates/sparql-codec)
[![Documentation](https://docs.rs/sparql-codec/badge.svg)](https://docs.rs/sparql-codec)
[![CI](https://github.com/legra-ai/sparql-codec/actions/workflows/ci.yml/badge.svg)](https://github.com/legra-ai/sparql-codec/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/legra-ai/sparql-codec#license)

Reads [SPARQL 1.2](https://www.w3.org/TR/sparql12-query/) text into the types
of [`sparql-ast`](https://crates.io/crates/sparql-ast).

This is an early version and the API will change. It reads only the
beginning of a statement: enough to know what the statement does.

## What works today

`HeadReader` reads the prologue (`BASE`, `PREFIX`, `VERSION`, white space and
comments) and the keywords that follow it, and reports whether the statement
is a `SELECT`, `CONSTRUCT`, `DESCRIBE` or `ASK` query, or which update
operation an
[update request](https://www.w3.org/TR/sparql12-update/) starts with.

```rust
use sparql_codec::HeadReader;
use sparql_codec::sparql_ast::{QueryForm, StatementKind};

let text = "PREFIX foaf: <http://xmlns.com/foaf/0.1/>\nSELECT ?name { ?p foaf:name ?name }";
let head = HeadReader::new(text).read()?;
assert_eq!(head.kind(), StatementKind::Query(QueryForm::Select));
assert_eq!(head.prologue().declarations().len(), 1);
# Ok::<(), sparql_codec::HeadError>(())
```

Errors are typed and point into the text:

```rust
use sparql_codec::{HeadErrorKind, HeadReader};

let text = "BASE <relative>\nASK {}";
let error = HeadReader::new(text).read().unwrap_err();
assert_eq!(error.kind(), HeadErrorKind::RelativeBase);
assert_eq!(error.position(text).to_string(), "line 1, column 6");
```

## Codepoint escapes

This follows the SPARQL 1.2 draft, which decodes `\uXXXX` and `\UXXXXXXXX`
while parsing, not in a pass over the whole text beforehand
([escape sequences](https://www.w3.org/TR/sparql12-query/#codepointEscape)).

- They are decoded inside `<...>` and inside the `VERSION` string, once.
- Anywhere else they are not escapes: a keyword, a prefix or white space
  written as an escape is an error. In a comment they are ordinary characters.
- Surrogates and numbers beyond U+10FFFF are errors.

SPARQL 1.1 decoded escapes before parsing, and so did earlier 1.2 drafts.
Text that relies on that, such as a keyword written in escapes, is rejected.

## Tested against the W3C test suites

The syntax tests of the SPARQL 1.1 and 1.2 suites of
[`w3c/rdf-tests`](https://github.com/w3c/rdf-tests), at commit `d50a268`
(21 December 2026), run as part of this crate's tests:

- All 227 positive tests are read, with a query kind for `.rq` files and an
  update kind for `.ru` files.
- Of the 145 negative tests, 12 are rejected. The other 133 are accepted
  because their error comes after the part this crate reads. They are not
  passes.

## Limits to know about

- Nothing after the deciding keywords is read or checked. A result does not
  mean the statement is valid. For an update request the kind names the first
  operation only; later operations, and the declarations between them, are not
  read.
- Text with no statement keyword (empty, or a prologue only) is an update
  request with no operation, as the grammar allows.
- A prefix may be declared once in the prologue. The draft says so for a
  query; applying it to the prologue of an update request is our reading of
  the text.
- A `BASE` IRI must have a scheme. Relative IRIs are kept as written.
- A byte order mark is not white space; remove it before reading.
- The reader is a single loop without recursion. Its time and memory grow
  linearly with the input, so limit the size of input you do not trust.

## Planned

A lexer, a lossless concrete syntax tree, a parser for whole statements and a
formatter that writes them back as text.

## Minimum Rust version

Rust 1.89.

## License

Licensed under either of the Apache License, Version 2.0
(`LICENSE-APACHE`) or the MIT License (`LICENSE-MIT`), at your option.

Made by the makers of Legra.
