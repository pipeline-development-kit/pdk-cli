# Standard recipes (pdk spec, "Standard commands"). `just ci` runs exactly what CI runs.

set shell := ["sh", "-eu", "-c"]

# List the recipes.
default:
    @just --list

# Install the tools the other recipes need (the Rust toolchain itself comes from rust-toolchain.toml).
bootstrap:
    cargo install --locked cargo-nextest

# Run the unit, snapshot and shell tests.
test:
    cargo nextest run --workspace --all-targets
    sh tests/run.sh

# Run everything. There is no affected-only filter yet, so this is the same as `test`.
test-all: test

# Re-record insta snapshots and show what changed. Never run in CI.
golden:
    INSTA_UPDATE=always INSTA_FORCE_PASS=1 cargo nextest run --workspace --all-targets
    git status --short -- '*.snap'
    git diff --stat -- '*.snap'

# Parity and act smoke tests.
e2e:
    @echo "e2e: nothing to run yet (no parity or act suites in pdk-cli)"

# cargo-mutants on the analysis and policy crates.
mutants:
    @echo "mutants: nothing to run yet (pdk-analysis and pdk-policy do not exist yet)"

# rustfmt and clippy gates. eslint does not apply: there is no TypeScript here.
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings

# Exactly what CI runs, in the same order.
ci: lint test-all

# Vendor the pdk-spec release pinned in spec.lock into vendor/spec/.
sync-spec:
    sh scripts/sync-spec.sh
