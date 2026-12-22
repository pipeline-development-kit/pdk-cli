//! Acceptance tests for the conformance runner (WP-02, "Runner discovers and runs a
//! sample case").

use std::cell::Cell;
use std::path::{Path, PathBuf};

use pdk_testkit::conformance::{self, Case, DiscoveryError, Failure, Outcome};
use pdk_testkit::FileTree;
use serde_json::json;

fn fixtures(root: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/conformance")
        .join(root)
}

/// A trivial target: copies `ir.json` to its output unchanged, and fails with a
/// capability error when the IR uses the `unsupported/v1` dialect.
fn echo(case: &Case) -> Outcome {
    let ir = case.ir_json();
    let unsupported = ir["dialects"]
        .as_array()
        .is_some_and(|d| d.iter().any(|d| d == "unsupported/v1"));
    if unsupported {
        return Outcome::Error(json!({"code": "E-CAPABILITY", "capability": "unsupported/v1"}));
    }
    let mut out = FileTree::new();
    out.insert("ir.json", case.ir.clone());
    Outcome::Files(out)
}

fn names(cases: &[Case]) -> Vec<&str> {
    cases.iter().map(|c| c.name.as_str()).collect()
}

fn failure_of<'a>(report: &'a conformance::Report, case: &str) -> &'a Option<Failure> {
    &report
        .results
        .iter()
        .find(|r| r.name == case)
        .unwrap_or_else(|| panic!("no result for {case}"))
        .failure
}

#[test]
fn runner_discovers_every_case_directory_in_sorted_order() {
    let cases = conformance::discover(&fixtures("sample")).expect("discovery succeeds");
    assert_eq!(
        names(&cases),
        ["basic-echo", "expected-error", "second-case"],
        "the top-level README.md is not a case"
    );
    let basic = &cases[0];
    assert_eq!(basic.dir, fixtures("sample").join("basic-echo"));
    assert_eq!(
        basic.ir,
        std::fs::read(fixtures("sample/basic-echo/ir.json")).unwrap()
    );
    assert_eq!(basic.ir_json()["stacks"][0]["id"], "repo");
}

#[test]
fn runner_runs_the_sample_case_and_matches_expected_output() {
    let report = conformance::run(&fixtures("sample"), "echo", echo).expect("discovery succeeds");
    assert_eq!(report.target, "echo");
    assert_eq!(report.results.len(), 3);
    assert!(report.passed(), "{}", report.table());
    report.assert_passed();
}

#[test]
fn runner_calls_the_target_twice_per_case() {
    let calls = Cell::new(0);
    conformance::run(&fixtures("sample"), "echo", |case| {
        calls.set(calls.get() + 1);
        echo(case)
    })
    .expect("discovery succeeds");
    assert_eq!(calls.get(), 6);
}

#[test]
fn runner_fails_a_case_whose_output_differs_between_two_runs() {
    let calls = Cell::new(0u32);
    let report = conformance::run(&fixtures("sample"), "echo", |case| {
        calls.set(calls.get() + 1);
        match echo(case) {
            Outcome::Files(mut files) => {
                files.insert("run.txt", calls.get().to_string());
                Outcome::Files(files)
            }
            error => error,
        }
    })
    .expect("discovery succeeds");
    assert!(!report.passed());
    match failure_of(&report, "basic-echo") {
        Some(Failure::Nondeterministic(detail)) => {
            assert!(
                detail.contains("run.txt"),
                "detail names the file: {detail}"
            )
        }
        other => panic!("expected a nondeterminism failure, got {other:?}"),
    }
    // An error that is the same on both runs is still deterministic.
    assert_eq!(failure_of(&report, "expected-error"), &None);
}

#[test]
fn runner_fails_a_case_whose_error_differs_between_two_runs() {
    let calls = Cell::new(0u32);
    let report = conformance::run(&fixtures("sample"), "echo", |_case| {
        calls.set(calls.get() + 1);
        Outcome::Error(json!({"code": "E-CAPABILITY", "attempt": calls.get()}))
    })
    .expect("discovery succeeds");
    assert!(matches!(
        failure_of(&report, "expected-error"),
        Some(Failure::Nondeterministic(_))
    ));
}

#[test]
fn runner_reports_mismatch_against_expected_tree() {
    let report = conformance::run(&fixtures("failing"), "echo", echo).expect("discovery succeeds");
    match failure_of(&report, "output-mismatch") {
        Some(Failure::Mismatch(diff)) => {
            assert_eq!(diff.missing, ["summary.txt"]);
            assert!(diff.extra.is_empty());
            assert_eq!(diff.changed.len(), 1);
            assert_eq!(diff.changed[0].0, "ir.json");
        }
        other => panic!("expected a mismatch, got {other:?}"),
    }
    let mut extra = FileTree::new();
    extra.insert(
        "ir.json",
        std::fs::read(fixtures("failing/passing/ir.json")).unwrap(),
    );
    extra.insert("stray.txt", "x");
    let report = conformance::run(&fixtures("failing"), "echo", |_| {
        Outcome::Files(extra.clone())
    })
    .expect("discovery succeeds");
    match failure_of(&report, "passing") {
        Some(Failure::Mismatch(diff)) => assert_eq!(diff.extra, ["stray.txt"]),
        other => panic!("expected a mismatch, got {other:?}"),
    }
}

#[test]
fn runner_matches_expected_error_json() {
    let report = conformance::run(&fixtures("failing"), "echo", echo).expect("discovery succeeds");
    assert_eq!(failure_of(&report, "passing"), &None);
    assert_eq!(
        failure_of(&report, "error-mismatch"),
        &Some(Failure::ErrorMismatch {
            expected: json!({"code": "E-CAPABILITY", "capability": "other/v1"}),
            actual: json!({"code": "E-CAPABILITY", "capability": "unsupported/v1"}),
        })
    );
    assert_eq!(
        failure_of(&report, "expected-error-got-files"),
        &Some(Failure::ExpectedError(
            json!({"code": "E-CAPABILITY", "capability": "unsupported/v1"})
        ))
    );
    assert_eq!(
        failure_of(&report, "unexpected-error"),
        &Some(Failure::UnexpectedError(
            json!({"code": "E-CAPABILITY", "capability": "unsupported/v1"})
        ))
    );
}

#[test]
fn case_missing_expected_output_for_target_fails() {
    let report = conformance::run(&fixtures("failing"), "echo", echo).expect("discovery succeeds");
    assert_eq!(
        failure_of(&report, "missing-expected"),
        &Some(Failure::MissingExpected)
    );
    // The same case passes for the target whose expected output exists.
    let report = conformance::run(&fixtures("failing"), "other", echo).expect("discovery succeeds");
    assert_eq!(failure_of(&report, "missing-expected"), &None);
}

#[test]
fn case_without_readme_or_ir_is_reported_as_malformed() {
    let err = conformance::discover(&fixtures("malformed")).expect_err("malformed cases fail");
    match &err {
        DiscoveryError::Malformed(cases) => assert_eq!(
            cases,
            &[
                ("no-ir".to_string(), vec!["ir.json"]),
                ("no-readme".to_string(), vec!["README.md"]),
            ]
        ),
        other => panic!("expected Malformed, got {other:?}"),
    }
    let message = err.to_string();
    assert!(message.contains("no-ir: missing ir.json"), "{message}");
    assert!(
        message.contains("no-readme: missing README.md"),
        "{message}"
    );
    assert!(conformance::run(&fixtures("malformed"), "echo", echo).is_err());
}

#[test]
fn missing_or_empty_root_is_an_error() {
    let missing = fixtures("does-not-exist");
    match conformance::discover(&missing) {
        Err(DiscoveryError::NoRoot(path)) => assert_eq!(path, missing),
        other => panic!("expected NoRoot, got {other:?}"),
    }
    let empty = tempfile::tempdir().unwrap();
    std::fs::write(empty.path().join("README.md"), "not a case\n").unwrap();
    match conformance::discover(empty.path()) {
        Err(err @ DiscoveryError::Empty(_)) => {
            assert!(err.to_string().contains("no conformance cases"), "{err}")
        }
        other => panic!("expected Empty, got {other:?}"),
    }
    let file_root = fixtures("sample/README.md");
    assert!(matches!(
        conformance::discover(&file_root),
        Err(DiscoveryError::NoRoot(_))
    ));
}

#[test]
#[should_panic(expected = "FAIL  output-mismatch")]
fn assert_passed_panics_with_the_table() {
    conformance::run(&fixtures("failing"), "echo", echo)
        .expect("discovery succeeds")
        .assert_passed();
}

#[test]
fn report_table_snapshot() {
    let report = conformance::run(&fixtures("failing"), "echo", echo).expect("discovery succeeds");
    assert!(!report.passed());
    insta::assert_snapshot!(report.table());
}
