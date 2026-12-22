#!/bin/sh
# Tests for scripts/sync-spec.sh (the spec.lock / sync-spec contract, pdk-spec ADR 015).
# No network: a stub curl that fails the test is first on PATH in every case.
set -u
. "$(dirname -- "$0")/../lib.sh"

FIXTURE="$REPO_ROOT/tests/sync-spec/fixture"

# setup: builds a throwaway repo layout in $WORK with the script, a stale
# vendor/spec/ and a fixture tarball at $WORK/pdk-spec-0.1.0.tar.gz.
setup() {
  WORK=$(new_tmpdir)
  mkdir -p "$WORK/repo/scripts" "$WORK/repo/vendor/spec" "$WORK/bin"
  cp "$REPO_ROOT/scripts/sync-spec.sh" "$WORK/repo/scripts/sync-spec.sh"
  printf 'stale\n' > "$WORK/repo/vendor/spec/STALE"
  TARBALL="$WORK/pdk-spec-0.1.0.tar.gz"
  (cd "$FIXTURE" && COPYFILE_DISABLE=1 tar -cf - schema conformance) | gzip -c > "$TARBALL"
  cat > "$WORK/bin/curl" <<'EOF'
#!/bin/sh
echo "curl must not be called in tests: $*" >&2
exit 97
EOF
  chmod +x "$WORK/bin/curl"
  BEFORE=$(tree_listing "$WORK/repo/vendor/spec")
}

write_lock() {
  printf '%s\n' "$1" > "$WORK/repo/spec.lock"
}

# sync [TARBALL]: runs the script; stdout/stderr go to $WORK/out and $WORK/err.
sync() {
  if [ $# -gt 0 ]; then
    PDK_SPEC_TARBALL="$1" PATH="$WORK/bin:$PATH" sh "$WORK/repo/scripts/sync-spec.sh" \
      > "$WORK/out" 2> "$WORK/err"
  else
    (unset PDK_SPEC_TARBALL; PATH="$WORK/bin:$PATH" sh "$WORK/repo/scripts/sync-spec.sh" \
      > "$WORK/out" 2> "$WORK/err")
  fi
}

assert_vendor_untouched() {
  [ "$(tree_listing "$WORK/repo/vendor/spec")" = "$BEFORE" ] || fail "vendor/spec/ changed"
}

assert_no_curl() {
  if grep -q 'curl must not be called' "$WORK/err"; then fail "curl was called"; fi
}

unpinned_lock_is_a_noop() {
  setup
  write_lock '{"version": null, "sha256": null}'
  sync || fail "expected exit 0, got $? ($(cat "$WORK/err"))"
  [ "$(cat "$WORK/out")" = "spec.lock is unpinned; nothing to sync" ] \
    || fail "unexpected stdout: $(cat "$WORK/out")"
  assert_vendor_untouched
  assert_no_curl
}

half_pinned_lock_fails_and_leaves_vendor_untouched() {
  setup
  write_lock '{"version": "0.1.0", "sha256": null}'
  if sync "$TARBALL"; then fail "expected non-zero exit"; fi
  assert_vendor_untouched
  assert_no_curl
}

missing_tarball_fails_and_leaves_vendor_untouched() {
  setup
  write_lock "{\"version\": \"0.1.0\", \"sha256\": \"$(sha256_of "$TARBALL")\"}"
  if sync "$WORK/does-not-exist.tar.gz"; then fail "expected non-zero exit"; fi
  assert_vendor_untouched
  assert_no_curl
}

checksum_mismatch_fails_and_leaves_vendor_untouched() {
  setup
  wrong=0000000000000000000000000000000000000000000000000000000000000000
  write_lock "{\"version\": \"0.1.0\", \"sha256\": \"$wrong\"}"
  if sync "$TARBALL"; then fail "expected non-zero exit"; fi
  grep -q "$wrong" "$WORK/err" || fail "stderr does not name the expected hash"
  grep -q "$(sha256_of "$TARBALL")" "$WORK/err" || fail "stderr does not name the actual hash"
  assert_vendor_untouched
  assert_no_curl
}

matching_checksum_replaces_vendor_with_archive_contents() {
  setup
  # Multi-line lock with the keys in the other order: the parser must not depend on layout.
  write_lock "{
  \"sha256\": \"$(sha256_of "$TARBALL")\",
  \"version\": \"0.1.0\"
}"
  sync "$TARBALL" || fail "expected exit 0 ($(cat "$WORK/err"))"
  [ ! -e "$WORK/repo/vendor/spec/STALE" ] || fail "stale file survived"
  diff -r "$FIXTURE" "$WORK/repo/vendor/spec" || fail "vendor/spec/ differs from the fixture"
  [ -z "$(find "$WORK/repo/vendor" -name '.sync-spec.*')" ] || fail "temporary directory left behind"
  assert_no_curl
}

run_case unpinned_lock_is_a_noop
run_case half_pinned_lock_fails_and_leaves_vendor_untouched
run_case missing_tarball_fails_and_leaves_vendor_untouched
run_case checksum_mismatch_fails_and_leaves_vendor_untouched
run_case matching_checksum_replaces_vendor_with_archive_contents
finish
