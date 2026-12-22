use std::collections::{
    HashMap,
    HashSet,
};
use std::path::{
    Path,
    PathBuf,
};

use oxrdf::{
    NamedOrBlankNode,
    Term,
};
use oxttl::TurtleParser;

use super::{
    Expectation,
    SyntaxTest,
};

const MF: &str = "http://www.w3.org/2001/sw/DataAccess/tests/test-manifest#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// Relative IRIs of a manifest are resolved against its path under this base.
const BASE: &str = "http://w3c.invalid/";

/// Why a manifest cannot be trusted to list tests.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ManifestError {
    #[error("cannot read {0}: {1}")]
    Unreadable(PathBuf, std::io::Error),
    #[error("malformed manifest {0}: {1}")]
    Malformed(PathBuf, String),
    /// Neither an entry nor an included manifest.
    #[error("{0} lists nothing")]
    Empty(PathBuf),
}

/// The triples of one manifest, keyed by subject and predicate.
struct Manifest {
    path: PathBuf,
    objects: HashMap<(String, String), Vec<Term>>,
}

impl Manifest {
    fn load(root: &Path, path: &Path) -> Result<Self, ManifestError> {
        let file = root.join(path);
        let text = std::fs::read(&file)
            .map_err(|error| ManifestError::Unreadable(path.to_owned(), error))?;
        let malformed = |reason: String| ManifestError::Malformed(path.to_owned(), reason);
        let parser = TurtleParser::new()
            .with_base_iri(format!("{BASE}{}", path.display()))
            .map_err(|error| malformed(error.to_string()))?;
        let mut objects: HashMap<(String, String), Vec<Term>> = HashMap::new();
        for triple in parser.for_slice(&text) {
            let triple = triple.map_err(|error| malformed(error.to_string()))?;
            let subject = key(&triple.subject);
            objects
                .entry((subject, triple.predicate.into_string()))
                .or_default()
                .push(triple.object);
        }
        Ok(Self {
            path: path.to_owned(),
            objects,
        })
    }

    fn objects(&self, subject: &str, predicate: &str) -> &[Term] {
        self.objects
            .get(&(subject.to_owned(), predicate.to_owned()))
            .map_or(&[], Vec::as_slice)
    }

    /// The members of every RDF list that a `predicate` triple points to.
    fn members(&self, predicate: &str) -> Vec<Term> {
        let mut members = Vec::new();
        let heads = self
            .objects
            .iter()
            .filter(|((_, found), _)| found == predicate)
            .flat_map(|(_, heads)| heads);
        for head in heads {
            let mut node = term_key(head);
            while let Some(first) = self.objects(&node, &format!("{RDF}first")).first() {
                members.push(first.clone());
                let Some(rest) = self.objects(&node, &format!("{RDF}rest")).first() else {
                    break;
                };
                node = term_key(rest);
            }
        }
        members
    }

    /// The path, relative to the suite root, that an IRI of this manifest
    /// names.
    fn relative(&self, term: &Term) -> Result<PathBuf, ManifestError> {
        match term {
            Term::NamedNode(node) => node.as_str().strip_prefix(BASE).map(PathBuf::from),
            _ => None,
        }
        .ok_or_else(|| ManifestError::Malformed(self.path.clone(), format!("not a file: {term}")))
    }

    fn syntax_tests(&self, entries: &[Term]) -> Result<Vec<SyntaxTest>, ManifestError> {
        let mut tests = Vec::new();
        for entry in entries {
            let entry = term_key(entry);
            let types = self.objects(&entry, &format!("{RDF}type"));
            if types.is_empty() {
                let reason = format!("entry without a type: {entry}");
                return Err(ManifestError::Malformed(self.path.clone(), reason));
            }
            let expectation = types.iter().find_map(|class| {
                let name = match class {
                    Term::NamedNode(node) => node.as_str().strip_prefix(MF)?,
                    _ => return None,
                };
                if !name.contains("SyntaxTest") {
                    None
                } else if name.starts_with("Positive") {
                    Some(Expectation::Positive)
                } else {
                    Some(Expectation::Negative)
                }
            });
            if let Some(expectation) = expectation {
                let Some(action) = self.objects(&entry, &format!("{MF}action")).first() else {
                    let reason = format!("syntax test without an action: {entry}");
                    return Err(ManifestError::Malformed(self.path.clone(), reason));
                };
                tests.push(SyntaxTest::new(expectation, self.relative(action)?));
            }
        }
        Ok(tests)
    }
}

fn key(subject: &NamedOrBlankNode) -> String {
    subject.to_string()
}

fn term_key(term: &Term) -> String {
    term.to_string()
}

/// A manifest and everything it includes.
pub(crate) struct Manifests {
    pub(crate) tests: Vec<SyntaxTest>,
}

impl Manifests {
    /// Loads `top`, a path relative to `root`, and follows `mf:include`.
    pub(crate) fn load(root: &Path, top: &[&str]) -> Result<Self, ManifestError> {
        let mut pending: Vec<PathBuf> = top.iter().map(PathBuf::from).collect();
        let mut seen = HashSet::new();
        let mut tests = Vec::new();
        while let Some(path) = pending.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let manifest = Manifest::load(root, &path)?;
            let includes = manifest.members(&format!("{MF}include"));
            let entries = manifest.members(&format!("{MF}entries"));
            if includes.is_empty() && entries.is_empty() {
                return Err(ManifestError::Empty(path));
            }
            for include in &includes {
                pending.push(manifest.relative(include)?);
            }
            tests.extend(manifest.syntax_tests(&entries)?);
        }
        Ok(Self { tests })
    }
}
