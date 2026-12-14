# Session notices

Several sessions work this repository at once, in the main checkout and in worktrees under `.opencode/worktrees/`. A change that lands on `main` can invalidate what another live session is building on, and work one session starts can be work another has already started. Neither shows up in a diff or in a failing check, so the session that knows has to say so.

## When to tell the others

Send a notice when a change lands that another live session would act on differently:

- A pull request merged into `main`: name it by number and merge commit.
- Something another session builds on changed shape: a rule, a skill, a command or one of its flags, a label, a Builtin, the contract or `contract.schema.json`, a required check, a rendered file.
- Work started that another session might do twice: an issue claimed, a page being rewritten, a Builtin being added.
- A decision that changes what "done" means for work already in flight.

Do not send a notice for a documentation typo, a version bump with no behaviour change, a refactor no branch can be building on, or a conversation. The notice is not a chat: nobody replies to it, and a notice that arrives after the reader has finished costs a turn and buys nothing.

## What a notice says

One body, four facts, in this order:

1. What landed or started: the pull request or issue number, its title, and the merge commit.
2. What the reader must do about it — rebase onto `origin/main`, set a new field, stop using a flag — or "nothing, unless you were blocked on it".
3. What is in flight and must not be duplicated, with its issue or pull request number.
4. What the reader would otherwise discover by failing: a new required label, a command that changed shape, a page that moved.

The command adds the first line ("heads-up only, no action needed") and the closing line ("if this blocks you, rebase onto `origin/main`"). Do not write them into the body: every notice carries them, and a reader recognises the shape before reading it.

A notice is not a substitute for the pull request body, the release notes or a handover note. It is a heads-up to work that is still running; a session that has stopped does not read it.

## How to send one

Write the body to a file, then dry-run and send:

```bash
cargo run -q -p scaffold-release -- notify --message-file /tmp/notice.md --dry-run
cargo run -q -p scaffold-release -- notify --message-file /tmp/notice.md
```

`--dry-run` prints the sessions it would reach and the exact text; run it first when the body is long or who receives it matters. The command reads `opencode session list`, keeps the sessions of this project active in the last 24 hours (`--since <hours>` changes that), drops the caller (`$OPENCODE_SESSION_ID`), and sends one `opencode run --session <id>` per session without waiting for the reply. It prints how many sessions it mailed, by title.

A session on another machine, or an archived one, is not reached, and a send cannot be recalled. When the notice matters, say in the pull request's Notes which sessions it reached; do not assume it arrived.

`docs/session-notices.md` describes the command, what the recipient reads and what the exit codes mean.
