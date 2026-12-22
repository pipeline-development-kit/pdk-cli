# pdk-cli

The `pdk` command-line tool. This Rust workspace builds the `pdk` binary that teams install and run (`pdk synth`, `pdk check`, `pdk fix`, ...), plus the crates behind it: `pdk-ir`, `pdk-schema-compat`, `pdk-analysis`, `pdk-policy`, `pdk-plugin` (plugin protocol host and SDK), `pdk-yaml`, `pdk-fix`, `pdk-cli` and `pdk-testkit`.

This is not the library teams import to write pipelines; that is `pipeline-dev-kit`, built in [`pdk-constructs`](https://github.com/pipeline-development-kit/pdk-constructs).

> Status: repository skeleton (WP-01). Implementation follows the [pdk specification](https://github.com/pipeline-development-kit/pdk-spec/blob/main/docs/spec.md).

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

## Supported pdk-spec versions

None yet: `spec.lock` stays unpinned until `pdk-spec` v0.1.0 is released.

## Toolchain

Rust stable pinned in `rust-toolchain.toml`; cargo-nextest, insta, proptest, cargo-mutants, cargo-llvm-cov; clap and miette.

## Commands

`just` is the entry point. Run `just bootstrap` once, then:

| Recipe | What it does |
| --- | --- |
| `just test` | Rust tests (cargo-nextest) and the shell test suites under `tests/`. |
| `just test-all` | Everything; currently the same as `just test`. |
| `just golden` | Re-records insta snapshots and shows the diff. Never run in CI. |
| `just lint` | `cargo fmt --check` and clippy with `-D warnings`. |
| `just coverage` | The Rust tests under cargo-llvm-cov; fails below 85% line coverage for the workspace. |
| `just ci` | Exactly what CI runs: `lint`, then `test-all`, then `coverage`. |
| `just sync-spec` | Vendors the `pdk-spec` release pinned in `spec.lock` into `vendor/spec/`. Set `PDK_SPEC_TARBALL` to use a local tarball instead of downloading. |
| `just e2e`, `just mutants` | Not used yet; they say so and exit 0. |

## Licence

Apache-2.0; see [LICENSE](LICENSE).
