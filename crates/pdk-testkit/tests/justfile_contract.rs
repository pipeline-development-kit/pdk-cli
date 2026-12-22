//! The justfile recipes that `just ci` runs, checked from the cargo side.
//!
//! The shell suites under `tests/` check the cargo lines of these recipes, but they
//! run inside `sh tests/run.sh`, so they cannot guard that line itself. This test runs
//! under nextest (in `test` and again in `coverage`) and pins every recipe in ci's
//! closure line for line, so `|| true` on, or deletion of, any line fails one side.

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn dump() -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("just")
        .arg("--justfile")
        .arg(root.join("justfile"))
        .args(["--dump", "--dump-format", "json"])
        .output()
        .expect("just is installed (see .github/workflows/ci.yml)");
    assert!(
        output.status.success(),
        "just --dump failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("just --dump prints JSON")
}

/// The recipe's command lines. A line made only of text is one string fragment.
fn body(recipe: &Value) -> Vec<String> {
    recipe["body"]
        .as_array()
        .expect("body is an array")
        .iter()
        .map(|line| {
            let fragments = line.as_array().expect("a line is an array of fragments");
            assert!(
                fragments.iter().all(Value::is_string),
                "interpolation in a gated recipe: {line}"
            );
            fragments.iter().map(|f| f.as_str().unwrap()).collect()
        })
        .collect()
}

fn dependencies(recipe: &Value) -> Vec<&str> {
    recipe["dependencies"]
        .as_array()
        .expect("dependencies is an array")
        .iter()
        .map(|d| {
            assert_eq!(d["arguments"], json!([]), "dependency arguments: {d}");
            d["recipe"].as_str().unwrap()
        })
        .collect()
}

#[test]
fn ci_closure_recipes_are_exact() {
    let dump = dump();
    let expected: [(&str, &[&str], &[&str]); 5] = [
        ("ci", &["lint", "test-all", "coverage"], &[]),
        (
            "lint",
            &[],
            &[
                "cargo fmt --all --check",
                "cargo clippy --workspace --all-targets --locked -- -D warnings",
            ],
        ),
        ("test-all", &["test"], &[]),
        (
            "test",
            &[],
            &[
                "cargo nextest run --workspace --all-targets",
                "sh tests/run.sh",
            ],
        ),
        (
            "coverage",
            &[],
            &["cargo llvm-cov nextest --workspace --all-targets --fail-under-lines 85"],
        ),
    ];
    for (name, deps, lines) in expected {
        let recipe = &dump["recipes"][name];
        assert!(recipe.is_object(), "no recipe {name}");
        assert_eq!(dependencies(recipe), deps, "dependencies of {name}");
        assert_eq!(body(recipe), lines, "body of {name}");
        assert_eq!(recipe["attributes"], json!([]), "attributes of {name}");
        assert_eq!(recipe["parameters"], json!([]), "parameters of {name}");
        assert_eq!(
            recipe["shebang"],
            json!(false),
            "{name} is a shebang recipe"
        );
        // `priors` counts the dependencies that run before the recipe; any others
        // would be subsequent dependencies (`&& recipe`).
        assert_eq!(
            recipe["priors"],
            json!(deps.len()),
            "{name} has subsequent dependencies"
        );
    }
}

/// Every line must fail the recipe when its command fails: sh -eu, and no setting that
/// changes how lines run.
#[test]
fn justfile_settings_keep_failures_fatal() {
    let settings = &dump()["settings"];
    assert_eq!(
        settings["shell"],
        json!({"command": "sh", "arguments": ["-eu", "-c"]})
    );
    for flag in ["positional_arguments", "lazy", "no_exit_message"] {
        assert_eq!(settings[flag], json!(false), "setting {flag}");
    }
}
