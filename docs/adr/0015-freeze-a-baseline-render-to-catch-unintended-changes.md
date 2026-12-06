# ADR-0015: Freeze a baseline render to catch unintended changes in what repositories get

- **Status:** Accepted
- **Date:** 2026-11-16
- **Provenance:** Inferred on 2026-12-06 from [`.agents/rules/rendered-files.md`](../../.agents/rules/rendered-files.md) and `crates/scaffold-release/baseline/README.md`. The earliest date found is #161, which moved an existing baseline out of `runner/` into `scaffold-release`; when it was first introduced was not established.

## Context

A change under `pkl/` can alter what every consumer renders. Tests of single Builtins do not show an unintended change elsewhere.

## Decision

The `Baseline render` CI job renders this repository, every `crates/scaffold-package-tests/fixtures/*/scaffold.pkl` and an option matrix, and compares the result with a frozen snapshot, `crates/scaffold-release/baseline/baseline.json`. A change that alters a render fails the job until the snapshot is refreshed in the same commit, with the `compare`, `freeze`, `compare` sequence in [rendered-files.md](../../.agents/rules/rendered-files.md) ending at `0 differences`. The refresh is recorded in the baseline README and the pull request's Notes. The snapshot masks pinned action commits, so a pin move needs no refresh (#166).

## Alternatives considered

None recorded.

## Consequences

- A deliberate rendering change always carries its snapshot diff, which is the evidence that nothing else moved.
- The configuration count appears in several pages and goes stale (the rule says 61, the features README says 55).

## Evidence

- [rendered-files.md](../../.agents/rules/rendered-files.md), [failures.md](../../.agents/rules/failures.md), `crates/scaffold-release/baseline/README.md`
- #161, #166
