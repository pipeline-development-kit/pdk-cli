# Standard recipes (pdk spec, "Standard commands"). `just ci` runs exactly what CI runs.

set shell := ["sh", "-eu", "-c"]

# List the recipes.
default:
    @just --list

# Install the tools the other recipes need (the Rust toolchain itself comes from rust-toolchain.toml).
bootstrap:
    cargo install --locked cargo-nextest --version 0.9.154
    cargo install --locked cargo-llvm-cov --version 0.9.2

# Run the unit, snapshot and shell tests.
test:
    cargo nextest run --workspace --all-targets
    sh tests/run.sh

# Run everything. There is no affected-only filter yet, so this is the same as `test`.
test-all: test

# Re-record insta snapshots and print the full diff, including new snapshots. Never run in CI.
golden:
    INSTA_UPDATE=always INSTA_FORCE_PASS=1 cargo nextest run --workspace --all-targets
    git --no-pager diff -- '*.snap'
    git ls-files --others --exclude-standard -- '*.snap' | while IFS= read -r f; do git --no-pager diff --no-index -- /dev/null "$f" || true; done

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

# Line-coverage gate (spec, "Coverage and quality gates"): 85% for the workspace.
coverage:
    cargo llvm-cov nextest --workspace --all-targets --fail-under-lines 85

# Exactly what CI runs, in the same order.
ci: lint test-all coverage

# Vendor the pdk-spec release pinned in spec.lock into vendor/spec/.
sync-spec:
    sh scripts/sync-spec.sh
