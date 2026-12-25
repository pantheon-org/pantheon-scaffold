# ADR-0011: Ship the runner as native binaries for three targets, static on Linux

- **Status:** Accepted (how the macOS binary is built is changed by [ADR-0080](0080-publish-releases-without-waiting-for-a-macos-runner.md)).
- **Date:** 2026-11-11
- **Provenance:** Inferred on 2026-12-06 from [runner-binary.md](../runner-binary.md) and [runner-install.md](../runner-install.md). Built in #85 and #90.
- **Legacy refs:** decisions 15, 34

## Context

Consumers install the runner through mise from a GitHub release. A glibc build runs only on distributions at least as new as the build machine, and Rust does not cross-compile to macOS from Linux.

## Decision

One binary per target: `linux-x64`, `linux-arm64` and `darwin-arm64`, each built natively on a machine of that target. The Linux binaries are static musl builds, so they run on any distribution; the C code of `ring` is compiled by `zig cc`, a version pinned by mise and checksummed in `mise.rust-build.lock`, installed only by the release-binary jobs. `contract.schema.json` and `known-bad.json` are compiled in. The build checks its own output: the reported version, and a static `ldd` result. Consumers install with `lockfile`, `locked_verify_provenance` and `lockfile_platforms` set to the three targets.

## Alternatives considered

- **glibc build.** Rejected for the distribution reason above.
- **apt-installed musl toolchain.** Replaced by `zig cc` after the Ubuntu archive's DNS failed on the runners on 2026-11-11 and every Rust binary job failed with it.
- **Windows, Intel macOS.** No binary; out of scope ([ADR-0002](0002-define-pantheon-ci-cd-as-pkl-builtins.md)).

## Consequences

- Binaries are 4.9 MB (macOS) to about 6 MB (Linux), against about 60 MB for the TypeScript build.
- Zig and the crate downloads are supply-chain inputs for any Security review.
- Without `lockfile_platforms`, mise can lock the package zip for a platform with no runner; `upgrade` and `verify-release` check for it ([ADR-0012](0012-verify-release-provenance-before-upgrade-writes.md)).

## Evidence

- [runner-binary.md](../runner-binary.md), [runner-install.md](../runner-install.md)
- #85, #90; `crates/scaffold-release/src/`
