# ADR-0082: Let a render finish an interrupted one

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** The owner asked for both remaining interrupted-render cases to be fixed in [#897](https://github.com/pantheon-org/pantheon-scaffold/issues/897). The design is the author's, and the owner accepted this record on 2026-12-26.

## Context

`render` moves files, writes, sets modes, deletes orphans and writes the manifest last. A run that stops part-way leaves its own changes uncommitted beside the old manifest. The next run then refused them twice: the delete guard ([ADR-0008](0008-classify-files-and-guard-writes-and-deletes.md)) saw a dirty tree when an orphan was still to be deleted, and a file already moved ([ADR-0074](0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)) had no manifest entry at its new path. `--force` does not override the guard, so the way out was git, by hand.

## Decision

A `render` finishes an interrupted one. This adds to the exception of [ADR-0076](0076-let-a-render-through-on-the-scaffolds-own-uncommitted-changes.md). The delete guard does not count these uncommitted changes:

- an owned file that already equals the render, in content and mode, unless the index holds content the disk does not;
- an owned file the manifest records, the config no longer renders and the disk no longer holds;
- a declared move already made, while the index still holds at the new path what was committed at the old one;
- a seeded pkl file at the root that holds exactly what was committed, except that its imports of a module so moved name the new path, unless the index holds content the disk does not.

A declared move whose old path is gone, and which the manifest records only there, is judged at its new path with the old entry, as an uninterrupted move is. The render also rewrites the imports of such a moved module again, which changes nothing when they already name the new path.

Any other change to a tracked file still refuses. So do a file to delete that was changed, a sparse or partial checkout, an untracked orphan and a folder without git. `migrate` and `detach` make no exception, and `--force` still does not override the guard.

## Alternatives considered

- **Undo the changes when a run fails.** It needs no change to the guard and leaves the tree as it was. Lost: a killed runner or a power cut cannot undo anything, the undo can fail for the reason the run did, and each write would need a backup first.
- **Write the manifest first, or after each file.** Lost: the manifest would then record files that were never written, or be rewritten once per file, and the delete guard would still see a dirty tree.
- **Record the run in a journal file.** Lost: it is a second record to keep right, and the contract, the manifest and git already say what was done.
- **Tell the owner to restore the tree from git.** Lost: this is what the runner did, and the owner asked for it to change.

## Consequences

- Fixing the cause and running `render` again finishes the work, whether the run failed or was killed between two changes.
- The runner may now delete an unchanged, tracked orphan from a tree that is not clean. Nothing uncommitted can be lost: each excused change is on disk, in the render or in the last commit.
- The runner cannot tell its own change from an identical one made by hand. An orphan the owner deleted, or a file they edited to equal the render, is excused too; the outcome is the same.
- The seeded file is the owner's, so it is compared as a whole with the last commit: any other difference, a changed mode included, still refuses. A checkout that converts line endings does not match either, so it refuses too.
- A path that git quotes in its status output (a space, an accented letter), or a root below the top of the work tree, does not match, so the guard refuses as before.
- An interruption while the manifest itself is written is not covered ([runner-safety.md](../runner-safety.md#hand-edits-and-an-interrupted-render)).

## Evidence

- `crates/scaffold-core/src/guard.rs`: `Unfinished` and `render_delete_guard`; `crates/scaffold-core/src/path_moves.rs`: `made`.
- `crates/scaffold-core/src/apply.rs`: a test stops a render after each of its changes, between a move and the rewriting of its imports too, and compares the finished result with an uninterrupted one.
- `crates/scaffold-cli/tests/interrupted.rs`: the same through the binary.
