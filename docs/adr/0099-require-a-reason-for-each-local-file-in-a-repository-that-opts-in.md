# ADR-0099: Require a reason for each local file in a repository that opts in

- **Status:** Proposed
- **Date:** 2026-12-29
- **Provenance:** Recommended in the change that adds this file, for [#1103](https://github.com/pantheon-org/pantheon-scaffold/issues/1103). thoroc agreed the gaps it answers in the project thread on 2026-12-29.

## Context

pantheon-org/pantheon-skill-auditor#119 hand-built a shell lint and test check that belonged in the scaffold. The duplicate check of [ADR-0049](0049-detect-per-repo-files-that-duplicate-a-builtin.md) could not see it, because no Builtin offered the feature yet: there was nothing to duplicate. Written guidance does not close the gap either. An agent treats it as context, and a person may not have read it.

## Decision

`options.localFiles` lists the workflows, scripts and actions of the repository's own, each with a reason. Once it is set, `check` exits 4 on a tracked file under `.github/workflows/`, `.github/scripts/` or `.github/actions/` that the package does not render and the list does not name, and on an entry that covers no such file. The reason says why only this repository needs the file, or links the issue that proposes it to the scaffold. The option is unset by default, and the contract carries `localFiles` only when it is set.

## Alternatives considered

- **Guidance alone, in a rendered agent rule or a pull request template.** Rejected as the only measure: nothing fails when it is not followed. It is planned beside the check in [#1106](https://github.com/pantheon-org/pantheon-scaffold/issues/1106).
- **Extending the duplicate check.** It is being extended in [#1104](https://github.com/pantheon-org/pantheon-scaffold/issues/1104), and it still cannot report a feature the scaffold does not offer.
- **A comment in each local file.** Rejected: a reviewer would have to open every file to see the reasons, and an entry for a deleted file could not be found.
- **On by default, or a warning first.** Rejected for now: every consumer with a workflow of its own would be told to act on its next `upgrade`.

## Consequences

- A repository that opts in cannot merge a new workflow or script without a written reason, whoever wrote it.
- The links in the reasons show what is waiting to move into the scaffold.
- The check sees that a reason was given, not that it is a good one. The reviewer judges that.
- Tasks in `mise.toml` and scripts outside `.github/` are not covered.
- Tracked files are read from git, so `check` fails when the option is set and git cannot list them.

## Evidence

- `crates/scaffold-core/src/local_files.rs`, `features/local-files.feature`, [adopting.md](../adopting.md#local-files)
- [#1102](https://github.com/pantheon-org/pantheon-scaffold/issues/1102), the story this is part of
