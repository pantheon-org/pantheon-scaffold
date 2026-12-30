# Triage

Every open issue carries a native **type** and two issue-field values:

| Field | Values | Means |
|---|---|---|
| Type | `Bug`, `Feature`, `Task`, `Spike`, `Documentation`, `Question`, `Dashboard` | what kind of work it is, one per issue; `Dashboard` marks generated pages that are not work |
| `Priority` | `Urgent`, `High`, `Medium`, `Low` | whether the work stops the estate, leads the queue, queues behind something, or waits on a fact |
| `Effort` | `Low`, `Medium`, `High` | under an hour; one pull request with its test and docs; a session |

An issue missing any of the three has not been read yet. A `Bug`, `Feature` or `Task` also answers whether it reaches consumer repositories, in a `## Consumer impact` section ([consumer-impact.md](consumer-impact.md)), and carries a `## Acceptance criteria` checkbox list (binary, testable criteria that decide when it can be closed) and a `## Conditions of satisfaction` answer (one sentence naming the observable outcome, plus only the issue-specific gates beyond the standing repository rules). The same check fails one missing any of them. That is a state to report, not to hide: `cargo run -p scaffold-release -- backlog check` names the issue and fails, and it also fails when a retired label still sits on an issue. A `Spike` is done when its questions are answered and its deliverables (an ADR, the new issues the decision calls for, both, or a not-doing entry) exist and are linked from it, so `Spike`, `Documentation` and `Question` are exempt from those three body sections. A proposal from the "Propose a Builtin" form is a `Question` until somebody accepts it: they set its type to `Feature` and add the three sections. The published Backlog page, Renovate's pinned Dependency Dashboard and any issue of type `Dashboard` are not work, so the check leaves them out.

## Rate it when you read it, not when you file it

Filing an issue is evidence that something is wrong or missing; it is not a promise to do it. Rating is the act of reading it, and it happens the first time somebody does — an agent starting a session, the owner scanning the list. `Priority: Low` with the blocking fact named in the body is the honest home for a record that waits on a decision, a release or a consumer.

One type and one value per field. A second type cannot exist, and a second `Priority` value is an edit, not a refinement; the field holds one value, so the check cannot see a disagreement, only a number somebody typed twice.

## Two exits, and only two

A triaged finding leaves the unread state by one of two doors, and nothing else counts:

- **It stays open** because it is worth doing: it carries a type and a `Priority` and `Effort` value, and a `Low` priority names in its body the fact it waits on.
- **It closes as not planned**, and says which of the two kinds it is:
  - `Not-doing: <id>` in the body names its entry in `docs/not-doing.yaml`, and that entry carries
    the `reopen_if` event that would make the decision true again.
  - `Superseded-by: #<issue>` in the body names the issue that does the work instead. A duplicate
    or a redirect is not a decision not to do something, so it does not belong in that record.

A close as completed needs neither, because the work is its own record.

The marker lives in the issue body rather than in the entry alone, so the two records point at each
other and neither can be edited away in silence. `cargo run -p scaffold-release -- backlog check`
fails a not-planned close that names neither, or names an entry the record does not have.

Without that second door an issue can only stay open, so the tracker grows with every finding that
was looked at and refused, and "we decided not to" reads exactly like "we did it".

## The order is derived, never stored

Priority first, then effort, then age. `cargo run -p scaffold-release -- backlog render` prints the
open issues in that order from the tracker, on demand; no file keeps a copy, so there is nothing that
can disagree with the issues it lists. The pinned Backlog issue shows the same page: the `backlog-issue`
workflow rewrites its body from the tracker when an issue changes and nightly, and overwrites any edit
([ADR-0035](../../docs/adr/0035-publish-the-backlog-order-to-one-pinned-issue.md)). It is the one
copy a program keeps; read it, never edit it. Like the check, the page leaves out the published Backlog
page itself, Renovate's pinned Dependency Dashboard and any issue of type `Dashboard`, which are not work. An issue whose next step only
a person can take carries the `needs-human` label, which lists it under "Needs a person". An open issue that looks finished (a merged `Refs` pull request for a non-Feature with no `Remaining:` line, every acceptance box ticked, or every sub-issue of a Feature closed) is listed under "Possibly shipped": close it, or open the pull request that finishes it. Nothing closes or labels it for you.

Do not keep a rank anywhere else — not in another issue body, not in a milestone, not in a project column, not in a hand-written list. Each is a second copy of the facts that goes stale without anything failing. When the facts change, change the issue and ask again:

```bash
cargo run -p scaffold-release -- backlog render
```

The type and the two fields are account settings: the type list in [`.github/issue-types/types.json`](../../.github/issue-types/types.json) and its [README](../../.github/issue-types/README.md), the fields created by GitHub with issue fields. The forms set the type; `.agents/skills/issue/` sets both fields, because `gh` has no flag for them.

## Only a planned issue is picked up

GitHub's native issue Status says whether an issue has been checked against the repository: `Backlog` until it has, `Todo` once it has,
`In progress` while it is worked. The `issue-review` workflow runs when an issue is opened or reopened: it moves a passing issue whose
author has write access to the repository from `Backlog`, or no Status, to `Todo`, and leaves any other at `Backlog`, with `needs-human`
on a failing review, which a later passing review removes again. The published backlog page runs with `--gate status`, so only issues at
a planned or started Status (`Todo`, `In progress`) are ranked; the rest wait under "Needs review". The gate reads the status's
category, so a renamed status still counts. Take the next work item from the ranked list. An issue still waiting is validated with the
`work-issue` skill, which moves it to `Todo` when it passes; a person can move the Status at any time, and the review is decision
support for that call ([ADR-0072](../../docs/adr/0072-gate-the-backlog-page-on-the-native-issue-status.md)). The organisation's
`Readiness` field, which gated the page before, is no longer read here.

## Labels are for what the type and the fields cannot say

A label marks the area or the app that applied it: `dependencies`, `github-actions` and `rust` from Dependabot, `governance-drift` from the rulesets check, `needs-human` for an issue waiting on a person, and `tech-debt` for work that makes the project easier to maintain with no change in behaviour. It is not a second place for the kind, the priority or the effort. `sync-labels` creates the ones in `.github/labels.txt` and deletes the ten the type and fields replaced, listed in `.github/labels.retired.txt`. `tech-debt` is this repository's own label, rendered by `presets/labels.pkl`; a tech-debt issue is also a sub-issue of the umbrella issue (#451).
