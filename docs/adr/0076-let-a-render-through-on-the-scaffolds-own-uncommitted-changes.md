# ADR-0076: Let a render through on the scaffold's own uncommitted changes

- **Status:** Proposed
- **Date:** 2026-12-24
- **Provenance:** Decided in the change that adds this file. The owner asked for [#856](https://github.com/pantheon-org/pantheon-scaffold/issues/856) to be fixed; the design is the author's.

## Context

`render` deletes orphans and moves the retired layout only from a clean tracked tree. `upgrade` writes the new pins and then runs the new runner's `render`, so the tree is never clean at that point, and an upgrade across a release that moves or deletes files writes nothing and exits 3 (#856). The move itself also dirties the tree, which refused the deletion in the same run.

## Decision

A `render` does not count uncommitted changes to the scaffold's inputs (the config, the Presets, `.mise.toml`, `mise.lock` and the manifest) while the package version in the config differs from the committed one, or the move to `.scaffold/` is staged. A file to be deleted must still be unchanged.

## Alternatives considered

- **`upgrade` commits the pins before it renders.** Lost: the runner would write to the consumer's history, and the old runner, which runs `upgrade`, cannot be changed.
- **`upgrade` passes a flag to `render`.** Lost for the same reason: an upgrade run by an already released runner passes none.
- **Drop the clean tree rule and check only the files touched.** Lost: it widens every render, not only the one that follows the scaffold's own change.

## Consequences

An upgrade across a release that moves or deletes files renders in one run, whichever runner started it. A consumer's own uncommitted edit to the config or a Preset during an upgrade is no longer a reason to refuse; a moved file keeps it, and it lands in the same commit unless the consumer separates it. `migrate` and `detach` keep the strict rule.

## Evidence

- `crates/scaffold-core/src/guard.rs`: `render_delete_guard`, `render_move_guard` and their tests.
- [#856](https://github.com/pantheon-org/pantheon-scaffold/issues/856): the reproduction.
