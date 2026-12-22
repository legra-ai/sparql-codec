//! Reads W3C test manifests.

mod manifest;
mod syntax_test;

pub(crate) use manifest::{
    ManifestError,
    Manifests,
};
pub(crate) use syntax_test::{
    Expectation,
    SyntaxTest,
};
