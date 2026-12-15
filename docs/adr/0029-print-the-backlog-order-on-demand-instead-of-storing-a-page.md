# ADR-0029: Print the backlog order on demand instead of storing a page

- **Status:** Superseded by [ADR-0035](0035-publish-the-backlog-order-to-one-pinned-issue.md)
- **Date:** 2026-12-14
- **Provenance:** Decided by the owner in the session that adds this file, for issue #346: "Drop the page, keep the check". The stored page came from [ADR-0025](0025-rate-open-issues-with-priority-and-effort-labels.md), which [ADR-0028](0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md) superseded while keeping the order derived and saying nothing about where it is kept.

## Context

`docs/backlog.md` was a committed snapshot of the open issues, rendered by hand from the tracker
with the date it was rendered on it. The tracker changes hourly, so the snapshot was wrong within a
day of being written: on 2026-12-14 the committed page said "37 open" and listed #303, #330, #331
and #332 under `priority: now`, all four of them closed, while 41 issues were open. Nothing failed
when it drifted, which is the one exemption this repository grants a page — and the documentation
rule says a stale page is a wrong instruction, not a cosmetic one.

The order itself — priority, then effort, then age — is worth having and is not available anywhere
else. The issues page filters by field (`field.priority:high`), but sorting by one is a Projects
feature, and a Project was refused in ADR-0025 and ADR-0028 because it cannot be diffed, reviewed
at a commit or checked without a `project` token scope this repository does not carry.

## Decision

The order is computed on demand and stored nowhere. `scaffold-release backlog render` prints it to
stdout; the `--write` flag is removed, so there is no path in the tool that writes a file. The
`Backlog` workflow and `.agents/rules/triage.md` describe the command rather than a page, and
`docs/backlog.md` is deleted.

`backlog check` is unchanged, including both gates: an open issue with no type, no priority or no
effort, and a close as not planned that names neither a `Not-doing:` entry nor a `Superseded-by:`
issue. Only the printing half of the module is affected.

## Alternatives considered

- **Keep the page and render it by hand**, which is what it did. It was already false on its own
  render date, and no check compares it with the tracker.
- **Render and commit it on a schedule.** A weekly bot commit on `main`, a merge against
  release-please, and `contents: write` on a workflow that today only reads the tracker, all to keep
  a copy of state that GitHub already holds.
- **A GitHub Project that sorts by the fields.** Refused in ADR-0025 and ADR-0028 for the same
  reason both times: it is unversioned state that needs a token scope CI does not have.
- **Drop the subsystem with the page** — the fields, the check and the rating rule. It was not
  chosen because the second gate, that a refusal names its not-doing entry or its successor, is what
  stops "we decided not to" reading exactly like "we did it", and it does not depend on a page.

## Consequences

- The order is available only by running a command. An agent or a person who wants it asks for it,
  and gets the tracker's state at that moment.
- `--write` is now a usage error. A session or a script that used it drops the flag; the usage line
  in `backlog.rs` is the only place it was documented.
- `docs/backlog.md` is gone, so the `Docs drift` map no longer holds a page for `backlog.rs`, and the
  README and `docs/issues.md` point at the command.
- The repository holds no copy of the order, so there is nothing to render, commit or drift.

## Evidence

- #346, where the owner chose "Drop the page, keep the check".
- `docs/backlog.md` at `8e997da`: "37 open, 0 missing a label", against 41 open issues on the same
  day, four of the page's own entries closed.
- `crates/scaffold-release/src/backlog.rs`, which printed the page to stdout before this change and
  writes no file after it, and its tests.
- GitHub's documentation of issue fields: searchable on the issues page, sortable only in a Project.
- [triage.md](../../.agents/rules/triage.md), [issues.md](../issues.md), [not-doing.yaml](../not-doing.yaml)
  (`no-gh-project-for-the-census`).
