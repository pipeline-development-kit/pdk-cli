# Shared helpers for the shell test suites. POSIX sh; source, do not execute.

TESTS_FAILED=0
TESTS_RUN=0
TESTS_SKIPPED=0

# Absolute path of the repository root.
REPO_ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)

# fail MESSAGE: reports an assertion failure and ends the current case.
# Cases run in a subshell (see run_case), so exit only ends that case.
fail() {
  printf '    assertion failed: %s\n' "$*" >&2
  exit 1
}

# run_case NAME: runs the shell function NAME in a subshell and records the result.
run_case() {
  TESTS_RUN=$((TESTS_RUN + 1))
  # Not inside `if`: the shell ignores set -e in a condition context.
  (set -e; "$1")
  if [ $? -eq 0 ]; then
    printf 'ok     %s\n' "$1"
  else
    printf 'FAILED %s\n' "$1"
    TESTS_FAILED=$((TESTS_FAILED + 1))
  fi
}

# skip_case NAME REASON: records NAME as skipped without running it. Not a failure.
skip_case() {
  TESTS_SKIPPED=$((TESTS_SKIPPED + 1))
  printf 'skip   %s (%s)\n' "$1" "$2"
}

finish() {
  printf '%s: %d run, %d failed, %d skipped\n' "$(basename -- "$0")" "$TESTS_RUN" "$TESTS_FAILED" "$TESTS_SKIPPED"
  [ "$TESTS_FAILED" -eq 0 ]
}

# sha256_of FILE: prints the lowercase hex SHA-256 of FILE.
sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

# tree_listing DIR: prints a stable listing of every path and file hash under DIR.
tree_listing() {
  (
    cd "$1" || exit 1
    find . -print | LC_ALL=C sort | while IFS= read -r p; do
      if [ -f "$p" ]; then
        printf '%s %s\n' "$p" "$(sha256_of "$p")"
      else
        printf '%s\n' "$p"
      fi
    done
  )
}

# All temporary directories live under TEST_TMP, which is removed on exit.
TEST_TMP=$(mktemp -d "${TMPDIR:-/tmp}/pdk-test.XXXXXX")
trap 'rm -rf "$TEST_TMP"' EXIT

# new_tmpdir: prints a fresh temporary directory under TEST_TMP.
new_tmpdir() {
  mktemp -d "$TEST_TMP/case.XXXXXX"
}
