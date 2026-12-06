# ADR-0018: Build and run tooling in a job with no token, and apply its output in a job that never runs it

- **Status:** Accepted
- **Date:** 2026-11-15
- **Provenance:** Inferred on 2026-12-06 from [release-process.md](../release-process.md) and [workflow-layer.md](../workflow-layer.md) (the update-pins section). The release `tool` job landed in #130; the update-pins split in #162.

## Context

Building a Rust tool runs the build scripts of every crate it depends on. That must not happen next to a token that can write. The same holds for a tool that rewrites pins and renders workflows.

## Decision

Anything that compiles or runs code and also touches a write token is split in two. In the release workflow a `tool` job builds `scaffold-release` with read permission and no token in its environment; `prepare` and `release` download it and check its sha256 before running it. The update-pins workflow has three jobs: `tool` builds with no token; `pins` holds a read-only token, checks every pin against GitHub and renders; `update` holds a write token minted from the GitHub App and runs no tool, no pkl and no cargo. `update` takes its apply script from its own checkout of `main` and treats the tar from `pins` as untrusted: it checks the digest, member types and names, that each path is an owned file, and the content against `main`. The App secret sits in an Environment only `main` can use. Every token mint step names its permissions, and a test checks it. Each job asks for its own permissions, and only `release` can write. A manual run is a dry run unless told otherwise.

## Alternatives considered

None recorded.

## Consequences

- Release and pin-update workflows have more jobs and artifact hand-offs.
- A refusal in the apply script stops the run: no pull request and no freshness record.
- `ci-scripts.md` keeps `run:` blocks short so the logic is in reviewable scripts under `.github/scripts/`.

## Evidence

- [release-process.md](../release-process.md), [workflow-layer.md](../workflow-layer.md), [ci-scripts.md](../../.agents/rules/ci-scripts.md)
- #130, #162; `crates/scaffold-package-tests/tests/release_workflow.rs`, `pin_update_apply.rs`
