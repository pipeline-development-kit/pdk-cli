#!/bin/sh
# Checks repository-level files required by WP-01.
set -u
. "$(dirname -- "$0")/../lib.sh"

license_is_apache_2_0() {
  f="$REPO_ROOT/LICENSE"
  [ -f "$f" ] || fail "LICENSE missing"
  grep -q '^ *Apache License$' "$f" || fail "not the Apache License"
  grep -q '^ *Version 2.0, January 2004$' "$f" || fail "not version 2.0"
  grep -q 'END OF TERMS AND CONDITIONS' "$f" || fail "licence text incomplete"
}

spec_lock_is_committed_unpinned() {
  f="$REPO_ROOT/spec.lock"
  [ -f "$f" ] || fail "spec.lock missing"
  flat=$(tr -d ' \t\n\r' < "$f")
  case "$flat" in
    '{"version":null,"sha256":null}') ;;
    *) fail "spec.lock is not unpinned: $flat" ;;
  esac
}

toolchain_is_pinned_to_an_exact_stable_version() {
  f="$REPO_ROOT/rust-toolchain.toml"
  [ -f "$f" ] || fail "rust-toolchain.toml missing"
  grep -Eq '^channel = "[0-9]+\.[0-9]+\.[0-9]+"$' "$f" || fail "channel is not an exact version"
}

gitignore_covers_pending_snapshots_and_sync_spec_staging() {
  f="$REPO_ROOT/.gitignore"
  grep -Fxq '*.snap.new' "$f" || fail ".gitignore lacks *.snap.new"
  grep -Fxq '/vendor/.sync-spec.*' "$f" || fail ".gitignore lacks /vendor/.sync-spec.*"
}

run_case license_is_apache_2_0
run_case spec_lock_is_committed_unpinned
run_case toolchain_is_pinned_to_an_exact_stable_version
run_case gitignore_covers_pending_snapshots_and_sync_spec_staging
finish
