# Triage

Every open issue carries one label from each of two axes:

| Axis | Values | Means |
|---|---|---|
| `priority` | `now`, `next`, `later` | whether the work stops for it, queues behind something, or waits on a fact |
| `effort` | `small`, `half-day`, `days` | under an hour; one pull request with its test and docs; a session |

An issue with either label missing has not been read yet. That is a state to report, not to hide: `cargo run -p scaffold-release -- backlog check` names the issue and fails.

## Rate it when you read it, not when you file it

Filing an issue is evidence that something is wrong or missing; it is not a promise to do it. Rating is the act of reading it, and it happens the first time somebody does — an agent starting a session, the owner scanning the list. `priority: later` with the blocking fact named in the body is the honest home for a record that waits on a decision, a release or a consumer.

Two axes and one value each. A second `priority:` label on the same issue is a disagreement, not a refinement, and the check reports it as a value the axis does not have.

## Two exits, and only two

A triaged finding leaves the unread state by one of two doors, and nothing else counts:

- **It stays open** because it is worth doing: it carries a label from each axis, and a
  `priority: later` entry names in its body the fact it waits on.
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

Priority first, then effort, then age. `docs/backlog.md` is rendered from the tracker, so it cannot disagree with the issues it lists.

Do not keep a rank anywhere else — not in the issue body, not in a milestone, not in a project column, not in a hand-written list. Each is a second copy of the facts that goes stale without anything failing. When the facts change, change the label and render the page again:

```bash
cargo run -p scaffold-release -- backlog render --write
```

The labels are declared in `pkl/Builtins/sync-labels/assets/labels.txt` and reach a repository through the `Sync Labels` workflow, so a consumer gets the same two axes. `docs/backlog.md` says what the page shows.
