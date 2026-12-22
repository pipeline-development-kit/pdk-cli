# Agent instructions: pdk-cli

This repository is one part of pdk. Before any work:

1. Read the [specification](https://github.com/pipeline-development-kit/pdk-spec/blob/main/docs/spec.md), especially the sections listed in README.md and the "Repositories and toolchain" section.
2. Read the [shared agent working agreement](https://github.com/pipeline-development-kit/pdk-spec/blob/main/AGENTS.md). It applies here in full: test-first, one work package per pull request, `just ci` green, no hand-edited golden files, no network in tests.
3. Read the [architecture decisions](https://github.com/pipeline-development-kit/pdk-spec/tree/main/docs/adr) and the [design context](https://github.com/pipeline-development-kit/pdk-spec/blob/main/docs/context.md).

Naming: `pdk` always means the command-line tool (built in `pdk-cli`); `pipeline-dev-kit` is the construct library (built in `pdk-constructs`).

## Work packages owned here

01, 02, 04, 05, 07, 08, 10, 11 (analysis passes), 16, 17, 19, 21, 22 (`pdk diff`), 23, 27

## Repository-specific rules

- Schemas and conformance fixtures come from `pdk-spec` only: pin a release in `spec.lock` and vendor it with `just sync-spec`. Never edit files under `vendor/spec/`.
- A change that needs a new IR field, dialect op or protocol message starts as a pull request (with an ADR) in `pdk-spec`, not here.
- Toolchain: Rust stable pinned in `rust-toolchain.toml`; cargo-nextest, insta, proptest, cargo-mutants, cargo-llvm-cov; clap and miette.
