# Session notices

A notice tells the other sessions working in this project what just landed on `main`, so one of them does not keep building on a shape that has moved or duplicate work another has started. The rule that says when to send one is [.agents/rules/notices.md](../.agents/rules/notices.md); this page describes the command it names.

```bash
cargo run -q -p scaffold-release -- notify --message-file /tmp/notice.md [--since <hours>] [--dry-run]
```

The flags are listed by `scaffold-release notify --help` and in the [release reference](release-reference.md#scaffold-release-notify).

## What the command does

1. Reads the body from `--message-file`, relative to the checkout unless the path is absolute.
2. Runs `opencode session list --format json` and keeps the top-level sessions of this project.
3. Asks `opencode api get /api/session?archived=true` for the archived session IDs, following `cursor.next` across pages, and drops every archived session. The CLI list still includes archived sessions and does not say which they are. A repeated cursor is refused rather than paged forever.
4. Drops the session that is sending (`$OPENCODE_SESSION_ID`) and every session whose last activity is older than the window: 24 hours by default, `--since <hours>` otherwise. A session updated exactly on the boundary is kept.
5. Frames the body with the two lines every notice carries, then sends one `opencode run --session <id> "<notice>"` per session.

The send does not wait. A session that is running receives the notice after its current turn, and the command exits as soon as each message is handed over. `opencode run` prints nothing because its output is discarded: what the recipient does with the notice is its own turn, not this one's.

## What the recipient reads

`--dry-run` prints exactly this, under a line naming the sessions it would reach:

```text
Heads-up only, no action needed. Do not reply, and do not start work for this message.

PR #326 (priority and effort labels, the backlog page) is merged on main as 8062951. Rebase onto origin/main if you were blocked on it. Backlog check now fails an unrated issue; do not duplicate issue #330.

If this blocks you, rebase your branch onto origin/main and carry on; otherwise carry on as you were.
```

The body is the four facts from the rule. The first and last lines are the command's, so every notice is recognisable before it is read.

## Exit codes

| Code | Means |
|---|---|
| 0 | The notice was sent to every session in the window, or there was nothing to send |
| 1 | A refusal: the message file is missing or empty, `opencode` is not installed or could not list the sessions or their archived state, or a send could not start |
| 2 | The command line is wrong: no `--message-file`, a bad `--since`, an unknown argument |

```text
no other session was active in the last 24 h; nothing sent
notified 2 sessions: feat/331 session notices (ses_abc), feat/305 release automerge (ses_def)
```

## Limits

- A session on another machine is not listed and is not reached. So is an archived session: `opencode session list` still prints it, so the command subtracts the IDs `/api/session?archived=true` reports. Say which sessions the notice reached in the pull request's Notes when it matters.
- A send cannot be recalled. `--dry-run` is the way to read the text and the recipients before it goes.
- The notice is not a handover note: a handover is for a session that has stopped, and a running session never reads it.
- The command needs a checkout with the OpenCode CLI on the `PATH`. In CI it is not run: a notice belongs to the session that merged the change, not to the pipeline.
