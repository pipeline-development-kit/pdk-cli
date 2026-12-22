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
    ///
    /// Panics if `ir.json` is not JSON: a broken fixture is a bug in the suite.
    pub fn ir_json(&self) -> Value {
        serde_json::from_slice(&self.ir)
            .unwrap_or_else(|e| panic!("{}/ir.json is not JSON: {e}", self.name))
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
    /// Malformed case directories, each with its problems (for example
    /// `missing ir.json`).
    Malformed(Vec<(String, Vec<String>)>),
    /// Reading the root failed.
    Io(PathBuf, std::io::Error),
}

impl fmt::Display for DiscoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRoot(root) => {
                write!(f, "conformance root is not a directory: {}", root.display())
            }
            Self::Empty(root) => write!(f, "no conformance cases under {}", root.display()),
            Self::Malformed(cases) => {
                write!(f, "malformed conformance cases:")?;
                for (case, missing) in cases {
                    write!(f, "\n  {case}: {}", missing.join("; "))?;
                }
                Ok(())
            }
            Self::Io(path, err) => write!(f, "cannot read {}: {err}", path.display()),
        }
    }
}

impl std::error::Error for DiscoveryError {}

/// Lists the cases under `root`, in byte order of their names.
///
/// Every directory directly under `root` is a case, except hidden ones (names starting
/// with `.`); files directly under `root` are ignored. A case lacking `ir.json` or
/// `README.md` is an error, never skipped, and so is a root with no cases.
pub fn discover(root: &Path) -> Result<Vec<Case>, DiscoveryError> {
    if !root.is_dir() {
        return Err(DiscoveryError::NoRoot(root.to_path_buf()));
    }
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |e| DiscoveryError::Io(path, e)
    };
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(root).map_err(io(root))? {
        let entry = entry.map_err(io(root))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') && entry.path().is_dir() {
            dirs.push((name, entry.path()));
        }
    }
    dirs.sort();
    if dirs.is_empty() {
        return Err(DiscoveryError::Empty(root.to_path_buf()));
    }
    let malformed: Vec<(String, Vec<String>)> = dirs
        .iter()
        .filter_map(|(name, dir)| {
            let problems = case_problems(dir);
            (!problems.is_empty()).then(|| (name.clone(), problems))
        })
        .collect();
    if !malformed.is_empty() {
        return Err(DiscoveryError::Malformed(malformed));
    }
    dirs.into_iter()
        .map(|(name, dir)| {
            let ir_path = dir.join("ir.json");
            let ir = std::fs::read(&ir_path).map_err(io(&ir_path))?;
            Ok(Case { name, dir, ir })
        })
        .collect()
}

/// What is wrong with a case directory, for every target: missing files, `ir.json`
/// or an `ERROR.json` that is not JSON or cannot be read, and an expected output that
/// holds `ERROR.json` alongside other files (it would expect an error and files).
fn case_problems(dir: &Path) -> Vec<String> {
    let mut problems: Vec<String> = ["ir.json", "README.md"]
        .into_iter()
        .filter(|f| !dir.join(f).is_file())
        .map(|f| format!("missing {f}"))
        .collect();
    if problems.is_empty() {
        if let Err(e) = read_json(&dir.join("ir.json")) {
            problems.push(format!("ir.json {e}"));
        }
    }
    let mut targets: Vec<_> = std::fs::read_dir(dir.join("expected"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    targets.sort();
    for (target, path) in targets {
        let error_file = path.join("ERROR.json");
        if !error_file.exists() {
            continue;
        }
        if let Err(e) = read_json(&error_file) {
            problems.push(format!("expected/{target}/ERROR.json {e}"));
        }
        let others = std::fs::read_dir(&path)
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| e.file_name() != "ERROR.json");
        if others {
            problems.push(format!(
                "expected/{target}/ holds ERROR.json alongside other files"
            ));
        }
    }
    problems
}

/// Reads and parses a JSON file; the error says which step failed.
fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot be read: {e}"))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("is not valid JSON: {e}"))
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
        self.results.iter().all(|r| r.failure.is_none())
    }

    /// A per-case pass/fail table followed by the reason for each failure.
    pub fn table(&self) -> String {
        let failed = self.results.iter().filter(|r| r.failure.is_some()).count();
        let mut out = format!(
            "conformance target {}: {} cases, {} passed, {} failed\n",
            self.target,
            self.results.len(),
            self.results.len() - failed,
            failed
        );
        for r in &self.results {
            let status = if r.failure.is_some() { "FAIL" } else { "PASS" };
            out.push_str(&format!("{status}  {}\n", r.name));
        }
        for r in &self.results {
            if let Some(failure) = &r.failure {
                out.push_str(&format!(
                    "\n{}: {}\n",
                    r.name,
                    failure.describe(&self.target)
                ));
            }
        }
        out
    }

    /// Panics with [`Report::table`] unless every case passed.
    #[track_caller]
    pub fn assert_passed(&self) {
        assert!(self.passed(), "conformance cases failed:\n{}", self.table());
    }
}

impl Failure {
    fn describe(&self, target: &str) -> String {
        let canon = crate::canonical::to_canonical_string;
        match self {
            Self::Nondeterministic(detail) => {
                format!("two runs on the same input differ\n{}", indent(detail))
            }
            Self::MissingExpected => {
                format!("no expected output: expected/{target}/ does not exist")
            }
            Self::Mismatch(diff) => {
                format!(
                    "output differs from expected/{target}/\n{}",
                    indent(&diff.to_string())
                )
            }
            Self::ExpectedError(expected) => {
                format!(
                    "expected the error {} but the target produced files",
                    canon(expected)
                )
            }
            Self::UnexpectedError(actual) => {
                format!(
                    "expected files but the target failed with {}",
                    canon(actual)
                )
            }
            Self::ErrorMismatch { expected, actual } => format!(
                "expected the error {}\n  but the target failed with {}",
                canon(expected),
                canon(actual)
            ),
            Self::Io(detail) => format!("cannot read the expected output: {detail}"),
        }
    }
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("  {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Describes how two outcomes differ, or `None` when they are byte-identical.
fn outcome_difference(first: &Outcome, second: &Outcome) -> Option<String> {
    let canon = crate::canonical::to_canonical_string;
    match (first, second) {
        (Outcome::Files(a), Outcome::Files(b)) => {
            let diff = FileTree::diff(a, b);
            (!diff.is_empty()).then(|| diff.to_string())
        }
        (Outcome::Error(a), Outcome::Error(b)) => {
            let (a, b) = (canon(a), canon(b));
            (a != b).then(|| format!("first run failed with {a}\nsecond run failed with {b}"))
        }
        (Outcome::Files(_), Outcome::Error(e)) | (Outcome::Error(e), Outcome::Files(_)) => {
            Some(format!(
                "one run produced files and the other failed with {}",
                canon(e)
            ))
        }
    }
}

fn check_case(case: &Case, target: &str, first: Outcome, second: Outcome) -> Option<Failure> {
    if let Some(detail) = outcome_difference(&first, &second) {
        return Some(Failure::Nondeterministic(detail));
    }
    let expected_dir = case.dir.join("expected").join(target);
    if !expected_dir.is_dir() {
        return Some(Failure::MissingExpected);
    }
    let error_file = expected_dir.join("ERROR.json");
    let canon = crate::canonical::to_canonical_bytes;
    if error_file.is_file() {
        // Discovery has already rejected an unreadable or invalid ERROR.json; this only
        // fails if the file changed since.
        let expected = match read_json(&error_file) {
            Ok(v) => v,
            Err(e) => return Some(Failure::Io(format!("expected/{target}/ERROR.json {e}"))),
        };
        return match first {
            Outcome::Error(actual) if canon(&actual) == canon(&expected) => None,
            Outcome::Error(actual) => Some(Failure::ErrorMismatch { expected, actual }),
            Outcome::Files(_) => Some(Failure::ExpectedError(expected)),
        };
    }
    let expected = match FileTree::read(&expected_dir) {
        Ok(tree) => tree,
        Err(e) => return Some(Failure::Io(format!("expected/{target}/: {e}"))),
    };
    match first {
        Outcome::Error(actual) => Some(Failure::UnexpectedError(actual)),
        Outcome::Files(actual) => {
            let diff = FileTree::diff(&expected, &actual);
            (!diff.is_empty()).then_some(Failure::Mismatch(diff))
        }
    }
}

/// Runs `target_fn` twice on every case under `root` and checks each result against
/// `expected/<target>/`. A case passes only if both runs are byte-identical and match.
pub fn run<F>(root: &Path, target: &str, mut target_fn: F) -> Result<Report, DiscoveryError>
where
    F: FnMut(&Case) -> Outcome,
{
    let results = discover(root)?
        .iter()
        .map(|case| {
            let first = target_fn(case);
            let second = target_fn(case);
            CaseResult {
                name: case.name.clone(),
                failure: check_case(case, target, first, second),
            }
        })
        .collect();
    Ok(Report {
        target: target.to_string(),
        results,
    })
}
