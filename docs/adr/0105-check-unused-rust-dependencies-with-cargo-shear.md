# ADR-0105: Check unused Rust dependencies with cargo-shear

- **Status:** Proposed
- **Date:** 2027-01-01
- **Provenance:** [#424](https://github.com/pantheon-org/pantheon-scaffold/issues/424) records that thoroc chose an opt-in check on 2026-12-26 and names cargo-machete. On 2027-01-01 thoroc asked to leverage a tool as much as possible, as knip does for TypeScript. Choosing cargo-shear on that request is the agent's recommendation.

## Context

A crate declared in `Cargo.toml` and used nowhere passes format, Clippy, build and test.

## Decision

`options.rustUnusedDeps`, off by default, makes the `rust-ci` job run `cargo-shear --deny-warnings --locked`. The job installs it from the CI tool lock (ADR-0093) as a `github:` tool with a checksum per platform. A CI tool declares `node = false` when it does not run on Node, and the composed config then adds no Node for it.

## Alternatives considered

- **cargo-machete**, which #424 names. It searches the sources as text and reports unused dependencies only. cargo-shear parses them, and also reports misplaced dependencies, unused workspace dependencies and unlinked source files.
- **cargo-udeps.** It reads what the compiler used, so it needs a nightly toolchain and a build.

## Consequences

- A dependency that only a macro uses is reported, and the repository records it in `[workspace.metadata.cargo-shear] ignored`.
- The version is bumped by hand with the other CI tools.

## Evidence

- [`pkl/Builtins/rust-unused-deps/Builtin.pkl`](../../pkl/Builtins/rust-unused-deps/Builtin.pkl)
- [cargo-shear README](https://github.com/Boshen/cargo-shear)
- This repository passes `cargo-shear 1.14.1 --deny-warnings` with no ignore entry.
