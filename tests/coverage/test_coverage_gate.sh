#!/bin/sh
# Contract tests for the coverage gate (pdk spec, "Coverage and quality gates":
# 85% line coverage for the Rust workspace, enforced by cargo-llvm-cov in CI).
set -u
. "$(dirname -- "$0")/../lib.sh"

J() {
  just --justfile "$REPO_ROOT/justfile" --working-directory "$REPO_ROOT" "$@"
}

# deps RECIPE: prints the recipe's direct dependencies, space separated, in order.
deps() {
  J --show "$1" | grep -E "^@?$1( |:)" | sed -E 's/^[^:]*:[[:space:]]*//'
}

coverage_recipe_exists() {
  case " $(J --summary) " in
    *" coverage "*) ;;
    *) fail "no coverage recipe" ;;
  esac
}

ci_includes_the_coverage_gate() {
  case " $(deps ci) " in
    *" coverage "*) ;;
    *) fail "ci does not depend on coverage: '$(deps ci)'" ;;
  esac
}

# The whole recipe is pinned: a suffix such as `|| true` or a second
# `--fail-under-lines 0` would defeat the gate.
coverage_enforces_85_percent_line_floor_for_workspace() {
  body=$(J --show coverage | grep -v '^#' | sed 1d)
  expected='    cargo llvm-cov nextest --workspace --all-targets --fail-under-lines 85'
  [ "$body" = "$expected" ] || fail "coverage recipe body is not exactly '$expected': $body"
}

# new_tiny_workspace DIR COVERED: writes a one-crate workspace with the repository's
# justfile and toolchain. COVERED=all makes the test call every function; COVERED=some
# leaves most lines unexecuted (well under 85%).
new_tiny_workspace() {
  mkdir -p "$1/tiny/src"
  cp "$REPO_ROOT/justfile" "$REPO_ROOT/rust-toolchain.toml" "$1/"
  printf '[workspace]\nresolver = "2"\nmembers = ["tiny"]\n' > "$1/Cargo.toml"
  printf '[package]\nname = "tiny"\nversion = "0.0.0"\nedition = "2021"\npublish = false\n' > "$1/tiny/Cargo.toml"
  {
    printf 'pub fn covered() -> u32 {\n    1\n}\n\n'
    printf 'pub fn rarely(x: u32) -> u32 {\n'
    i=0
    while [ "$i" -lt 30 ]; do
      printf '    let x = x.wrapping_mul(3).wrapping_add(%d);\n' "$i"
      i=$((i + 1))
    done
    printf '    x\n}\n\n'
    printf '#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {\n        assert_eq!(super::covered(), 1);\n'
    if [ "$2" = all ]; then
      printf '        assert!(super::rarely(1) > 0 || super::rarely(1) == 0);\n'
    fi
    printf '    }\n}\n'
  } > "$1/tiny/src/lib.rs"
}

# run_coverage DIR: runs `just coverage` in DIR offline, with its own target directory.
run_coverage() {
  # Plain output: CI sets CARGO_TERM_COLOR=always, which the checks below cannot read.
  CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$1/target" CARGO_TERM_COLOR=never NO_COLOR=1 \
    just --justfile "$1/justfile" --working-directory "$1" coverage 2>&1
}

# Behavioural check of the gate: the recipe passes on a fully covered crate (so the
# toolchain works) and fails on the same crate with most lines unexecuted.
coverage_gate_fails_below_the_floor() {
  work=$(new_tmpdir)
  new_tiny_workspace "$work/full" all
  out=$(run_coverage "$work/full") || fail "coverage failed on a fully covered crate: $out"
  new_tiny_workspace "$work/low" some
  if out=$(run_coverage "$work/low"); then
    fail "coverage passed on a crate below the floor: $out"
  fi
  # cargo-llvm-cov prints no message when the floor fails: the tests passed and the
  # report was printed, and only then did the recipe fail.
  printf '%s\n' "$out" | grep -q '1 test run: 1 passed' \
    && printf '%s\n' "$out" | grep -Eq '^TOTAL ' \
    && printf '%s\n' "$out" | grep -q 'recipe `coverage` failed' \
    || fail "coverage failed, but not because of the line floor: $out"
}

bootstrap_pins_cargo_llvm_cov_to_an_exact_version() {
  J --show bootstrap | grep -Eq 'cargo install --locked cargo-llvm-cov --version [0-9]+\.[0-9]+\.[0-9]+$' \
    || fail "bootstrap does not pin cargo-llvm-cov: $(J --show bootstrap)"
}

rust_toolchain_includes_llvm_tools() {
  grep -Eq '^components = \[.*"llvm-tools-preview".*\]$' "$REPO_ROOT/rust-toolchain.toml" \
    || fail "rust-toolchain.toml lacks the llvm-tools-preview component"
}

run_case coverage_recipe_exists
run_case ci_includes_the_coverage_gate
run_case coverage_enforces_85_percent_line_floor_for_workspace
run_case coverage_gate_fails_below_the_floor
run_case bootstrap_pins_cargo_llvm_cov_to_an_exact_version
run_case rust_toolchain_includes_llvm_tools
finish
