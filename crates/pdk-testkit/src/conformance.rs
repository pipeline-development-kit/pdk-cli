//! The conformance runner (spec, "Conformance fixtures").
//!
//! A case is a directory `<root>/<case>/` holding `ir.json`, `README.md` and, per target,
//! `expected/<target>/`: either the files the target must produce or `ERROR.json` with
//! the error it must fail with.

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::tree::FileTree;

/// One conformance case.
#[derive(Clone, Debug)]
pub struct Case {
    /// The case directory's name.
    pub name: String,
    /// The case directory.
    pub dir: PathBuf,
    /// The bytes of `ir.json`.
    pub ir: Vec<u8>,
}

impl Case {
    /// `ir.json` parsed as JSON.
    pub fn ir_json(&self) -> Value {
        todo!()
    }
}

/// What a target produced for a case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The files written.
    Files(FileTree),
    /// The error reported, compared with `ERROR.json` by canonical bytes.
    Error(Value),
}

/// Why the cases under a root could not be listed.
#[derive(Debug)]
pub enum DiscoveryError {
    /// The root is missing or not a directory.
    NoRoot(PathBuf),
    /// The root holds no case directories.
    Empty(PathBuf),
    /// Case directories without `ir.json` or `README.md`, with what each lacks.
    Malformed(Vec<(String, Vec<&'static str>)>),
    /// Reading the root failed.
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!()
    }
}

impl std::error::Error for DiscoveryError {}

/// Lists the cases under `root`, in byte order of their names.
pub fn discover(root: &Path) -> Result<Vec<Case>, DiscoveryError> {
    let _ = root;
    todo!()
}

/// Why a case failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Two runs on the same input gave different bytes.
    Nondeterministic(String),
    /// `expected/<target>/` does not exist.
    MissingExpected,
    /// The files differ from `expected/<target>/`.
    Mismatch(crate::tree::TreeDiff),
    /// `ERROR.json` was expected but the target produced files.
    ExpectedError(Value),
    /// The target failed where files were expected.
    UnexpectedError(Value),
    /// The target failed with a different error from `ERROR.json`.
    ErrorMismatch {
        /// The contents of `ERROR.json`.
        expected: Value,
        /// The error reported.
        actual: Value,
    },
    /// The expected output could not be read.
    Io(String),
}

/// The result for one case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResult {
    /// The case name.
    pub name: String,
    /// `None` when the case passed.
    pub failure: Option<Failure>,
}

/// The results of running one target over every case under a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// The target name, which selects `expected/<target>/`.
    pub target: String,
    /// One result per case, in discovery order.
    pub results: Vec<CaseResult>,
}

impl Report {
    /// True when every case passed.
    pub fn passed(&self) -> bool {
        todo!()
    }

    /// A per-case pass/fail table followed by the reason for each failure.
    pub fn table(&self) -> String {
        todo!()
    }

    /// Panics with [`Report::table`] unless every case passed.
    #[track_caller]
    pub fn assert_passed(&self) {
        todo!()
    }
}

/// Runs `target_fn` twice on every case under `root` and checks each result against
/// `expected/<target>/`. A case passes only if both runs are byte-identical and match.
pub fn run<F>(root: &Path, target: &str, target_fn: F) -> Result<Report, DiscoveryError>
where
    F: FnMut(&Case) -> Outcome,
{
    let _ = (root, target, target_fn);
    todo!()
}
