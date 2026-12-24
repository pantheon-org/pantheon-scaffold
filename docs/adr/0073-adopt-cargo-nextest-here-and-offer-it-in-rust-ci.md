# ADR-0073: Adopt cargo-nextest here, and offer it in rust-ci as an opt-in

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** Decided by @thoroc on 2026-12-24 in the project thread for [#507](https://github.com/pantheon-org/pantheon-scaffold/issues/507), after the trial of [#805](https://github.com/pantheon-org/pantheon-scaffold/issues/805), first for consumers and then for this repository, and recorded in the change that adds this file.

## Context

A hung Rust test is not stopped by `cargo test`, which the `rust-ci` Builtin runs, so it holds the job until the job's timeout. #507 proposed moving every Rust consumer to [cargo-nextest](https://github.com/nextest-rs/nextest) for a bounded per-test timeout. The trial found that nextest stops and names a hung test, but also that it runs no doctests, errors on a test binary with `harness = false` that does not implement its listing, fails a crate with no tests by default, and runs each test in its own process, which broke tests here that share a folder.

## Decision

This repository runs its workspace tests with cargo-nextest, and the `rust-ci` Builtin offers it to consumers as an option that is off by default. A consumer that does not turn it on keeps `cargo test`.

Here, `mise run test:rust`, the pre-push `test` step and the CI `Build, test, lint` job run `cargo nextest run`, then `cargo test --doc`. The feature harness, the contract guard and `cargo mutants` stay on cargo.

## Alternatives considered

- Make nextest the `rust-ci` default, as #507 first proposed: it would break consumers with a custom test harness or no tests, and silently stop testing their doc examples.
- Do not adopt it: nothing changes for anyone, but a consumer that wants a per-test timeout has no way to get one from the package.
- Use it only in this repository: it gives this repository the timeout and a faster run, and gives consumers nothing.
- Offer it to consumers without using it here: the package would ship a test path that nothing in this repository exercises.
- Run `cargo mutants` under nextest too: on the trial diff it was slower for `scaffold-core` and no faster overall.

## Consequences

- A test here that runs longer than three minutes is stopped and named (`.config/nextest.toml`), and a warm test run was about 15 s faster in the trial on a 4-CPU cloud machine. CI does not get that gain: the Test step took 160 s and 180 s in the first two runs of this change, against 104 s to 133 s in six runs on `main`. So in CI this buys the timeout, not speed.
- Each test runs in its own process, so tests that share files need a test group, as `package_uri` does.
- Under `mitts nextest run`, `CARGO` is Mitts, so a test that reads what cargo built asks the cargo on the `PATH`.
- A consumer can choose a per-test timeout. No rendered file changes for one that does not.
- The package carries two test paths, each to be tested and documented.
- The option has to cover what nextest leaves out or breaks: doctests, a custom harness and a crate with no tests. [#507](https://github.com/pantheon-org/pantheon-scaffold/issues/507) holds those criteria.
- Nothing renders the consumer option until [#507](https://github.com/pantheon-org/pantheon-scaffold/issues/507) is done.

## Evidence

- [The trial results on #805](https://github.com/pantheon-org/pantheon-scaffold/issues/805#issuecomment-8042517662)
- [`.config/nextest.toml`](../../.config/nextest.toml), [`presets/rust-ci.pkl`](../../presets/rust-ci.pkl) and `crates/scaffold-package-tests/tests/own_nextest.rs`, for this repository
- [`pkl/Builtins/rust-ci/Builtin.pkl`](../../pkl/Builtins/rust-ci/Builtin.pkl), the consumers' Test step
