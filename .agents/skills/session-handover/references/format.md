# The handover format

One file per session under `.context/handovers/`, named `<yyyymmddThhmmssZ>-<slug>.md`. The stamp is the UTC time the note was first written and the slug comes from the session title, so the directory sorts by age. The file name never changes when the note is refreshed or closed.

The note is Markdown with a YAML front matter. A reader that does not understand a key must ignore it rather than reject the note: writers add keys as harnesses learn to say more.

## Front matter

| Key | Type | Required | Means |
|---|---|---|---|
| `handover` | number | yes | Format version. `1` today. |
| `id` | string | yes | `ho-<stamp>-<6 hex>`. Stable across refreshes; the id a tool closes the note by. |
| `status` | `open` or `completed` | yes | The lifecycle. Nothing else is a status. |
| `created` | ISO 8601 UTC | yes | When the note was first written. Never rewritten. |
| `updated` | ISO 8601 UTC | yes | When this revision was written. |
| `reason` | `quota`, `manual` or `command` | yes | Why the note exists: an allowance threshold, an agent's judgement, or a person asking. |
| `trigger` | map | no | Which window was close, when it resets, and how close it was. Written for `quota` only. |
| `session` | map | yes | The session the work lives in (below). |
| `completed` | map | no | Present only on a closed note (below). |

`trigger`:

| Key | Means |
|---|---|
| `provider` | The quota provider, for example `opencode-go`. |
| `window` | The window name, for example `five_hour`, `week` or `month`. |
| `used_percent` | Percent of the window used, `0`–`100`. |
| `remaining_percent` | Percent left, so `100 - used_percent`. May be negative when over the limit. |
| `resets_at` | ISO 8601 UTC, when the window refills. |

`session`:

| Key | Means |
|---|---|
| `id` | The harness's session id. |
| `title` | The session title, for the reader's sake. |
| `directory` | The working directory the session ran in. |
| `branch` | The checked-out branch when the note was written. |
| `outcome` | `succeeded`, `failed` or `interrupted` for the last completed run, when known. |
| `agent` | The agent that was running. |
| `model` | `provider/model` that was in use. |
| `parent_id` | Set when the session is a subagent's. A note for a child is the exception. |
| `transcript` | The command that reopens the session in the harness that wrote it. |

`completed`:

| Key | Means |
|---|---|
| `at` | ISO 8601 UTC, when the note was closed. |
| `by` | `agent:<name>` or a person. |
| `summary` | One sentence saying what finished the work. |
| `evidence` | A list of commands, pull requests or paths that show it is done. |

## The body

The sections, in this order. A section with nothing to say keeps its heading and says `_Not recorded_` or `None recorded`, so a reader can tell an empty section from an unread one.

| Section | Holds |
|---|---|
| `## Mission` | The first request the person made, quoted. |
| `## Where it stands` | The last exchange and the outcome of the last run. Says when the session was still running. |
| `## Next steps` | `- [ ]` boxes, in order. The first unchecked box is where the next session starts. |
| `## Files touched` | Every path a tool changed. |
| `## Commands run` | The commands that ran, in a `sh` fence, so the reader can rerun the check. |
| `## Open questions` | Anything unsettled, including the last error verbatim. |
| `## How to pick this up` | The generic procedure, written by the note's template. |
| `## Timeline` | Append-only lines: created, refreshed, claimed, closed. Never rewrite or reorder an old line. |
| `## Completion` | Present only on a closed note. The wording of the `completed` block, for a reader who scans the body. |

The `## Timeline` section is the note's memory. On a refresh, keep every old line and append one; the current state above may be rewritten, the history may not.

## A complete example

````markdown
---
handover: 1
id: ho-20261214T025300Z-a1b2c3
status: open
created: 2026-12-14T02:53:00.000Z
updated: 2026-12-14T02:53:00.000Z
reason: quota
trigger:
  provider: opencode-go
  window: five_hour
  used_percent: 92
  remaining_percent: 8
  resets_at: 2026-12-14T07:25:06.000Z
session:
  id: ses_abc123
  title: Fix the doctor verdict
  directory: /work/pantheon-scaffold
  branch: fix/303-doctor-verdict
  outcome: succeeded
  transcript: opencode --session ses_abc123
---

# Fix the doctor verdict

> Handover `ho-20261214T025300Z-a1b2c3` · status **open** · written 2026-12-14T02:53:00.000Z
> Session `ses_abc123` in `/work/pantheon-scaffold` on branch `fix/303-doctor-verdict`

## Mission

> Make the doctor report unknown instead of invalid when the runner is newer than the package.

## Where it stands

The verdict type is added and the parser returns it. The `doctor` command does not print it yet.

## Next steps

- [ ] Print the unknown verdict in `doctor`'s output
- [ ] Add the feature that covers the new verdict

## Files touched

- `crates/scaffold-core/src/doctor.rs`

## Commands run

```sh
cargo test -p scaffold-core --lib doctor
```

## Open questions

- None recorded.

## How to pick this up

1. Read this note in full, then the transcript named above.
2. Run `git status --short` and `git diff` in `/work/pantheon-scaffold`.
3. Work the next steps in order.
4. Close this note when every step is done or dropped with a reason.

## Timeline

- 2026-12-14T02:53:00.000Z created: 92% of the opencode-go five_hour window used; 42 messages in the session
````

## Closing a note by hand

Change one line, fill one block, append one line:

```bash
file=.context/handovers/20261214T025300Z-fix-doctor-verdict.md
sed -i.bak 's/^status: open$/status: completed/' "$file"
rm -f "$file.bak"
```

Then fill `completed.at`, `completed.by`, `completed.summary` and `completed.evidence` in the front matter, add the matching `## Completion` section to the body, and append `- <time> closed by <who>: <summary>` to `## Timeline`. Do this only when every next step is done or dropped with a reason and the verification passes; otherwise leave the note open and append what you did instead.

## Reading a note without a parser

An open note is the one whose front matter contains a line that is exactly `status: open`. The first unchecked box is the next step:

```bash
grep -rln --include='*.md' '^status: open$' .context/handovers 2>/dev/null
grep -n '^- \[ \]' .context/handovers/*.md 2>/dev/null
```

When the harness has the tools the plugin registers, prefer them: `handover_list` for open notes, `handover_write` for a note on demand, and `handover_complete` for a close that fills the block and flips the status in one step.
