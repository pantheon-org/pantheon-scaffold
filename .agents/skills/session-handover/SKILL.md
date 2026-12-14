---
name: session-handover
description: >-
  Write, pick up and close a session handover: the Markdown note one agent leaves when a session stops mid-work, and the next agent reads to continue the work without the old transcript. Use when a session is close to its provider allowance or its context limit, when a harness stopped or the work is being parked, when asked to write a handover or hand work over, when told to pick up, resume or continue an open handover, and when the work a handover describes has landed and the note must be closed. Do not use for progress reports, commit messages, design records or issue triage.
---

# Session handovers

A handover keeps a half-finished change alive across a session boundary. One agent writes it as its session stops; another reads it and continues. The transcript is the full record. The note is the index into that record and the statement of intent, which is why it survives a session that was cut off mid-turn.

Notes live in one directory at the project root:

```bash
HANDOVERS=.context/handovers
```

## When to use

- A session is close to its allowance, its context window or its time, and the work is unfinished.
- A harness is due to restart, the machine is going away, or the person is stopping for the day.
- Someone asks to hand the work over, write a handover, or pick up, resume or continue an open handover.
- Work that an open note describes has landed, so the note is now wrong.
- A new session starts on a task another session had underway.

## When not to use

Do not use it for a progress report to a person: say it in the conversation. Do not use it for a decision (that is a design record), for a gap in the repository (that is an issue) or for work that has not started (that is a plan). A handover describes work in flight; with nothing in flight it is a false claim that someone else is mid-task.

## The lifecycle

Two statuses, and only two:

| `status` | Means | Who writes it |
|---|---|---|
| `open` | Work remains; this note is someone's to pick up | Whoever writes or refreshes the note |
| `completed` | Every next step is done or dropped with a reason recorded | Whoever finishes the work |

The status is a line in the note's front matter. Flip it in place. Never move or rename the file when it closes, so links to a note keep working.

## Find the open notes

An open note has a front-matter line that is exactly `status: open`:

```bash
grep -rln --include='*.md' '^status: open$' "$HANDOVERS" 2>/dev/null || echo "no open handovers"
```

When the harness registers `handover_list`, call it instead; it reads the same files. Read every candidate before choosing: `created`, `session.directory`, `session.branch` and `## Next steps` decide whether it is yours.

## Decide before you move

| What you see | What you do |
|---|---|
| The note's branch is this checkout, and no claim is newer than four hours | Claim it and start at the first unchecked box |
| A fresh claim names another agent | Leave it and take the next note |
| The note is older than the work in the tree | Trust the tree, write the difference in the timeline, then start |
| The branch is gone and every step is done | Verify the work and close the note |

## Pick one up

1. **Choose one note.** Take the oldest open note whose `session.directory` is this checkout and whose `session.branch` is the branch you are on. Leave a note on another branch or directory to the session that is still running.
2. **Claim it before working.** Append one line to `## Timeline` with the current UTC time: `- 2026-12-14T09:10:00Z claimed by <agent> in <session>`. Leave `status` alone. A claim is a note to other readers, not a lifecycle change. A claim with nothing after it for four hours is stale and can be taken over.
3. **Check the note against the tree.** Run `git status --short` and `git diff` in `session.directory`. The working tree is the truth about files; the note is the truth about intent. If they disagree, trust the tree and write the difference into the timeline.
4. **Open the transcript.** `session.transcript` names the command that reopens the original session. Read it for the reasoning the note compresses. Do not re-litigate that reasoning from the note alone.
5. **Work the next steps in order**, starting at the first unchecked box. If a step turns out to be wrong, write why in the timeline before replacing it, so the next reader can tell a change of mind from an omission.

## Close one

Flip `status: open` to `status: completed` only when all four are true:

1. Every `- [ ]` next step is done, or dropped with the reason written down.
2. The verification the note names passes in the working tree — the project's test command, or at least the check the note recorded.
3. The change is committed and pushed, or the note says exactly where the uncommitted work lives.
4. The `completed` block is filled: who closed it, when, and what finished it.

```yaml
completed:
  at: 2026-12-14T16:40:00Z
  by: agent:build
  summary: Wired the unknown verdict into the doctor command and covered it with a feature.
  evidence:
    - cargo test -p scaffold-core --lib doctor
    - PR #331
```

With `handover_complete`, pass the id, the summary and the evidence; it flips the status and appends the completion section. Without the tool, edit the file and append one timeline line:

```bash
file="$HANDOVERS/20261214T025300Z-fix-doctor-verdict.md"
sed -i.bak 's/^status: open$/status: completed/' "$file" && rm -f "$file.bak"
grep -n '^status:' "$file"
```

If a condition is false, leave `status: open`. Append a timeline line naming what you did and what is left, then continue or stop. "Mostly done" is not a status.

## Write one

Collect mechanically. At the moment a note matters, spending a model call on a summary is the worst trade available.

1. **Mission** — the first request the person made, quoted, not paraphrased.
2. **Where it stands** — the last exchange and the outcome of the last run. If the session is mid-turn, say so: the last message is incomplete.
3. **Next steps** — the pending todos in order, as `- [ ]` boxes. If every todo is complete, the only step is to verify and close.
4. **Files touched** — every path a tool changed, one per line, so the reader reviews a diff rather than a transcript.
5. **Commands run** — the commands that ran, so the reader reruns the check instead of guessing it.
6. **Open questions** — anything unsettled, including the last error verbatim.
7. **Redact** — keys, tokens, passwords, private keys and connection strings. The directory is copied and pasted far more often than it is committed.

Write the note and refresh it on the next handover instead of adding a second file for the same session:

```markdown
---
handover: 1
id: ho-20261214T025300Z-a1b2c3
status: open
created: 2026-12-14T02:53:00.000Z
updated: 2026-12-14T02:53:00.000Z
reason: quota
session:
  id: ses_abc123
  title: Fix the doctor verdict
  directory: /work/pantheon-scaffold
  branch: fix/303-doctor-verdict
  transcript: <the command that reopens this session>
---
```

The exact keys, the sections and a complete note are in [the format reference](references/format.md). A worked close, before and after, is in [the worked example](references/worked-example.md).

## Anti-patterns

Four habits produce almost every bad handover. Each is cheap to avoid and expensive to discover later.

### Anti-pattern 1: the optimistic close

Flipping the status to tidy a list is the failure that makes every other note untrustworthy.

**BAD** — close a note because two of three steps passed:

```yaml
status: completed
```

**GOOD** — leave it open and record exactly what remains:

```yaml
status: open
```

```text
- 2026-12-14T16:40:00Z two of three steps done; the feature test fails on malformed input
```

**Why:** the next reader trusts `completed` and never opens the file, so the remaining work disappears.

### Anti-pattern 2: the paraphrase

A summary is the writer's opinion, and it is the one thing the next agent cannot check.

**BAD** — describe the topic in your own words:

```markdown
## Mission

Worked on the doctor verdict and made progress.
```

**GOOD** — quote the person's first request verbatim:

```markdown
## Mission

> Make the doctor report unknown instead of invalid when the runner is newer than the package.
```

**Why:** the transcript holds the request word for word, so a paraphrase cannot be corrected by reading it.

### Anti-pattern 3: the second note

Two live notes race each other, and the loser is whoever reads the wrong one first.

**BAD** — create a new file on every handover:

```bash
ls "$HANDOVERS"/*.md    # two files, same session, both open
```

**GOOD** — refresh the file that exists; a closed note's successor gets a new id:

```bash
grep -l '^status: open$' "$HANDOVERS"/*.md    # one file, rewritten in place
```

**Why:** the reader picks the oldest or the newest by accident, and half the state is in the other file.

### Anti-pattern 4: the transcript dump

The note is copied and pasted far more often than the transcript is, so a secret in it travels further.

**BAD** — paste the conversation, token included:

```text
... Authorization: Bearer abc123 ... (400 more lines)
```

**GOOD** — point at the transcript and quote only the last exchange:

```text
The session is ses_abc123; run the command in session.transcript.
```

**Why:** the full record already exists, and pasting it buries the mission under the conversation.

## References

- [The handover format](references/format.md) — every front-matter key, the status rules and a complete example.
- [A worked close](references/worked-example.md) — one note picked up, closed, and the file after each step.
