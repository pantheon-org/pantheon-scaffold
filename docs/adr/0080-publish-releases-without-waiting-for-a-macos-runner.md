# ADR-0080: Publish releases without waiting for a macOS runner

- **Status:** Accepted
- **Date:** 2026-12-25
- **Provenance:** Decided by thoroc on the decision card of the thread for [#892](https://github.com/pantheon-org/pantheon-scaffold/issues/892) (the option "Build on Linux, test after"). The measurements and the design are the session's.

## Context

GitHub's hosted macOS arm64 runners often never arrive: of 258 macOS jobs between 19 and 24 December 2026, 74 got no runner and were cancelled after about 15 minutes. This delayed the 0.10.0 release, turned `main` red and held up 0.11.0. The darwin build and smoke jobs ran before publication, and the features ran on macOS on every push to `main`.

## Decision

No job a release waits for before publication, and no job of a pull request or a push to `main`, runs on macOS. `darwin-arm64` is cross-built on Linux with `cargo zigbuild` for macOS 11.0 and later. Its smoke suite runs in `verify-release` on the published binary, so a failure leaves the release a pre-release ([ADR-0046](0046-promote-a-release-automatically-after-its-verify-jobs-pass.md)). The macOS features run nightly in `features-macos.yml`. This replaces, for macOS only, the native build of [ADR-0011](0011-ship-the-runner-as-native-static-binaries-for-three-targets.md).

## Alternatives considered

- **Build on Linux but keep the macOS smoke suite before publication.** A broken binary would never be published, but a missing runner would still stop the release.
- **Wait for GitHub.** GitHub staff announced more macOS capacity for January 2027 ([discussion](https://github.com/orgs/community/discussions/211885)). A plan, not a guarantee.
- **Paid macOS runners.** About $0.08 a minute or more; another provider's machines would build the release, and GitHub's larger runners may need a paid plan.

## Consequences

- A release is published when no macOS runner is available. It is still not promoted to `latest` until a Mac has run it.
- **Accepted risk:** a macOS binary that fails on a Mac is now found after publication, and burns its version number. A dry run no longer runs anything on a Mac.
- A macOS-only regression on `main` is reported within a day, not on the push.
- `cargo-zigbuild` is a new supply-chain input of the release binaries, pinned and checksummed in `mise.rust-build.lock`, beside zig. Its stubs stand in for Apple's SDK.
- Releases were not Developer ID signed or notarised before, and are not now.

## Evidence

[#893](https://github.com/pantheon-org/pantheon-scaffold/issues/893), [#894](https://github.com/pantheon-org/pantheon-scaffold/issues/894), [#895](https://github.com/pantheon-org/pantheon-scaffold/issues/895); [release-process.md](../release-process.md#what-the-workflow-does); [runner-binary.md](../runner-binary.md); `.github/workflows/release.yml`; `crates/scaffold-package-tests/tests/release_workflow.rs`.
