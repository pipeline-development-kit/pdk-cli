#!/bin/sh
# Tests for scripts/sync-spec.sh (the spec.lock / sync-spec contract, pdk-spec ADR 015).
# No network: a fake curl is first on PATH in every case. It records its arguments
# and, unless a case says otherwise, fails the case if it is called at all.
set -u
. "$(dirname -- "$0")/../lib.sh"

FIXTURE="$REPO_ROOT/tests/sync-spec/fixture"
VERSION=0.1.0
URL="https://github.com/pipeline-development-kit/pdk-spec/releases/download/v$VERSION/pdk-spec-$VERSION.tar.gz"

# make_tarball OUT DIR...: archives the named fixture directories at the archive root.
make_tarball() {
  out=$1
  shift
  (cd "$FIXTURE" && COPYFILE_DISABLE=1 tar -cf - "$@") | gzip -c > "$out"
}

# setup: builds a throwaway repo layout in $WORK/repo with the script, a
# pre-existing vendor/spec/ and a fixture tarball at $TARBALL.
setup() {
  WORK=$(new_tmpdir)
  mkdir -p "$WORK/repo/scripts" "$WORK/repo/vendor/spec/nested" "$WORK/bin"
  cp "$REPO_ROOT/scripts/sync-spec.sh" "$WORK/repo/scripts/sync-spec.sh"
  printf 'stale\n' > "$WORK/repo/vendor/spec/STALE"
  printf 'old\n' > "$WORK/repo/vendor/spec/nested/OLD"
  TARBALL="$WORK/pdk-spec-$VERSION.tar.gz"
  make_tarball "$TARBALL" schema conformance
  printf 'forbid\n' > "$WORK/curl.mode"
  cat > "$WORK/bin/curl" <<EOF
#!/bin/sh
printf '%s\n' "\$@" > "$WORK/curl.args"
case "\$(cat "$WORK/curl.mode")" in
  copy)
    out=
    while [ \$# -gt 0 ]; do
      [ "\$1" = -o ] && { out=\$2; shift; }
      shift
    done
    cp "$TARBALL" "\$out"
    ;;
  fail)
    echo "curl: (22) The requested URL returned error: 404" >&2
    exit 22
    ;;
  *)
    echo "curl must not be called in this case" >&2
    exit 97
    ;;
esac
EOF
  chmod +x "$WORK/bin/curl"
  BEFORE=$(tree_listing "$WORK/repo/vendor/spec")
}

write_lock() {
  printf '%s\n' "$1" > "$WORK/repo/spec.lock"
}

pin() {
  write_lock "{\"version\": \"$1\", \"sha256\": \"$2\"}"
}

# sync [TARBALL]: runs the script with PDK_SPEC_TARBALL=TARBALL, or with it unset.
# Sets STATUS; stdout and stderr go to $WORK/out and $WORK/err.
sync() {
  if [ $# -gt 0 ]; then
    PDK_SPEC_TARBALL="$1" PATH="$WORK/bin:$PATH" sh "$WORK/repo/scripts/sync-spec.sh" \
      > "$WORK/out" 2> "$WORK/err"
  else
    (unset PDK_SPEC_TARBALL; PATH="$WORK/bin:$PATH" sh "$WORK/repo/scripts/sync-spec.sh" \
      > "$WORK/out" 2> "$WORK/err")
  fi && STATUS=0 || STATUS=$?
}

assert_ok() {
  [ "$STATUS" -eq 0 ] || fail "expected exit 0, got $STATUS: $(cat "$WORK/err")"
}

assert_failed() {
  [ "$STATUS" -ne 0 ] || fail "expected a non-zero exit, got 0: $(cat "$WORK/out")"
}

assert_stderr() {
  grep -Fq -- "$1" "$WORK/err" || fail "stderr lacks '$1': $(cat "$WORK/err")"
}

assert_vendor_untouched() {
  [ "$(tree_listing "$WORK/repo/vendor/spec")" = "$BEFORE" ] || fail "vendor/spec/ changed"
}

assert_vendor_is_fixture() {
  diff -r "$FIXTURE" "$WORK/repo/vendor/spec" >&2 || fail "vendor/spec/ differs from the fixture"
}

assert_no_staging_left() {
  leftovers=$(cd "$WORK/repo/vendor" && ls -A | grep -vx spec || true)
  [ -z "$leftovers" ] || fail "left behind in vendor/: $leftovers"
}

assert_no_curl() {
  [ ! -e "$WORK/curl.args" ] || fail "curl was called: $(tr '\n' ' ' < "$WORK/curl.args")"
}

assert_curl_fetched_release_url() {
  [ -e "$WORK/curl.args" ] || fail "curl was not called"
  grep -Fxq -- "$URL" "$WORK/curl.args" || fail "curl did not fetch $URL: $(tr '\n' ' ' < "$WORK/curl.args")"
}

# assert_rejected MESSAGE: non-zero exit with MESSAGE on stderr, nothing changed, no download.
assert_rejected() {
  assert_failed
  assert_stderr "$1"
  assert_vendor_untouched
  assert_no_staging_left
  assert_no_curl
}

# --- lock states ------------------------------------------------------------

unpinned_lock_is_a_noop() {
  setup
  write_lock '{"version": null, "sha256": null}'
  sync
  assert_ok
  [ "$(cat "$WORK/out")" = "spec.lock is unpinned; nothing to sync" ] \
    || fail "unexpected stdout: $(cat "$WORK/out")"
  assert_vendor_untouched
  assert_no_curl
}

half_pinned_lock_without_sha_fails() {
  setup
  write_lock "{\"version\": \"$VERSION\", \"sha256\": null}"
  sync "$TARBALL"
  assert_rejected 'spec.lock: "sha256" must be 64 lowercase hex characters when pinned (got: null)'
}

half_pinned_lock_without_version_fails() {
  setup
  write_lock "{\"version\": null, \"sha256\": \"$(sha256_of "$TARBALL")\"}"
  sync "$TARBALL"
  assert_rejected 'spec.lock: "version" must be a semver string when pinned (got: null)'
}

malformed_version_is_rejected() {
  setup
  pin 0.1 "$(sha256_of "$TARBALL")"
  sync "$TARBALL"
  assert_rejected 'spec.lock: "version" must be a semver string when pinned (got: 0.1)'
}

wrong_length_sha256_is_rejected() {
  setup
  short=$(sha256_of "$TARBALL" | cut -c2-)
  pin "$VERSION" "$short"
  sync "$TARBALL"
  assert_rejected "spec.lock: \"sha256\" must be 64 lowercase hex characters when pinned (got: $short)"
}

uppercase_sha256_is_rejected() {
  setup
  upper=$(sha256_of "$TARBALL" | tr 'a-f' 'A-F')
  pin "$VERSION" "$upper"
  sync "$TARBALL"
  assert_rejected "spec.lock: \"sha256\" must be 64 lowercase hex characters when pinned (got: $upper)"
}

# --- tarball source ---------------------------------------------------------

missing_tarball_fails_and_leaves_vendor_untouched() {
  setup
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync "$WORK/does-not-exist.tar.gz"
  assert_rejected "sync-spec: PDK_SPEC_TARBALL does not exist: $WORK/does-not-exist.tar.gz"
}

failed_download_fails_and_leaves_vendor_untouched() {
  setup
  printf 'fail\n' > "$WORK/curl.mode"
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync
  assert_failed
  assert_stderr "sync-spec: download failed: $URL"
  assert_vendor_untouched
  assert_no_staging_left
  assert_curl_fetched_release_url
}

download_vendors_the_release_asset() {
  setup
  printf 'copy\n' > "$WORK/curl.mode"
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync
  assert_ok
  assert_curl_fetched_release_url
  assert_vendor_is_fixture
  assert_no_staging_left
}

# --- verification -----------------------------------------------------------

checksum_mismatch_fails_and_leaves_vendor_untouched() {
  setup
  wrong=0000000000000000000000000000000000000000000000000000000000000000
  pin "$VERSION" "$wrong"
  sync "$TARBALL"
  assert_rejected "sync-spec: checksum mismatch for pdk-spec $VERSION: spec.lock expects $wrong, tarball is $(sha256_of "$TARBALL")"
}

archive_without_conformance_is_rejected() {
  setup
  make_tarball "$WORK/no-conformance.tar.gz" schema
  pin "$VERSION" "$(sha256_of "$WORK/no-conformance.tar.gz")"
  sync "$WORK/no-conformance.tar.gz"
  assert_rejected 'sync-spec: archive must contain schema/ and conformance/ at its root'
}

archive_without_schema_is_rejected() {
  setup
  make_tarball "$WORK/no-schema.tar.gz" conformance
  pin "$VERSION" "$(sha256_of "$WORK/no-schema.tar.gz")"
  sync "$WORK/no-schema.tar.gz"
  assert_rejected 'sync-spec: archive must contain schema/ and conformance/ at its root'
}

# --- replacing vendor/spec/ -------------------------------------------------

matching_checksum_replaces_vendor_with_archive_contents() {
  setup
  # Multi-line lock with the keys in the other order: the parser must not depend on layout.
  write_lock "{
  \"sha256\": \"$(sha256_of "$TARBALL")\",
  \"version\": \"$VERSION\"
}"
  sync "$TARBALL"
  assert_ok
  assert_vendor_is_fixture
  assert_no_staging_left
  assert_no_curl
}

missing_vendor_spec_is_created() {
  setup
  rm -rf "$WORK/repo/vendor"
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync "$TARBALL"
  assert_ok
  assert_vendor_is_fixture
  assert_no_staging_left
}

# fake_mv MODE: puts an mv on PATH whose first move onto vendor/spec fails. With
# MODE "term" it first sends SIGTERM to the script; with "int" it sends SIGINT to
# the script and then to itself, as a Ctrl-C to the process group would.
# Later moves are real.
fake_mv() {
  real_mv=$(command -v mv)
  cat > "$WORK/bin/mv" <<EOF
#!/bin/sh
for last; do :; done
case "\$last" in
  */vendor/spec)
    if [ ! -e "$WORK/mv.tripped" ]; then
      : > "$WORK/mv.tripped"
      case "$1" in
        term) kill -TERM "\$PPID" ;;
        int) kill -INT "\$PPID"; trap - INT; kill -INT \$\$ ;;
      esac
      echo "mv: simulated failure moving onto \$last" >&2
      exit 1
    fi
    ;;
esac
exec "$real_mv" "\$@"
EOF
  chmod +x "$WORK/bin/mv"
}

failed_swap_restores_previous_vendor_spec() {
  setup
  fake_mv fail
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync "$TARBALL"
  [ -e "$WORK/mv.tripped" ] || fail "the swap was never attempted"
  assert_failed
  assert_stderr 'sync-spec: could not move the new spec into vendor/spec/; restored the previous contents'
  assert_vendor_untouched
  assert_no_staging_left
}

# signal_during_swap MODE STATUS: the swap is interrupted; the old tree comes back.
signal_during_swap() {
  setup
  fake_mv "$1"
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync "$TARBALL"
  [ -e "$WORK/mv.tripped" ] || fail "the swap was never attempted"
  [ "$STATUS" -eq "$2" ] || fail "expected exit $2, got $STATUS: $(cat "$WORK/err")"
  assert_stderr 'sync-spec: interrupted'
  assert_vendor_untouched
  assert_no_staging_left
}

sigint_during_swap_restores_previous_vendor_spec_and_exits_130() {
  signal_during_swap int 130
}

sigterm_during_swap_restores_previous_vendor_spec_and_exits_143() {
  signal_during_swap term 143
}

# The old tree cannot be fully deleted after the swap (a read-only directory in
# it). The new tree is in place, so the script must still exit 0 and only warn.
undeletable_old_tree_still_succeeds_with_a_warning() {
  setup
  mkdir -p "$WORK/repo/vendor/spec/locked"
  printf 'x\n' > "$WORK/repo/vendor/spec/locked/FILE"
  chmod a-w "$WORK/repo/vendor/spec/locked"
  pin "$VERSION" "$(sha256_of "$TARBALL")"
  sync "$TARBALL"
  chmod -R u+w "$WORK/repo/vendor"
  assert_ok
  assert_stderr 'sync-spec: warning: could not remove'
  assert_vendor_is_fixture
}

run_case unpinned_lock_is_a_noop
run_case half_pinned_lock_without_sha_fails
run_case half_pinned_lock_without_version_fails
run_case malformed_version_is_rejected
run_case wrong_length_sha256_is_rejected
run_case uppercase_sha256_is_rejected
run_case missing_tarball_fails_and_leaves_vendor_untouched
run_case failed_download_fails_and_leaves_vendor_untouched
run_case download_vendors_the_release_asset
run_case checksum_mismatch_fails_and_leaves_vendor_untouched
run_case archive_without_conformance_is_rejected
run_case archive_without_schema_is_rejected
run_case matching_checksum_replaces_vendor_with_archive_contents
run_case missing_vendor_spec_is_created
run_case failed_swap_restores_previous_vendor_spec
run_case sigint_during_swap_restores_previous_vendor_spec_and_exits_130
run_case sigterm_during_swap_restores_previous_vendor_spec_and_exits_143
if [ "$(id -u)" -eq 0 ]; then
  skip_case undeletable_old_tree_still_succeeds_with_a_warning "running as root, which can delete read-only directories"
else
  run_case undeletable_old_tree_still_succeeds_with_a_warning
fi
finish
