# ADR-0050: Build the release binaries on the release pull request, not on every pull request

- **Status:** Proposed
- **Date:** 2026-12-18
- **Provenance:** Asked for by thoroc on 2026-12-18 in the thread for [#583](https://github.com/pantheon-org/pantheon-scaffold/issues/583) ("move all the builds as part of the release process", then "one common flow to release the binary for each one of them"). The design is the recommendation of the session that wrote it; the owner has not yet accepted it.

## Context

`ci.yml` built and smoke tested the release binary for every target on each pull request that touched build inputs. The macOS arm64 runners often queue for 15 minutes or more, or never arrive, and a pull request almost never breaks that build. `release.yml` already builds, smoke tests and verifies every target before a release is promoted. Consumers already work this way: the `release` Builtin renders cargo-dist with `pr-run-mode = "skip"`.

## Decision

The `rust-binary` job runs only on the release-please pull request (a head branch starting `release-please--`), for every target in one matrix, the same list as `build` in `release.yml`. No target is treated differently from another: a new target is one more matrix entry in both files. An ordinary pull request and `main` build no release binary. The release pull request goes red when a target does not build or fails its smoke suite, before the tag exists.

## Alternatives considered

- **Keep every target on every pull request, with the automatic retry of #382.** It keeps the early signal but leaves the long waits on pull requests that did nothing wrong.
- **Move only macOS arm64.** Rejected by the owner: one flow for every target, so no target is special.
- **Keep a post-merge build on `main`.** Rejected for the same reason, and the release pull request is the gate that matters.

## Consequences

Pull requests no longer wait for a runner of any target. A break in the build is found at release time, with the merges since the last release to search. `retry-runnerless` still covers the macOS legs on the release pull request. The `binary` output of the `changes` job is no longer read by `ci.yml`. [#584](https://github.com/pantheon-org/pantheon-scaffold/issues/584) offers the same gate to consumers.

## Evidence

[#583](https://github.com/pantheon-org/pantheon-scaffold/issues/583); [release-process.md](../release-process.md#cutting-a-release); `.github/workflows/ci.yml`; `.github/workflows/release.yml`; `crates/scaffold-package-tests/tests/release_workflow.rs`.
