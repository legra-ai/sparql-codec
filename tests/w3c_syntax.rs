//! The syntax tests of the W3C SPARQL 1.1 and 1.2 test suites, driven by their
//! manifests. See `w3c/SOURCE.md` for the origin and licence of the files.

mod w3c_support;

use std::path::{
    Path,
    PathBuf,
};

use sparql_codec::HeadReader;
use sparql_codec::sparql_ast::StatementKind;
use w3c_support::{
    Expectation,
    ManifestError,
    Manifests,
    SyntaxTest,
};

const TOP: [&str; 2] = [
    "sparql/sparql11/manifest.ttl",
    "sparql/sparql12/manifest.ttl",
];

/// How the suite divides for a reader of statement heads.
#[derive(Debug, Default, Eq, PartialEq)]
struct Tally {
    positive_read: usize,
    negative_rejected: usize,
    /// Not passes: the error lies after what the reader looks at.
    negative_accepted: usize,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/w3c")
}

fn kind_fits(test: &SyntaxTest, kind: StatementKind) -> bool {
    if test.is_update() {
        kind.is_update_request()
    } else {
        matches!(kind, StatementKind::Query(_))
    }
}

#[test]
fn w3c_syntax_tests() -> Result<(), Box<dyn std::error::Error>> {
    let manifests = Manifests::load(&root(), &TOP)?;
    let mut tally = Tally::default();
    let mut failures = Vec::new();
    for test in &manifests.tests {
        let name = test.file().display();
        let text = std::fs::read_to_string(root().join(test.file()))?;
        let read = HeadReader::new(&text).read();
        match (test.expectation(), read) {
            (Expectation::Positive, Ok(head)) if kind_fits(test, head.kind()) => {
                tally.positive_read += 1;
            }
            (Expectation::Positive, Ok(head)) => {
                failures.push(format!("{name}: read as {:?}", head.kind()));
            }
            (Expectation::Positive, Err(error)) => {
                failures.push(format!("{name}: {error}"));
            }
            (Expectation::Negative, Ok(_)) => tally.negative_accepted += 1,
            (Expectation::Negative, Err(_)) => tally.negative_rejected += 1,
        }
    }
    println!("{tally:?}");
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(
        tally,
        Tally {
            positive_read: 227,
            negative_rejected: 12,
            negative_accepted: 133,
        }
    );
    Ok(())
}

#[test]
fn a_missing_or_empty_manifest_is_an_error() -> std::io::Result<()> {
    let directory = std::env::temp_dir().join(format!("sparql-codec-{}", std::process::id()));
    std::fs::create_dir_all(&directory)?;
    std::fs::write(
        directory.join("empty.ttl"),
        "@prefix mf: <http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#> .\n\
         <> a mf:Manifest ; mf:entries () .\n",
    )?;
    let missing = Manifests::load(&directory, &["absent.ttl"]);
    let empty = Manifests::load(&directory, &["empty.ttl"]);
    std::fs::remove_dir_all(&directory)?;
    assert!(matches!(missing, Err(ManifestError::Unreadable(..))));
    assert!(matches!(empty, Err(ManifestError::Empty(_))));
    Ok(())
}
