# Worktrees

Every agent session works in its own linked git worktree, and each harness keeps them in its own folder:

| Harness | Worktree folder |
|---|---|
| OpenCode | `.opencode/worktrees/` |
| Claude Code | `.claude/worktrees/` |

Each worktree builds into its own cargo `target/` folder, so build output piles up. A worktree can also hold work that exists nowhere else, so deleting folders by hand can destroy it. `scaffold-release worktrees` lists the worktrees and removes the finished ones safely. The flags are in the [release reference](release-reference.md#scaffold-release-worktrees).

```bash
cargo run -q -p scaffold-release -- worktrees list
cargo run -q -p scaffold-release -- worktrees prune                  # prints what it would remove
cargo run -q -p scaffold-release -- worktrees prune --apply          # removes it
```

Run it from any checkout of the repository, the main one or a linked worktree. It needs `git`, and `gh` when you want a merged pull request to count (see "Where the work stands"). `--base <ref>` names the branch that work must be on to count as merged; it defaults to `origin/main`, so run `git fetch origin main` first or the answer is as old as your last fetch. A `--base` that does not exist is an error.

## list

One row per linked worktree that git lists, in either folder (the main checkout is not listed): its name, branch (`(detached)` for a detached HEAD), where its work stands, the number of modified and of untracked files, and the bytes under its `target/`. A total follows. After the rows, `list` names two other things:

- `unclaimed target <path> (<size>)`: a directory under `.opencode/worktrees/` that git does not list, with a `target/` folder in it. It is what is left when a worktree was removed by hand. Only `.opencode/worktrees/` is scanned: a leftover folder under `.claude/worktrees/` is not reported, and `--sweep-targets` does not delete it.
- `left alone <path>: <reason>`: a directory git does not list and the command will never touch, because it has a `.git` directory of its own (an independent clone) or a `.git` file that this repository does not know.

A worktree that git lists but whose directory is gone shows as `missing`; `git worktree prune` clears it.

## Where the work stands

| State | Means |
|---|---|
| `merged` | Its commit is part of the base branch. |
| `applied` | Every commit has its change on the base branch under another hash, as a squash or a cherry-pick leaves it (`git cherry` finds no commit that is missing). |
| `pr-merged` | `gh pr list --state merged --head <branch>` reports a pull request whose last commit is this worktree's commit. Without `gh`, or when it fails, nothing is proved. |
| `pushed` | Every commit is on a remote branch, but not on the base branch: the work is probably in review. |
| `local-only` | Some commits are on no remote at all. |

`merged`, `applied` and `pr-merged` are finished. A squash-merged branch is not an ancestor of the base branch, and its remote branch may have been deleted, so "not on a remote" alone would call it unfinished; the patch and pull request checks are what tell the two apart. A branch that moved on after its pull request merged has a different head, so it stays `local-only` and is kept.

## prune

Dry run unless `--apply`. For each worktree it prints `keep <name>: <reason>` or `would remove <name> (<size>)` (`removed` with `--apply`), then the size freed. Nothing is removed unless the worktree is clean and its work is finished.

| Refused | `--force` |
|---|---|
| The checkout the command runs in; a locked worktree | still refused |
| A directory whose `.git` file does not point into this repository's own `worktrees/` records, including an independent clone | still refused |
| Any file under the worktree owned by another user than the one who owns the main checkout | still refused |
| Modified or untracked files | removed |
| Work that is `pushed` or `local-only` | removed |

Removal is `git worktree remove` (with `--force` when the flag is given), which deletes the checkout and its ignored `target/` together. If git refuses or fails, the worktree is left where it was and still registered, the reason goes to standard error as `<name>: git worktree remove failed: <git's message>`, the remaining worktrees are still tried and the exit code is 1. The branch is never deleted.

### Unclaimed build output

`--sweep-targets` also deals with the unclaimed `target/` folders `list` reports. It deletes one only when all of this holds, checked again just before the delete: the directory has no `.git`, its `target/CACHEDIR.TAG` carries cargo's signature, and `target` is the only thing in it. The emptied directory goes too. Anything else is printed as `keep <path>: <reason>`. Without the flag these folders are reported and left alone.

## Why it is not automatic

Nothing runs it on checkout or commit. Deleting a worktree cannot be undone, so [safety.md](../.agents/rules/safety.md) leaves it to a person: read the dry run, then run `--apply`.
