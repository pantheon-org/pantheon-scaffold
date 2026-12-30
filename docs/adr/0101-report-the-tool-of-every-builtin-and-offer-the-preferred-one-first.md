# ADR-0101: Report the tool of every Builtin and offer the preferred one first

- **Status:** Proposed
- **Date:** 2026-12-29
- **Provenance:** Recommended in the change that adds this file, for [#1104](https://github.com/pantheon-org/pantheon-scaffold/issues/1104). thoroc agreed the gap in the project thread on 2026-12-29, and asked there that a markdownlint user is offered `rumdl` and that ShellCheck is covered.

## Context

The duplicate check of [ADR-0049](0049-detect-per-repo-files-that-duplicate-a-builtin.md) compared a repository's workflows only with the Builtins it renders. A repository that hand-built a check the scaffold offers as an option was told nothing: pantheon-skill-auditor did that with ShellCheck. A markdownlint user was offered only the option that keeps markdownlint. The table of tools covered 13 Builtins, and nothing failed when a new one was left out.

The check also told a repository to remove a CI job that ran `rumdl` or `actionlint`. Those Builtins run the tool in the git hooks and have no CI job, so following the advice lost the check in CI.

## Decision

- The contract's `builtinTools` lists every Builtin with a tool to match. One that is off carries `switchOn`, the words that say how to switch it on. One the ecosystem rules out is left out.
- `migrate` and `check` report a workflow that runs the tool of a Builtin that is off, and `check --strict` fails on it, as on any other duplicate. `duplicateIgnore` leaves a file alone.
- A Builtin can name a `preferred` one for the same work. The report offers moving to it first and keeping the tool second. `init` and `migrate` still keep the tool a repository has: a move is offered, never made.
- A Builtin that runs its tool only in the git hooks is marked `hooksOnly`. Its tool in a CI job is not a duplicate, and the report never says to remove that job.
- Every Builtin is in `table` or in `noTool` of `pkl/BuiltinTools.pkl`, the second with a reason. A test fails on one that is in neither.

## Alternatives considered

- **Report a switched-off Builtin only in `migrate`.** Rejected: the gap was a workflow added after onboarding, which only `check` sees.
- **A note that `--strict` ignores.** Rejected: the issue asks for the enforcement every other duplicate has.
- **List ShellCheck for the `hk` Builtin too.** Rejected: `hk` runs it on commit, which does not replace a CI job. The `shell-scripts` Builtin does.
- **Compare what two tools check before offering a move.** Rejected: the rules differ by configuration, and the repository sees the difference when it runs the tool.

## Consequences

- A repository with such a workflow gets a new line on its next `upgrade`, and a failure where it runs `check --strict`.
- The contract grows by three optional fields, so an older runner refuses it. `upgrade` moves both together.
- A tool the scaffold has no Builtin for is still not seen. `options.localFiles` ([ADR-0100](0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md)) covers that.

## Evidence

- `pkl/BuiltinTools.pkl`, `crates/scaffold-core/src/duplicates.rs`, `crates/scaffold-package-tests/tests/builtin_tools.rs`, `features/migrate.feature`
- [migrate.md](../migrate.md#a-workflow-that-duplicates-a-builtin)
- [#1102](https://github.com/pantheon-org/pantheon-scaffold/issues/1102), the story this is part of
