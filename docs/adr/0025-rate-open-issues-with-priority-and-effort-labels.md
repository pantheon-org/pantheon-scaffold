# ADR-0025: Rate open issues with priority and effort labels, and derive the backlog page

- **Status:** Superseded by [ADR-0028](0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md)
- **Date:** 2026-12-14
- **Provenance:** Proposed in the change that adds this file, for issue #319. The owner has not decided.

## Context

Nothing ordered the open issues. Thirty-six issues carried a type label, three of them a bug, and none of them anything that said which one comes first; there were no milestones, no project board and no custom fields. Every issue already ends with a prose cost ("Cost: a new workflow moves every configuration the frozen baseline renders"), which is the rating in a form no command can read.

That held while the work was sequenced by a plan: `docs/refocus-2026-11-10.md` had phases and `README.md` said what was left of them. It stopped holding when the plan ran out, and the census of the six repositories had to build its own ranking table ("Ordered by the number of repositories that express the difference, then by cost") because the tracker could not answer the question.

The constraint is that the answer must stay true. A rank written into an issue body, a milestone or a project column is a second copy of the facts, and nothing fails when it drifts.

## Decision

Every open issue carries one `priority:` label (`now`, `next`, `later`) and one `effort:` label (`small`, `half-day`, `days`), both declared in the `sync-labels` Builtin so a consumer gets them too. The order is never stored: `scaffold-release backlog render` writes `docs/backlog.md` sorted by priority, then effort, then age, and `backlog check` fails on an issue that carries neither label.

## Alternatives considered

- **A GitHub Project with a priority field.** It was not chosen because a Project is state no file in this repository can create, diff or check, and reading it needs a token scope this repository does not hold. `.agents/rules/adr.md` sends a decision that must hold on every change to a rule in this repository, which a board cannot carry.
- **An in-repo YAML ledger** that ranks the issues and is rendered like `docs/not-doing.yaml`. It was not chosen because it duplicates state: an issue closes on the tracker and the ledger goes on ranking it, and every filing becomes two edits.
- **Doing nothing**, keeping the prose `Cost:` line and choosing per session. It was not chosen because the census had to invent a ranking, and the same question produced two different answers within an hour of one session.
- **repo-butler**, which files and reports on issues with an LLM. It was not chosen: it has no priority model and its ordering surface is a prose roadmap it writes (ADR-0025's evidence links the record in `docs/not-doing.yaml`).

## Consequences

- An issue that nobody has read is now visible: `backlog check` fails and the page lists it under **No priority**. That is a real gate, and it fails a repository that files issues faster than it reads them.
- The labels reach every consumer through `sync-labels`, so their vocabulary is a package decision, not a local one. Renaming one is a package change with a baseline refresh.
- Filing an issue stays cheap and promising it stays a separate act, which the rule says in as many words: rating happens when somebody reads, not when somebody files.
- The page is a rendered snapshot with the date it was rendered on it, so it is stale the moment an issue changes. `backlog check` is what keeps that honest, and the weekly run is what keeps it from going quiet.
- Accepted risk: with one owner, the check is discipline as much as enforcement; the weekly job is the only thing that notices a slide.

## Evidence

- [triage.md](../../.agents/rules/triage.md), the rule every agent and person follows.
- `docs/backlog.md`, once rendered from the tracker, deleted by [ADR-0029](0029-print-the-backlog-order-on-demand-instead-of-storing-a-page.md).
- [issues.md](../issues.md#rating-an-issue), how to rate an issue.
- `crates/scaffold-release/src/backlog.rs` and its tests.
- `pkl/Builtins/sync-labels/assets/labels.txt`, the six labels in both ecosystem sets.
- `docs/not-doing.yaml`, `no-repo-butler`, for the alternative that was rejected.
- #319.
