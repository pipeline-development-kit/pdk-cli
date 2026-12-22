#!/bin/sh
# Contract tests for the justfile (pdk spec, "Standard commands").
set -u
. "$(dirname -- "$0")/../lib.sh"

J() {
  just --justfile "$REPO_ROOT/justfile" --working-directory "$REPO_ROOT" "$@"
}

# deps RECIPE: prints the recipe's direct dependencies, space separated, in order.
deps() {
  J --show "$1" | grep -E "^@?$1( |:)" | sed -E 's/^[^:]*:[[:space:]]*//'
}

# closure RECIPE: prints every recipe RECIPE depends on, transitively, one per line.
closure() {
  for d in $(deps "$1"); do
    printf '%s\n' "$d"
    closure "$d"
  done
}

standard_recipes_exist() {
  have=" $(J --summary) "
  for r in bootstrap test test-all golden e2e mutants lint ci sync-spec; do
    case "$have" in
      *" $r "*) ;;
      *) fail "missing recipe: $r (have:$have)" ;;
    esac
  done
}

ci_runs_lint_then_test_all() {
  [ "$(deps ci)" = "lint test-all" ] || fail "ci depends on '$(deps ci)', expected 'lint test-all'"
  body=$(J --show ci | sed -n '/^ci:/,$p' | sed 1d | grep -v '^[[:space:]]*$' || true)
  [ -z "$body" ] || fail "ci has its own commands, expected only dependencies: $body"
}

ci_never_runs_bootstrap() {
  if closure ci | grep -qx bootstrap; then fail "ci depends on bootstrap"; fi
  if J --show ci | grep -q bootstrap; then fail "ci mentions bootstrap"; fi
}

lint_denies_warnings_and_checks_formatting() {
  show=$(J --show lint)
  printf '%s\n' "$show" | grep -Eq 'cargo clippy .*-- -D warnings' || fail "lint lacks clippy -D warnings: $show"
  printf '%s\n' "$show" | grep -Eq 'cargo fmt .*--check' || fail "lint lacks cargo fmt --check: $show"
}

golden_prints_the_full_diff() {
  show=$(J --show golden)
  printf '%s\n' "$show" | grep -Eq 'git diff( |$)' || fail "golden does not run git diff: $show"
  if printf '%s\n' "$show" | grep -q -- '--stat'; then fail "golden prints only --stat: $show"; fi
}

bootstrap_pins_cargo_nextest_to_an_exact_version() {
  J --show bootstrap | grep -Eq 'cargo install --locked cargo-nextest --version [0-9]+\.[0-9]+\.[0-9]+$' \
    || fail "bootstrap does not pin cargo-nextest: $(J --show bootstrap)"
}

sync_spec_recipe_calls_the_script() {
  # The committed spec.lock is unpinned, so the real script prints its no-op message.
  out=$(J sync-spec 2>&1) || fail "just sync-spec failed: $out"
  printf '%s\n' "$out" | grep -Fxq 'spec.lock is unpinned; nothing to sync' \
    || fail "just sync-spec did not run scripts/sync-spec.sh: $out"
}

run_case standard_recipes_exist
run_case ci_runs_lint_then_test_all
run_case ci_never_runs_bootstrap
run_case lint_denies_warnings_and_checks_formatting
run_case golden_prints_the_full_diff
run_case bootstrap_pins_cargo_nextest_to_an_exact_version
run_case sync_spec_recipe_calls_the_script
finish
