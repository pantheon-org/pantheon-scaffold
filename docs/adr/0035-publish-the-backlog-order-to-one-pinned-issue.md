# ADR-0035: Publish the backlog order to one pinned issue

- **Status:** Accepted
- **Date:** 2026-12-15
- **Provenance:** Decided by the owner on 2026-12-15 in the project chat: they proposed keeping the issues "registered on a permanent
  issue in a sorted manner so we never have to manually sort them", as a quality-of-life Builtin dogfooded here, approved filing it as
  #407, and asked for #407 to be built. Supersedes [ADR-0029](0029-print-the-backlog-order-on-demand-instead-of-storing-a-page.md).

## Context

[ADR-0029](0029-print-the-backlog-order-on-demand-instead-of-storing-a-page.md) deleted the committed `docs/backlog.md`, because a
snapshot of the tracker was wrong within a day and nothing failed when it drifted, and left the order available only by running
`scaffold-release backlog render`. That command is this repository's private tooling, so no consumer could run it, and nobody
reading the tracker on GitHub, on a phone or between sessions could see the order without a checkout. ADR-0029's own record, #346,
named the way back: "the answer is a scheduled render, not the current manual one."

## Decision

The order is still derived from the issues and never committed. It is computed by `scaffold_core::backlog` and printed by
`pantheon-scaffold backlog render`; `pantheon-scaffold backlog publish` writes the same page into the body of one issue, the oldest open
issue whose body starts with `<!-- pantheon-scaffold:backlog -->`, creating and pinning it the first time, and writing nothing when the
body is already the page. The opt-in `backlog-issue` Builtin (`options.backlogIssue`, off by default) runs it when an issue changes,
nightly and by hand, with `issues: write` and no `contents: write`. This repository turns it on.

The page puts each open issue in one section: missing a field, needs a person (the `needs-human` label), ranked by priority, blocked
(an open issue in its `blockedBy`), or in progress (an open pull request that closes it). `scaffold-release backlog check` leaves the
page's issue out, because it is not work.

## Alternatives considered

- **Keep the order command-only** (ADR-0029 as it stood). Nobody without a checkout sees it, and no consumer can run it.
- **Commit the page on a schedule.** Refused in ADR-0029 and still refused: a bot commit on `main`, a merge against release-please and
  `contents: write`, all to store a copy. An issue body is not in the repository, so none of the three applies.
- **A comment on each issue with its rank.** Noise on every issue at every change, and the rank of one issue says nothing about the
  queue.
- **A GitHub Project that sorts by the fields.** Refused in ADR-0025 and ADR-0028: unversioned state that needs a `project` token scope.
- **A shell script with `gh` and `jq` in the Builtin.** It would sort a second time, apart from the Rust that `backlog check` and
  `render` use, so the two could disagree.

## Consequences

- The order can be read on GitHub, from the pinned issue, and is at most one issue event or one night old. A pull request opening or
  merging, and a field edited on its own, send no issue event, so those reach the page at the nightly run.
- The page is a copy, but one that only a program writes and that is rewritten from the tracker on every change: a hand edit is
  overwritten, and nothing reads the page back. [triage.md](../../.agents/rules/triage.md) names it as the one place a rank may sit.
- A consumer that opts in needs a runner with `backlog`, which the package version it renders pins, and the `Priority` and `Effort`
  issue fields; without them every issue is listed under "Missing a field".
- An issue body holds at most 65,536 characters; `publish` fails rather than cut the page, which is about 600 open issues.
- `pinIssue` can be refused (three issues are already pinned, or the token cannot); the page is still written and the run warns.

## Evidence

- #407, the issue; #346 and ADR-0029, the decision this replaces.
- `crates/scaffold-core/src/backlog.rs` and its tests, `pkl/Builtins/backlog-issue/Builtin.pkl`,
  `crates/scaffold-package-tests/tests/backlog_issue.rs` and `pkl/Builtins/backlog-issue/tests/backlog-issue.feature`.
- [workflow-layer.md](../workflow-layer.md#the-backlog-issue-builtin), [triage.md](../../.agents/rules/triage.md),
  [issues.md](../issues.md).
