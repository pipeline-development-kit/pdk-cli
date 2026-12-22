#!/bin/sh
# Vendors the pdk-spec release pinned in spec.lock into vendor/spec/.
#
# Contract (pdk-spec ADR 015, identical in every pdk repository):
# - spec.lock is JSON: {"version": "<semver>", "sha256": "<lowercase hex>"}; both null
#   means unpinned; one null without the other is an error.
# - Releases are tags v<version> of pipeline-development-kit/pdk-spec with the asset
#   pdk-spec-<version>.tar.gz, holding schema/ and conformance/ at the archive root.
# - PDK_SPEC_TARBALL, when set, is used instead of downloading (tests set it).
# - On any failure or interruption vendor/spec/ is left as it was: the new tree is staged
#   in vendor/.sync-spec.*, the old tree is renamed aside, the new one renamed in, and
#   the old one restored if that second rename fails.
#
# Portable POSIX sh: needs curl (only when downloading), sha256sum or shasum, tar, gzip.
set -eu

REPO="pipeline-development-kit/pdk-spec"
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
lock="$root/spec.lock"

die() {
  printf 'sync-spec: %s\n' "$*" >&2
  exit 1
}

[ -f "$lock" ] || die "spec.lock not found at $lock"

# Flatten the lock to one line so the field parsing does not depend on layout.
flat=$(tr -d '\n\r' < "$lock")

# field NAME: prints the string value of NAME, "null" for a JSON null, or nothing.
field() {
  printf '%s' "$flat" | sed -n \
    -e "s/.*\"$1\"[[:space:]]*:[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" \
    -e "t" \
    -e "s/.*\"$1\"[[:space:]]*:[[:space:]]*null.*/null/p"
}

version=$(field version)
sha256=$(field sha256)

if [ "$version" = null ] && [ "$sha256" = null ]; then
  echo "spec.lock is unpinned; nothing to sync"
  exit 0
fi

printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$' \
  || die "spec.lock: \"version\" must be a semver string when pinned (got: ${version:-missing})"
printf '%s\n' "$sha256" | grep -Eq '^[0-9a-f]{64}$' \
  || die "spec.lock: \"sha256\" must be 64 lowercase hex characters when pinned (got: ${sha256:-missing})"

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    die "neither sha256sum nor shasum is installed"
  fi
}

vendor="$root/vendor"
work=
old=

# cleanup: puts the previous vendor/spec/ back if a swap was interrupted, then
# removes the staging directory.
cleanup() {
  if [ -n "$old" ] && [ -d "$old" ] && [ ! -e "$vendor/spec" ]; then
    mv "$old" "$vendor/spec" || {
      printf 'sync-spec: could not restore vendor/spec/; previous contents are in %s\n' "$old" >&2
      work=
    }
  fi
  if [ -n "$work" ]; then rm -rf "$work"; fi
}
trap cleanup EXIT
trap 'printf "sync-spec: interrupted\n" >&2; cleanup; trap - EXIT; exit 130' INT TERM

mkdir -p "$vendor"
# Staging lives inside vendor/ so both renames of the swap stay on one filesystem.
work=$(mktemp -d "$vendor/.sync-spec.XXXXXX")

if [ -n "${PDK_SPEC_TARBALL:-}" ]; then
  [ -f "$PDK_SPEC_TARBALL" ] || die "PDK_SPEC_TARBALL does not exist: $PDK_SPEC_TARBALL"
  tarball="$PDK_SPEC_TARBALL"
else
  url="https://github.com/$REPO/releases/download/v$version/pdk-spec-$version.tar.gz"
  tarball="$work/pdk-spec-$version.tar.gz"
  curl -fsSL --retry 3 -o "$tarball" "$url" || die "download failed: $url"
fi

actual=$(sha256_of "$tarball")
[ "$actual" = "$sha256" ] \
  || die "checksum mismatch for pdk-spec $version: spec.lock expects $sha256, tarball is $actual"

mkdir "$work/spec"
gzip -dc "$tarball" | (cd "$work/spec" && tar -xf -) || die "could not extract $tarball"
[ -d "$work/spec/schema" ] && [ -d "$work/spec/conformance" ] \
  || die "archive must contain schema/ and conformance/ at its root"

# Swap: move the old tree aside, move the new one in, and only then delete the
# old one. If the second rename fails, the old tree goes back.
old="$work/old"
if [ -e "$vendor/spec" ]; then
  mv "$vendor/spec" "$old" || die "could not move the existing vendor/spec/ aside"
fi
if ! mv "$work/spec" "$vendor/spec"; then
  if [ -d "$old" ]; then
    mv "$old" "$vendor/spec" || {
      work=
      die "could not move the new spec into vendor/spec/ and could not restore the previous contents from $old"
    }
  fi
  die "could not move the new spec into vendor/spec/; restored the previous contents"
fi
rm -rf "$old" || printf 'sync-spec: warning: could not remove the previous contents at %s\n' "$old" >&2
echo "vendored pdk-spec $version into vendor/spec/"
