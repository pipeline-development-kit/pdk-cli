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

ci_runs_lint_then_test_all_then_coverage() {
  [ "$(deps ci)" = "lint test-all coverage" ] || fail "ci depends on '$(deps ci)', expected 'lint test-all coverage'"
  body=$(J --show ci | sed -n '/^ci:/,$p' | sed 1d | grep -v '^[[:space:]]*$' || true)
  [ -z "$body" ] || fail "ci has its own commands, expected only dependencies: $body"
}

# body RECIPE: prints the recipe's command lines, without its doc comment and header.
body() {
  J --show "$1" | grep -v '^#' | sed 1d
}

# The recipes in ci's closure are pinned line for line, so a suffix such as
# `|| true` or a deleted line fails here. crates/pdk-testkit/tests/justfile_contract.rs
# checks the same from the cargo side.
gated_recipe_bodies_are_exact() {
  [ "$(body test)" = "$(printf '    cargo nextest run --workspace --all-targets\n    sh tests/run.sh')" ] \
    || fail "test body: $(body test)"
  [ "$(body lint)" = "$(printf '    cargo fmt --all --check\n    cargo clippy --workspace --all-targets --locked -- -D warnings')" ] \
    || fail "lint body: $(body lint)"
  [ "$(body coverage)" = '    cargo llvm-cov nextest --workspace --all-targets --fail-under-lines 85' ] \
    || fail "coverage body: $(body coverage)"
  for r in ci test-all; do
    [ -z "$(body "$r")" ] || fail "$r has commands: $(body "$r")"
  done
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
  printf '%s\n' "$show" | grep -Eq 'git --no-pager diff( |$)' || fail "golden does not run git --no-pager diff: $show"
  if printf '%s\n' "$show" | grep -q -- '--stat'; then fail "golden prints only --stat: $show"; fi
  # A pager would block or truncate the output; every git diff must bypass it.
  if printf '%s\n' "$show" | grep -Eq 'git diff'; then fail "golden runs git diff through the pager: $show"; fi
}

bootstrap_pins_cargo_nextest_to_an_exact_version() {
  J --show bootstrap | grep -Eq 'cargo install --locked cargo-nextest --version [0-9]+\.[0-9]+\.[0-9]+$' \
    || fail "bootstrap does not pin cargo-nextest: $(J --show bootstrap)"
}

# Runs the recipe on a copy of the tree, offline: the fake curl fails the case if
# called, and PDK_SPEC_TARBALL points nowhere. Whether spec.lock is pinned or not,
# the script's own message proves the recipe called it, and nothing is fetched or
# rewritten in the real repository.
sync_spec_recipe_calls_the_script() {
  work=$(new_tmpdir)
  mkdir -p "$work/repo/scripts" "$work/bin"
  cp "$REPO_ROOT/justfile" "$REPO_ROOT/spec.lock" "$work/repo/"
  cp "$REPO_ROOT/scripts/sync-spec.sh" "$work/repo/scripts/"
  printf '#!/bin/sh\necho "curl must not be called" >&2\nexit 97\n' > "$work/bin/curl"
  chmod +x "$work/bin/curl"
  missing="$work/no-such-tarball.tar.gz"
  out=$(PDK_SPEC_TARBALL="$missing" PATH="$work/bin:$PATH" \
    just --justfile "$work/repo/justfile" --working-directory "$work/repo" sync-spec 2>&1) || true
  if printf '%s\n' "$out" | grep -q 'curl must not be called'; then fail "curl was called: $out"; fi
  printf '%s\n' "$out" | grep -Fxq -e 'spec.lock is unpinned; nothing to sync' \
    -e "sync-spec: PDK_SPEC_TARBALL does not exist: $missing" \
    || fail "just sync-spec did not run scripts/sync-spec.sh: $out"
}

run_case standard_recipes_exist
run_case gated_recipe_bodies_are_exact
run_case ci_runs_lint_then_test_all_then_coverage
run_case ci_never_runs_bootstrap
run_case lint_denies_warnings_and_checks_formatting
run_case golden_prints_the_full_diff
run_case bootstrap_pins_cargo_nextest_to_an_exact_version
run_case sync_spec_recipe_calls_the_script
finish
