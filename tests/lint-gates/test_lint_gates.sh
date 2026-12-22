#!/bin/sh
# Proves the lint gates are active: `just lint` passes on a copy of the tree and
# fails when that copy gains a clippy warning or a rustfmt violation.
# The copy lives at a fixed path under target/ so cargo can reuse its build cache.
set -u
. "$(dirname -- "$0")/../lib.sh"

GATES="$REPO_ROOT/target/lint-gates"
WS="$GATES/ws"
# Dependencies are already fetched by the main build; never touch the network here.
export CARGO_NET_OFFLINE=true
export CARGO_TARGET_DIR="$GATES/target"

copy_tree() {
  rm -rf "$WS"
  mkdir -p "$WS"
  (cd "$REPO_ROOT" && git ls-files -z --cached --others --exclude-standard \
    | xargs -0 sh -c 'for f; do [ -e "$f" ] && printf "%s\n" "$f"; done' sh \
    | tar -cf - -T -) | (cd "$WS" && tar -xf -)
}

lint() {
  (cd "$WS" && just lint) > "$GATES/out" 2>&1
}

clean_tree_passes_lint() {
  copy_tree
  lint || fail "just lint failed on a clean copy: $(tail -20 "$GATES/out")"
}

# needless_return is warn-by-default, so this only fails if `-D warnings` is in force.
# (A deny-by-default lint such as eq_op would fail even without the gate.)
clippy_warning_fails_lint() {
  copy_tree
  cat >> "$WS/crates/pdk-cli/src/main.rs" <<'EOF'

#[allow(dead_code)]
fn lint_gate_probe() -> u32 {
    return 1;
}
EOF
  if lint; then fail "just lint passed despite a clippy warning"; fi
  grep -q 'needless_return' "$GATES/out" || fail "failure was not the clippy lint: $(tail -20 "$GATES/out")"
}

misformatted_source_fails_lint() {
  copy_tree
  printf '\n#[allow(dead_code)]\nfn   lint_gate_probe ( ) {   }\n' >> "$WS/crates/pdk-cli/src/main.rs"
  if lint; then fail "just lint passed despite a rustfmt violation"; fi
  grep -q 'Diff in' "$GATES/out" || fail "failure was not rustfmt: $(tail -20 "$GATES/out")"
}

mkdir -p "$GATES"
run_case clean_tree_passes_lint
run_case clippy_warning_fails_lint
run_case misformatted_source_fails_lint
rm -rf "$WS"
finish
