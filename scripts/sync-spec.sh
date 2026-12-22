#!/bin/sh
# Vendors the pdk-spec release pinned in spec.lock into vendor/spec/.
#
# Contract (pdk-spec ADR 015, identical in every pdk repository):
# - spec.lock is JSON: {"version": "<semver>", "sha256": "<hex>"}; both null means unpinned.
# - Releases are tags v<version> of pipeline-development-kit/pdk-spec with the asset
#   pdk-spec-<version>.tar.gz, holding schema/ and conformance/ at the archive root.
# - PDK_SPEC_TARBALL, when set, is used instead of downloading (tests set it).
# - On any failure vendor/spec/ is left untouched.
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
sha256=$(printf '%s' "$sha256" | tr 'A-F' 'a-f')
printf '%s\n' "$sha256" | grep -Eq '^[0-9a-f]{64}$' \
  || die "spec.lock: \"sha256\" must be 64 hex characters when pinned (got: ${sha256:-missing})"

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d' ' -f1
  else
    die "neither sha256sum nor shasum is installed"
  fi
}

mkdir -p "$root/vendor"
# Staging lives next to vendor/spec/ so the final move stays on one filesystem.
work=$(mktemp -d "$root/vendor/.sync-spec.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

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

rm -rf "$root/vendor/spec"
mv "$work/spec" "$root/vendor/spec"
echo "vendored pdk-spec $version into vendor/spec/"
