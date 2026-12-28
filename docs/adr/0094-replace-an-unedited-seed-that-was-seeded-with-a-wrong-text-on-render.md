# ADR-0094: Replace an unedited SECURITY.md that was seeded with a wrong text, on render

- **Status:** Accepted
- **Date:** 2026-12-28
- **Provenance:** Decided by the owner on 2026-12-28, before the change that adds this file was written (#997)

## Context

Up to 0.12 a Rust repository without a binary was seeded with a `SECURITY.md` written for `pantheon-agentic-harness-dev-kit`. Its scope names two crates, `pahdk-core` and `pahdk-install`, that no other repository has. `SECURITY.md` is a seed, and [ADR-0008](0008-classify-files-and-guard-writes-and-deletes.md) says seed files "are written once and are then the repository's", so a corrected package alone never reaches a repository that already has the wrong text. `upgrade` runs on the runner a repository already has and starts the new one only for the final `render`, so a fix placed in `upgrade` would first work one release later.

## Decision

`render` replaces a seeded `SECURITY.md` when all of this holds: the file is byte for byte the text the package seeded, the repository has neither crate, on disk or tracked by git, and the package now renders another text. The replacement is reported as `update`, `--dry-run` shows it, and the manifest records the new hash. This is the one exception to the sentence of ADR-0008 quoted above; every other seed, and an edited `SECURITY.md`, stays the repository's.

A copy that is not replaced and still places one of the crates in a repository without it is a warning of `check` and `render`. Under `--strict` it is a failure: exit 4 from `check`, exit 3 from `render` before anything is written. `migrate` and `init` keep an existing file and say nothing about it.

## Alternatives considered

- **Replace it in `upgrade` only.** It keeps ADR-0008 whole, but the upgrade that brings the fix would only warn, and the replacement would wait for the release after it.
- **Match the old text by its digest alone.** It would rewrite the file of the dev kit, where the text is right.

## Consequences

- A repository with the wrong text is corrected by its first upgrade, with no step of its own when the file was not edited.
- A plain `render` also replaces such a file. Nothing a person wrote is lost, because only the exact seeded text is replaced.
- `check --strict` and `render --strict` fail in a repository whose edited copy still names the crates. The rendered CI job runs `check` without `--strict`.
- A copy with CRLF line endings counts as edited, so it is warned about and not replaced.
- A repository that leaves the `security` Builtin out (`options.without`) is told nothing: the contract does not list its file.
- The runner carries one digest and two crate names for this case. It is not a general way to change a seed: another wrong seed needs its own decision.

## Evidence

- `crates/scaffold-core/src/security_text.rs`, `crates/scaffold-core/src/apply.rs`
- `pkl/Builtins/security/tests/security.feature`
- [runner-safety.md](../runner-safety.md), [runner-lifecycle.md](../runner-lifecycle.md), [adopting.md](../adopting.md#upgrading)
