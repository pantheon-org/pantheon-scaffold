# Safety constraints

- Leave a pushed tag where it is, and publish each version once (see `docs/release-process.md`).
- Keep secrets, tokens and the names of organisation secrets out of every commit.
- If you detect unrelated dirty changes, do not revert them. Continue safely.
- If repository conventions conflict, prefer explicit user instructions.
- Ask the person before an action that cannot be undone: a force-push, deleting a branch or a worktree (`scaffold-release worktrees prune` prints a dry run first, [docs/worktrees.md](../../docs/worktrees.md)), publishing a release, and re-running a workflow that writes to shared infrastructure. Pushing your own branch, committing and opening a pull request need no confirmation.
