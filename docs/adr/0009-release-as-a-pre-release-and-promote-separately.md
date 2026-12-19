# ADR-0009: Release the package and the runner together as a pre-release, and promote separately

- **Status:** Superseded by [ADR-0046](0046-promote-a-release-automatically-after-its-verify-jobs-pass.md) (the manual dispatch; the pre-release gate, the guards and never re-publishing stand)
- **Date:** 2026-11-07
- **Provenance:** Inferred on 2026-12-06 from [release-process.md](../release-process.md). The release pipeline landed in #12; the promotion workflow came later (its "Phase 8").
- **Legacy refs:** decisions 46, 78, 81, 90, 91

## Context

A published version cannot be taken back: tags are never moved and a version is never published twice. The package and the runner must agree, because the package can require a newer runner.

## Decision

A release publishes the pkl package and the runner binaries together, under the version in `pkl/PklProject`, as a GitHub **pre-release**. The pre-release flag is the gate. `promote.yml`, run by hand from `main`, is the only thing that edits a release: it removes the flag and never changes an asset. It runs every guard twice (from `main`, tag shape, release state, exact assets, attestation and digests, known-bad, a successful release run) and checks the result afterwards.

A version is never re-published. A bad release is followed by the next patch version and an entry in `known-bad.json`. A job that fails on a 5xx from GitHub is re-run; there is no retry code (decision 81).

## Alternatives considered

- **Publish stable directly.** None recorded beyond the gate.
- **Tag by hand.** Kept as a fallback; `publish-release.sh` then creates the pre-release, and `.release-please-manifest.json` must be corrected by hand.

## Consequences

- Accepted risks, recorded by the owner: no Security review of the pipeline (decision 78); no second approver for a promotion (decision 90); the `promote` environment has no protection rules (decision 91); the tag ruleset has no creation rule. The steps to close them before a second contributor can dispatch a workflow are in [release-process.md](../release-process.md).
- `verify-release` runs after publication, so a failure leaves a published pre-release to supersede.

## Evidence

- [release-process.md](../release-process.md), [runner-lifecycle.md](../runner-lifecycle.md)
- #12; `crates/scaffold-release/src/promote.rs`
