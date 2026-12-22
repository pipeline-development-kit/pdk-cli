#!/bin/sh
# Runs every shell test suite (tests/*/test_*.sh). Exits non-zero if any fails.
set -u
root=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
status=0
for t in "$root"/*/test_*.sh; do
  printf '== %s\n' "${t#"$root"/}"
  sh "$t" || status=1
done
exit "$status"
