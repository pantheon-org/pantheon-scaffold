# Runner safety: deletion, exec bit and locking

How `render` behaves when it deletes files, sets the executable bit and takes the write lock. Added in phase 2b, wave A.

## Moved files

A file the contract lists as moved ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)) is renamed with `git mv` before anything is written, from a git work tree, when the file is tracked and has no uncommitted change. Other uncommitted changes do not stop it, because `upgrade` renders just after it has rewritten the pins. It is judged at its new path with what the manifest recorded at the old one, so a hand edit to an owned file still refuses the render, and a seed keeps the consumer's content. Both paths existing is refused. `upgrade <older> --force` moves the files back after it has verified the older release and before it moves the pins, points the imports of a moved pkl module in `hk.pkl` at the old path, and undoes both when a later step before the render fails ([runner-upgrade.md](runner-upgrade.md#going-back-to-an-older-version)). The package's own repository moves nothing (ADR-0064).

## Orphan deletion and the delete guard

An orphan is an owned file listed in the manifest that the contract no longer renders. The manifest is `.scaffold/manifest.json`; the runner still reads `.pkl-gen/manifest.json`, where it lived before ADR-0062, and a render moves it to the new place. Both files present is an error naming both.

| Situation | Result |
|---|---|
| The file is gone already | Dropped from the manifest, action `forget`. |
| The file is unchanged since the last render | Deleted, action `delete`. |
| The file was edited by hand | Refused, unless `--force`. |
| The class is seed or external | Never deleted, only dropped from the manifest. |
| The contract renders the same name in a different case (`readme.md` to `README.md`) | Refused, and `--force` does not override it: on a case-insensitive filesystem it is one file, and deleting the orphan would delete the render. See [runner-binary.md](runner-binary.md). |

Before anything is written, the delete guard runs once. It refuses all deletion, and so the whole run, when:

- the directory is not a git work tree (git is a required tool of the runner)
- the tracked tree is not clean (`git status --porcelain --untracked-files=no` prints anything, staged changes included)
- the checkout is sparse (`core.sparseCheckout`) or partial (`extensions.partialClone`)
- an orphan is not tracked by git (`git ls-files --error-unmatch`), because untracked files are never deleted

A shallow checkout is allowed. `--force` overrides a hand-edit refusal only, never the guard. The guard removes every `GIT_*` environment variable before it runs git, so a hook or a linked worktree cannot point it at another repository. A render with no orphans does not need git. `--check` has no guard because it writes nothing.

One exception applies to a `render` ([ADR-0076](adr/0076-let-a-render-through-on-the-scaffolds-own-uncommitted-changes.md)). While the scaffold is part-way through its own change (the package version in the config differs from the committed one, as after `upgrade`, or the move to `.scaffold/` is staged), uncommitted changes to the config, the Presets, `.mise.toml`, `mise.lock` and the manifest do not count, for the orphan deletion or for the layout move. A repository on 0.4 keeps its runner pin in `mise.toml`, so a `mise.toml` whose only change is that pin line does not count either ([#1036](https://github.com/pantheon-org/pantheon-scaffold/issues/1036)). A file that is to be deleted must still be unchanged, and any other uncommitted change still refuses. `migrate` and `detach` make no exception.

A second exception lets a `render` finish one that was interrupted: see [Hand edits and an interrupted render](#hand-edits-and-an-interrupted-render).

## Moving a retired layout

A consumer's root `scaffold.pkl` and root `presets/` are retired ([ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)). Before it evaluates the config, `render` moves them to `.scaffold/config.pkl` and `.scaffold/presets/` with `git mv`, printing `move      <from> -> <to>`, and rewrites the imports the move breaks: the moved config's relative imports outside `presets/` gain a `../`, a moved Preset's `../` imports gain another, and a root config whose Presets moved points at `.scaffold/presets/`. It moves only when the move guard passes: the same checks as the delete guard (a git work tree, a clean tracked tree, tracked paths), with the exception for the scaffold's own changes described above. When the guard refuses, nothing moves and `render` says why and goes on from the old paths. A retired path whose new place already exists is refused with exit 3, naming both, and nothing is written. `--dry-run` prints the moves and moves nothing. The package's own repository, whose config amends a `Config.pkl` inside its root beside a `PklProject`, is never moved ([ADR-0064](adr/0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md)).

`--dry-run` prints the same plan, deletions and guard refusals included, and changes nothing.

## Hand edits and an interrupted render

`render` writes the files first and the manifest last, so a run that fails part-way (a folder it cannot write to, a full disk) leaves new files beside a manifest that still holds the old hashes. The next render therefore compares each owned file with its new content before it compares it with the recorded hash. A file that already equals the render is `unchanged` and its new hash is recorded, so fixing the cause and running `render` again finishes the work without `--force`. The same holds for a seed that becomes owned.

An owned file that differs from both the render and the recorded hash was edited by hand: the run is refused, unless `--force`, and nothing is written.

A seed is kept whatever it holds, with one exception: a `SECURITY.md` that is still byte for byte the text an earlier package seeded from another repository, in a repository without the crates it names, is replaced and reported as `update` ([ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md)). A run that stopped after that write reports the file as `unchanged` and records its new hash.

A `render` also finishes the moves and the deletions of an interrupted one ([ADR-0082](adr/0082-let-a-render-finish-an-interrupted-one.md)):

- A file already moved, whose manifest entry is still at the old path, is judged at the new path with that entry. A hand edit still refuses, and a seed keeps the consumer's content.
- A moved pkl module may still be imported from its old path by a seeded pkl file at the root, such as `hk.pkl`, when the run stopped between the move and that rewrite. The next render rewrites the import.
- The delete guard does not count an owned file that already equals the render, a recorded orphan that is already gone, a declared move whose staged content is what was committed at the old path, or a seeded pkl file that differs from the last commit only in the imports such a move rewrites. Any other uncommitted change still refuses, and the refusal names only that change: a seed edited since it was moved or since its imports were rewritten, a file with other content staged, a file the config does not render. `migrate` and `detach` make no such exception.

These interruptions still need a person:

- The runner was killed while it wrote the manifest, so the file is not valid JSON. The next render stops with an error; restore the file from git, or run `render --repair`.
- The runner was killed after it wrote `.scaffold/manifest.json` and before it deleted `.pkl-gen/manifest.json`. The next render names both; delete the old one.
- The runner was killed and its lock is still there. See [Locking](#locking) for when it counts as stale.
- The runner was killed while it rewrote the imports of a seeded file, which can leave the file cut short. The delete guard refuses it, but it runs only when a file is to be deleted. Restore the file from git before you render again.
- The config changed again before the next render, so a written file equals neither the recorded hash nor the new render. Restore the file from git, or use `--force`.

## Executable bit

The contract's `mode` for an owned file is applied on every render. If the content is right but the bit differs, the action is `chmod`, and it also covers a bit removed by hand. `check` reports a bit that differs as drift (`mode`). Seed files get their mode at creation only.

## Locking

`render` takes `.pkl-gen/lock` (process id and start time, created exclusively) before it reads the manifest and removes it when it finishes, also after a refusal or an error. A second `render` fails with exit 1 and names the holder.

A lock is stale when it is older than 10 minutes. Outside CI it is also stale when its process no longer exists. On CI (`CI` set) only the age counts, because a process id from another job means nothing. `check` and `--dry-run` never take the lock, so they run while a render is writing.

Add `.pkl-gen/lock` and `.pkl-gen/stage/` to the consumer's `.gitignore` if the repository is not otherwise ignoring `.pkl-gen` temporary files.

## Exit codes

0 ok, 1 error (including a held lock), 2 usage, 3 refused (hand edit, existing file or delete guard), 4 drift. `--dry-run` exits 3 when the real run would be refused, otherwise 0.

`site prepare` writes only under `site/src/content/docs/` and `site/prepared/`, and replaces both on each run. It stops when git tracks a file there, does not ignore one of them, or either leads out of the repository ([site.md](site.md)).

`settings apply --write` is the one command that changes the repository's settings on GitHub: it turns on the GitHub security settings the config asks for, never one off, and `settings check` exits 4 when one is not on and 1 when it cannot tell ([adopting.md](adopting.md#the-github-security-settings)).

## Not in this wave

The manifest migration test waits for a manifest v2. The version-mismatch and downgrade rules are in [runner-lifecycle.md](runner-lifecycle.md).
