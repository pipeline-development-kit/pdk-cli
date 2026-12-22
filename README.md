# pdk-cli

The `pdk` command-line tool. This Rust workspace builds the `pdk` binary that teams install and run (`pdk synth`, `pdk check`, `pdk fix`, ...), plus the crates behind it: `pdk-ir`, `pdk-schema-compat`, `pdk-analysis`, `pdk-policy`, `pdk-plugin` (plugin protocol host and SDK), `pdk-yaml`, `pdk-fix`, `pdk-cli` and `pdk-testkit`.

This is not the library teams import to write pipelines; that is `pipeline-dev-kit`, built in [`pdk-constructs`](https://github.com/pipeline-development-kit/pdk-constructs).

> Status: not started. Implementation follows the [pdk specification](https://github.com/pipeline-development-kit/pdk-spec/blob/main/docs/spec.md).

Part of the [pipeline-development-kit](https://github.com/pipeline-development-kit) project. The specification, architecture decisions and shared schemas live in [`pdk-spec`](https://github.com/pipeline-development-kit/pdk-spec).

## Work packages owned here

01, 02, 04, 05, 07, 08, 10, 11 (analysis passes), 16, 17, 19, 21, 22 (`pdk diff`), 23, 27

## Relevant spec sections

- Spec: IR and schema
- Spec: analysis and capabilities
- Spec: Cedar policy engine
- Spec: synthesiser plugin protocol
- Spec: the pdk CLI (lint, fix, upgrade)
- Spec: pdk-action and MCP server (MCP half)

## Toolchain

Rust stable pinned in `rust-toolchain.toml`; cargo-nextest, insta, proptest, cargo-mutants, cargo-llvm-cov; clap and miette.

## Licence

Apache-2.0. The `LICENSE` file is added in work package 01.
