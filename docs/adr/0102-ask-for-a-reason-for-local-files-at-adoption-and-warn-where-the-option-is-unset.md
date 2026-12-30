# ADR-0102: Ask for a reason for local files at adoption, and warn where the option is unset

- **Status:** Proposed
- **Date:** 2026-12-30
- **Provenance:** Recommended in the change that adds this file, for [#1111](https://github.com/pantheon-org/pantheon-scaffold/issues/1111). thoroc asked on 2026-12-29, in the project thread, why adoption had not flagged the gap and how to prevent it.

## Context

[ADR-0100](0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md) made `check` ask for a reason for each workflow, script and action of a repository's own, once the repository sets `localFiles`. A repository that never sets it hears nothing. `pantheon-org/pantheon-skill-auditor` was adopted with 11 scripts and no shell tests, and neither its adoption nor its later upgrades said so. `migrate` and `upgrade` compare files, so they cannot say what the scaffold offers and the repository lacks.

## Decision

`init` and `migrate` write `localFiles {}` into the config they make, so `check` fails in a newly adopted repository until each file of its own has a reason. In a repository that leaves the option unset, `check` and `upgrade` print a warning that names the files, and `check --strict` exits 4. `migrate` and `upgrade` also list every Builtin that is off with the option that switches it on, and `upgrade` marks the ones that are new since the version it came from.

## Alternatives considered

- **Leaving the option opt-in, as ADR-0100 did.** Rejected: the repositories that need the question are the ones that do not know it exists. ADR-0100 set aside a warning "for now", because every consumer would be told to act on its next upgrade; that is now the aim.
- **Failing `check` in a repository that has not set it.** Rejected: an upgrade would stop the pull requests of a repository that did nothing wrong. The warning shows on each pull request, and `--strict` fails.
- **Writing each file into the list at adoption with a placeholder reason.** Rejected: the check would pass and nobody would have been asked.
- **Judging what a repository lacks.** Rejected: the runner cannot tell which Builtin a repository needs. It lists them, and the owner or the skill decides.

## Consequences

- The first `check` after an adoption fails until the owner has answered for each own file. The report of `migrate` names them.
- A repository with no files of its own is warned too, because the option is what guards the next one.
- A package older than 0.13.5 has no `localFiles`, so a config for one leaves it out.
- `upgrade` reads the new config again, and the names of the old package, which costs a few pkl evaluations.
- `upgrade` runs in the old runner, so the list first appears in the upgrade after the one that brings this release. The warning of `check` appears at once.

## Evidence

- `crates/scaffold-core/src/local_files.rs`, `crates/scaffold-core/src/catalog.rs`, `crates/scaffold-cli/src/offers.rs`, `features/local-files.feature`, [adopting.md](../adopting.md#local-files)
- [#1102](https://github.com/pantheon-org/pantheon-scaffold/issues/1102), the story this is part of
