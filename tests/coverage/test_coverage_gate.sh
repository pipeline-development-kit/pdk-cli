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

coverage_enforces_85_percent_line_floor_for_workspace() {
  show=$(J --show coverage)
  printf '%s\n' "$show" | grep -Eq '^[[:space:]]+cargo llvm-cov( .*)? --workspace( |$)' \
    || fail "coverage does not run cargo llvm-cov over the workspace: $show"
  printf '%s\n' "$show" | grep -Eq -- '--fail-under-lines 85( |$)' \
    || fail "coverage lacks --fail-under-lines 85: $show"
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
run_case bootstrap_pins_cargo_llvm_cov_to_an_exact_version
run_case rust_toolchain_includes_llvm_tools
finish
