#!/bin/sh
# Checks the shape of the bootstrap CI workflow.
set -u
. "$(dirname -- "$0")/../lib.sh"

WF="$REPO_ROOT/.github/workflows/ci.yml"

workflow_exists() {
  [ -f "$WF" ] || fail "$WF does not exist"
}

job_id_is_exactly_ci() {
  # Job ids are the keys indented two spaces under the top-level `jobs:` key.
  jobs=$(awk '/^jobs:/ {in_jobs=1; next} /^[^ #]/ {in_jobs=0} in_jobs && /^  [A-Za-z0-9_-]+:/ {sub(/:.*/, ""); sub(/^  /, ""); print}' "$WF")
  [ "$jobs" = "ci" ] || fail "expected exactly one job 'ci', got: $jobs"
}

triggers_on_pull_request_and_push_to_main() {
  grep -Eq '^  pull_request:' "$WF" || fail "no pull_request trigger"
  grep -Eq '^  push:' "$WF" || fail "no push trigger"
  awk '/^  push:/ {p=1; next} /^  [a-z_]+:/ {p=0} p' "$WF" | grep -Eq 'main' \
    || fail "push trigger is not limited to main"
}

runs_exactly_just_ci() {
  grep -Eq '^ +run: just ci$' "$WF" || fail "no step runs 'just ci'"
}

third_party_actions_are_pinned_to_full_shas() {
  uses=$(grep -E '^ *(- )?uses:' "$WF" || true)
  [ -n "$uses" ] || fail "no actions used"
  printf '%s\n' "$uses" | while IFS= read -r line; do
    printf '%s\n' "$line" | grep -Eq 'uses: [^@ ]+@[0-9a-f]{40} # v[0-9]' \
      || { fail "not pinned to a SHA with a version comment: $line"; exit 1; }
  done
}

just_ci_is_the_last_step_and_the_only_test_or_lint_step() {
  runs=$(grep -E '^ +(- )?run: ' "$WF" | sed -E 's/^ +(- )?run: //')
  last_run=$(printf '%s\n' "$runs" | tail -1)
  [ "$last_run" = "just ci" ] || fail "last run step is '$last_run', not 'just ci'"
  # Nothing follows the `just ci` step: no further steps or keys in the job.
  after=$(awk 'found && NF {print} /^ +run: just ci$/ {found=1}' "$WF")
  [ -z "$after" ] || fail "content after the just ci step: $after"
  others=$(printf '%s\n' "$runs" | sed '$d' | grep -E 'cargo|just|nextest|clippy|fmt|test|lint' || true)
  [ -z "$others" ] || fail "other steps run tests or lints: $others"
}

tools_are_installed_at_exact_versions_matching_bootstrap() {
  tools=$(grep -E '^ +tool: ' "$WF" | sed -E 's/^ +tool: //')
  printf '%s\n' "$tools" | grep -Eq '^just@[0-9]+\.[0-9]+\.[0-9]+,cargo-nextest@[0-9]+\.[0-9]+\.[0-9]+,cargo-llvm-cov@[0-9]+\.[0-9]+\.[0-9]+$' \
    || fail "tools are not pinned to exact versions: $tools"
  for tool in cargo-nextest cargo-llvm-cov; do
    v=$(printf '%s\n' "$tools" | tr ',' '\n' | sed -n "s/^$tool@//p")
    grep -Eq "cargo install --locked $tool --version $v\$" "$REPO_ROOT/justfile" \
      || fail "CI installs $tool $v but just bootstrap does not"
  done
}

run_case workflow_exists
run_case job_id_is_exactly_ci
run_case triggers_on_pull_request_and_push_to_main
run_case runs_exactly_just_ci
run_case third_party_actions_are_pinned_to_full_shas
run_case just_ci_is_the_last_step_and_the_only_test_or_lint_step
run_case tools_are_installed_at_exact_versions_matching_bootstrap
finish
