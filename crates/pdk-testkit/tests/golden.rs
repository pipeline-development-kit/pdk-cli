//! Tests for the golden helpers: byte-exact file-tree comparison and the insta wrapper.

use std::path::Path;

use pdk_testkit::tree::{assert_tree_eq, TreeDiff};
use pdk_testkit::{assert_canonical_json_snapshot, FileTree};
use serde_json::json;

fn tree(files: &[(&str, &str)]) -> FileTree {
    let mut t = FileTree::new();
    for (path, contents) in files {
        t.insert(*path, *contents);
    }
    t
}

#[test]
fn identical_trees_compare_equal() {
    let a = tree(&[("ci.yml", "on: push\n"), ("nested/b.txt", "b")]);
    let diff = FileTree::diff(&a, &a.clone());
    assert!(diff.is_empty());
    assert_eq!(diff, TreeDiff::default());
    assert_tree_eq(&a, &a.clone());
}

#[test]
fn tree_diff_reports_extra_missing_and_changed_files() {
    let expected = tree(&[
        ("same.txt", "same\n"),
        ("gone.txt", "only expected\n"),
        ("ci.yml", "jobs:\n  build:\n    runs-on: linux\n"),
        ("bin.dat", "\u{0}\u{1}"),
    ]);
    let actual = tree(&[
        ("same.txt", "same\n"),
        ("new.txt", "only actual\n"),
        ("ci.yml", "jobs:\n  build:\n    runs-on: macos\n"),
        ("bin.dat", "\u{0}\u{1}\u{2}"),
    ]);
    let diff = FileTree::diff(&expected, &actual);
    assert!(!diff.is_empty());
    assert_eq!(diff.missing, ["gone.txt"]);
    assert_eq!(diff.extra, ["new.txt"]);
    let changed: Vec<&str> = diff.changed.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(changed, ["bin.dat", "ci.yml"]);
    insta::assert_snapshot!(diff.to_string());
}

#[test]
fn trailing_newline_difference_is_a_mismatch() {
    let diff = FileTree::diff(&tree(&[("a.json", "{}")]), &tree(&[("a.json", "{}\n")]));
    assert_eq!(diff.changed.len(), 1);
    assert!(
        diff.changed[0].1.contains("byte 2"),
        "names the offset: {}",
        diff.changed[0].1
    );
}

#[test]
#[should_panic(expected = "changed: a.json")]
fn assert_tree_eq_panics_with_the_diff() {
    assert_tree_eq(&tree(&[("a.json", "{}")]), &tree(&[("a.json", "[]")]));
}

#[test]
fn file_tree_write_then_read_round_trips_and_ignores_empty_directories() {
    let dir = tempfile::tempdir().unwrap();
    let original = tree(&[
        ("top.txt", "top"),
        ("a/b/c.yml", "deep\n"),
        ("a/d.bin", "\u{0}"),
    ]);
    original.write(dir.path()).unwrap();
    std::fs::create_dir_all(dir.path().join("empty/inner")).unwrap();
    let read = FileTree::read(dir.path()).unwrap();
    assert_eq!(read, original);
    let paths: Vec<&str> = read.files().keys().map(String::as_str).collect();
    assert_eq!(paths, ["a/b/c.yml", "a/d.bin", "top.txt"]);
}

#[test]
fn file_tree_reads_a_fixture_directory() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/conformance/sample/basic-echo");
    let read = FileTree::read(&root).unwrap();
    let paths: Vec<&str> = read.files().keys().map(String::as_str).collect();
    assert_eq!(paths, ["README.md", "expected/echo/ir.json", "ir.json"]);
    assert!(FileTree::read(&root.join("missing")).is_err());
}

#[test]
fn assert_canonical_json_snapshot_records_canonical_bytes() {
    assert_canonical_json_snapshot!(json!({
        "b": [3, 1.5, "x"],
        "a": {"z": null, "y": true},
    }));
}

#[test]
fn assert_canonical_json_snapshot_takes_a_snapshot_name() {
    assert_canonical_json_snapshot!("named_canonical_snapshot", json!({"k": "\u{20ac}"}));
}
