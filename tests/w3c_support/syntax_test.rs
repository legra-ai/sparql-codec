use std::path::{
    Path,
    PathBuf,
};

/// What a manifest says about a file.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Expectation {
    Positive,
    Negative,
}

/// One syntax test of a manifest.
#[derive(Debug)]
pub(crate) struct SyntaxTest {
    expectation: Expectation,
    file: PathBuf,
}

impl SyntaxTest {
    pub(crate) const fn new(expectation: Expectation, file: PathBuf) -> Self {
        Self { expectation, file }
    }

    pub(crate) const fn expectation(&self) -> Expectation {
        self.expectation
    }

    pub(crate) fn file(&self) -> &Path {
        &self.file
    }

    /// `.ru` files hold update requests; `.rq` files hold queries.
    pub(crate) fn is_update(&self) -> bool {
        self.file
            .extension()
            .is_some_and(|extension| extension == "ru")
    }
}
