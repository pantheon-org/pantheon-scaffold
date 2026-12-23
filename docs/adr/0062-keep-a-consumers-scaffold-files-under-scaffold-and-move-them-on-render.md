# ADR-0062: Keep a consumer's scaffold files under .scaffold and move them on render

- **Status:** Accepted (the paragraph on this repository's own layout is superseded by [ADR-0064](0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md))
- **Date:** 2026-12-22
- **Provenance:** Decided by the owner on 2026-12-22, in the project chat, in answer to the questions on the story
  [#620](https://github.com/pantheon-org/pantheon-scaffold/issues/620) and its sub-issues
  [#621](https://github.com/pantheon-org/pantheon-scaffold/issues/621),
  [#622](https://github.com/pantheon-org/pantheon-scaffold/issues/622),
  [#623](https://github.com/pantheon-org/pantheon-scaffold/issues/623),
  [#624](https://github.com/pantheon-org/pantheon-scaffold/issues/624),
  [#625](https://github.com/pantheon-org/pantheon-scaffold/issues/625) and
  [#631](https://github.com/pantheon-org/pantheon-scaffold/issues/631), and in the reviewed plan the owner accepted.

## Context

A consumer keeps its scaffold files at its root: `scaffold.pkl`, its Presets in `presets/`, and the runner's manifest in
`.pkl-gen/manifest.json` ([presets-design.md](../presets-design.md) D1 and D6). The name `presets/` says nothing about who owns the
folder, and the config can only live at one path. The owner asked for the scaffold files to be grouped under one folder the consumer
owns. The mechanism the package has planned for moving a rendered file ([#394](https://github.com/pantheon-org/pantheon-scaffold/issues/394)
to [#397](https://github.com/pantheon-org/pantheon-scaffold/issues/397)) is a contract list of paths the package retired, and these
three files are the consumer's inputs and the runner's own record, not files the package renders. A consumer's upgrade pull request
is made by its old runner, which moves the pins and then only calls the new runner's `render` (`crates/scaffold-core/src/upgrade.rs`),
so a step that lived only in `upgrade` or `migrate` would never run on the first upgrade.

## Decision

A consumer's scaffold files live under `.scaffold/`: the config at `.scaffold.pkl` or `.scaffold/config.pkl`, the Presets under
`.scaffold/presets/`, and the manifest at `.scaffold/manifest.json`. The runner finds the config by looking for `scaffold.pkl`,
`.scaffold.pkl` and `.scaffold/config.pkl` in the root; two or more is an error naming each. A config given on the command line is
used as given. Preset paths stay relative to the config's directory, and the manifest, the rendered files and `.pkl-gen/lock`,
`stage/` and `cache/` stay relative to the root. Both Presets directories being present is an error, and so is both manifests.

The root `scaffold.pkl`, the root `presets/` and `.pkl-gen/manifest.json` are retired in the release that ships the move, with no
transition. In that release `render` moves each retired path to its new one with `git mv`, under the guard it already uses to delete
a file (a git work tree, a clean tracked tree, a tracked file), rewrites the config's Preset imports and `presets { }` paths, and then
renders; `--dry-run` lists the moves. Every `render`, `check` and `upgrade` warns about a retired path that is still there, `--strict`
makes the warning exit 3, and `check` exits 4 on it. The contract's `schemaVersion` goes to 3 in that release, so a new package on an
old runner stops with the runner's existing message instead of a usage error, and the rendered files stop naming `scaffold.pkl`.

This repository moves its own files to the new layout in a pull request of its own, before the release that retires the old one.

## Alternatives considered

- **Wait for the move mechanism of #394 to #397.** Lost: its contract list names files the package renders, and cannot describe a
  consumer's config or Presets, so waiting would not change this code.
- **Retire only `presets/`, and keep `scaffold.pkl` as a valid place.** Lost: the owner chose one folder for every scaffold file.
- **Warn first and fail `check` from a later date.** Lost: the owner chose to enforce in the same release as the warning and the move.
- **Move the layout in `upgrade` or a `migrate` command only.** Lost: the first upgrade is run by the old runner, which only calls the
  new runner's `render`, so every consumer's upgrade pull request would fail `check`.
- **Resolve the manifest from the config's directory**, as #621 first proposed. Lost: with `.scaffold/config.pkl` it would land in
  `.scaffold/.pkl-gen/`, and the manifest describes the root's files.
- **Keep this repository on the old layout with an exemption.** Lost: the owner chose to move it first, in its own pull request.

## Consequences

- A consumer upgrading across the release gets a rename of its config, its Presets and its manifest in the upgrade pull request,
  beside the rendered files, and `check` passes on it. A consumer with uncommitted changes gets the warning and a failing `check`
  until it renders from a clean tree. A consumer outside git is never moved, because the move uses `git mv`: it gets the same
  warning and failing `check`, and moves the three paths by hand, as the warning says.
- `render` now writes outside the rendered files for the first time: it moves the consumer's own inputs. The delete guard is what
  keeps that safe, and the move refuses when the new path already exists.
- An import in a Preset that the rewrite cannot read is left alone and named in the warning as a manual edit.
- The breaking release is one pull request, so no release can be cut between the move and the check that enforces it.
- Rolling back is reverting the upgrade pull request, which puts back the old layout and the old pins together; an old runner cannot
  read the new layout.
- Accepted risk: every consumer's next upgrade carries a larger diff than usual, and a consumer that pins its runner by hand behind the
  package meets the `schemaVersion` message instead of the move.

## Evidence

- [presets-design.md](../presets-design.md), D1 and D6.
- [#620](https://github.com/pantheon-org/pantheon-scaffold/issues/620) and its sub-issues.
- [consumer-impact.md](../../.agents/rules/consumer-impact.md): enforcement, a warning and a migration in the same release.
