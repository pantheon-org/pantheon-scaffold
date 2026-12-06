# ADR-0008: Classify rendered files as owned, seed or external, and guard writes and deletes

- **Status:** Accepted
- **Date:** 2026-11-07
- **Provenance:** Inferred on 2026-12-06 from [adopting.md](../adopting.md), [runner-safety.md](../runner-safety.md) and [runner-lifecycle.md](../runner-lifecycle.md). The classes arrived in #3 and the guards in #8, both on 2026-11-07.

## Context

The runner writes into other people's repositories. It must not overwrite work, delete the wrong file, or run twice at once.

## Decision

Every file the package lists has a class. **Owned** files are written by the runner, recorded with a hash in `.pkl-gen/manifest.json`, and a hand edit is refused (exit 3) unless `--force`. **Seed** files are written once and are then the repository's. **External** files are listed but never written, hashed or deleted (`release.yml` written by cargo-dist, `mise.lock`).

An orphan, an owned file the contract no longer renders, is deleted only if it is unchanged since the last render and tracked by git, and only after a delete guard passes: the directory is a git work tree, the tracked tree is clean, the checkout is neither sparse nor partial. `--force` overrides a hand-edit refusal, never the guard. Seed and external orphans are dropped from the manifest, never deleted. `render` takes `.pkl-gen/lock` (stale after 10 minutes), applies the contract's executable bit on every render, and refuses a case-only rename even with `--force`. `check` writes nothing and takes no lock.

## Alternatives considered

None recorded.

## Consequences

- `git` is a required tool of the runner, and a render that deletes needs a clean tracked tree.
- `check` reports drift (exit 4) and is the gate for consumer CI ([check-in-ci.md](../check-in-ci.md)).
- `detach` releases ownership and leaves the rendered files.
- The CRLF gap in [ADR-0003](0003-write-the-runner-in-rust-and-evaluate-pkl-with-the-pinned-binary.md) follows from comparing bytes.

## Evidence

- [runner-safety.md](../runner-safety.md), [runner-lifecycle.md](../runner-lifecycle.md), [adopting.md](../adopting.md)
- #3, #8, #9; `crates/scaffold-core/src/guard.rs`
