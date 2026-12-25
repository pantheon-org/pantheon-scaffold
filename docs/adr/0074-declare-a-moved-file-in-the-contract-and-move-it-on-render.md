# ADR-0074: Declare a moved file in the contract and move it on render

- **Status:** Proposed
- **Date:** 2026-12-24
- **Provenance:** The owner decided on 2026-12-24, in the project chat, that the enforce, warn and migrate approach of [#394](https://github.com/pantheon-org/pantheon-scaffold/issues/394)
  stands, that `.rumdl.toml` stays at the root, and that this work starts. The mechanism below is recommended and not yet decided.
  Where each file goes is [ADR-0081](0081-keep-ci-tool-config-under-github-and-only-scaffold-files-under-scaffold.md), which
  replaces this page's first wording that all consumer config goes under `.scaffold/`.

## Context

The package can render a file at a new path, but it cannot move one in a consumer. An orphaned owned file is deleted, an edited
seed stays behind while a fresh one appears at the new path, and `check` looks only at the files the contract renders. No tool
looks in a new folder by itself, so a copy left at the root is what a direct or editor run reads while CI reads the new one.
[ADR-0062](0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md) moved a consumer's inputs and the
runner's manifest with code of its own, which names fixed paths and cannot describe a file the package renders.

## Decision

The contract lists the paths the package has retired, and the runner enforces, reports and performs each move from that list.

- **Declaration.** Each entry has `from`, `to`, `since` (the package version that moved it) and a one-line `reason`. The Builtin
  that moves a file declares it, so a consumer that leaves the Builtin out is not asked to move anything. The first release
  with the list raises the contract's `schemaVersion` to 4.
- **Enforce.** `check` exits 4 when a declared `from` path exists, and names the fix.
- **Warn.** `render`, `upgrade` and `check` print the same warning for each such path. `--strict` makes it exit 3.
  `upgrade --dry-run` lists the file plan, moves included.
- **Migrate.** `render` moves `from` to `to` with `git mv` when `from` is tracked and unchanged, carries the manifest entry to the new path, and
  then renders, so the hand-edit guard on an owned file still applies. Both paths existing is refused with exit 3. Unlike
  the ADR-0062 layout move, the rest of the tree need not be clean, because `upgrade` renders with its new pins uncommitted.
- **Undo.** `upgrade <older> --force` moves back every entry whose `since` is newer than `<older>`, before it moves the pins,
  because the older package does not know the list.
- **Release.** A pull request that adds an entry carries `!` in its title and an Upgrading entry in `docs/adopting.md`, and a
  check fails without them.
- **The package's own repository** is exempt, as in
  [ADR-0064](0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md).

Enforcement, warnings and migration ship in one release.

## Alternatives considered

- **Fixed paths in the runner, as ADR-0062 has.** Lost: every later move would need a runner change, and the runner would name
  files that only the package knows about.
- **Move in `upgrade` or `migrate` only.** Lost for the reason ADR-0062 records: the first upgrade across a release is run by
  the old runner, which only calls the new runner's `render`.
- **Move `.rumdl.toml` out of the root as well.** Lost: the owner kept it at the root, because a direct or editor run would
  silently use the default rules.

## Consequences

- A later move is a change to a Builtin and its declaration, with no new runner code.
- A consumer on an older runner meets the `schemaVersion` message until its upgrade moves the runner.
- `hk.pkl` cannot go under `.scaffold/`: with `HK_FILE` pointing there, hk 2.17.0 takes `.scaffold/` as the project root, matches
  no file and passes. The mise files cannot go there either, because mise does not look there.
- A move can break a reference the runner does not rewrite, such as a Preset that amends the old path or a script of the
  consumer's. Each move in [#388](https://github.com/pantheon-org/pantheon-scaffold/issues/388) and
  [#389](https://github.com/pantheon-org/pantheon-scaffold/issues/389) has to say which of these it rewrites and which it names
  as a manual edit.
- The exemption covers enforcement and migration only. A Builtin that renders a new path still renders it in the package's own
  repository, so #388 and #389 have to keep this repository's files where they are.
- Accepted risk: a move of `.release-please-manifest.json` can conflict with an open release pull request. The runner works
  offline and cannot see it, so #389 has to handle it.

## Evidence

- [#394](https://github.com/pantheon-org/pantheon-scaffold/issues/394) and its tasks
  [#395](https://github.com/pantheon-org/pantheon-scaffold/issues/395),
  [#396](https://github.com/pantheon-org/pantheon-scaffold/issues/396) and
  [#397](https://github.com/pantheon-org/pantheon-scaffold/issues/397).
- [relocate.rs](../../crates/scaffold-core/src/relocate.rs), the move ADR-0062 added.
- [consumer-impact.md](../../.agents/rules/consumer-impact.md).
