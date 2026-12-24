# ADR-0073: Offer cargo-nextest in rust-ci as an opt-in

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** Decided by @thoroc on 2026-12-24 in the project thread for [#507](https://github.com/pantheon-org/pantheon-scaffold/issues/507), after the trial of [#805](https://github.com/pantheon-org/pantheon-scaffold/issues/805), and recorded in the change that adds this file.

## Context

A hung Rust test is not stopped by `cargo test`, which the `rust-ci` Builtin runs, so it holds the job until the job's timeout. #507 proposed moving every Rust consumer to [cargo-nextest](https://github.com/nextest-rs/nextest) for a bounded per-test timeout. The trial found that nextest stops and names a hung test, but also that it runs no doctests, errors on a test binary with `harness = false` that does not implement its listing, fails a crate with no tests by default, and runs each test in its own process, which broke tests here that share a folder.

## Decision

The `rust-ci` Builtin offers cargo-nextest as an option that is off by default. A consumer that does not turn it on keeps `cargo test`.

## Alternatives considered

- Make nextest the `rust-ci` default, as #507 first proposed: it would break consumers with a custom test harness or no tests, and silently stop testing their doc examples.
- Do not adopt it: nothing changes for anyone, but a consumer that wants a per-test timeout has no way to get one from the package.
- Use it only in this repository: it gives this repository the timeout and a faster run, and gives consumers nothing.

## Consequences

- A consumer can choose a per-test timeout. No rendered file changes for one that does not.
- The package carries two test paths, each to be tested and documented.
- The option has to cover what nextest leaves out or breaks: doctests, a custom harness and a crate with no tests. [#507](https://github.com/pantheon-org/pantheon-scaffold/issues/507) holds those criteria.
- This decision does not move this repository's own test loops, or `cargo mutants`, to nextest.
- Nothing renders the option until #507 is done.

## Evidence

- [The trial results on #805](https://github.com/pantheon-org/pantheon-scaffold/issues/805#issuecomment-8042517662)
- [`pkl/Builtins/rust-ci/Builtin.pkl`](../../pkl/Builtins/rust-ci/Builtin.pkl), the Test step
