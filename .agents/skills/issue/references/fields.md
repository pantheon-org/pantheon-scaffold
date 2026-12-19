# Issue fields

Every field below exists in this repository's tracker today. The column that matters is the last
one: what goes wrong when it is left empty.

| Field | How | Set it when | Trap when empty |
|---|---|---|---|
| Title | `--title` | always | The symptom for a bug, the imperative change for work. A title that names a file is not a title. |
| Body | `--body-file` | always | Written to a file, never inline: the shell eats backticks, `$` and `#`. |
| Type | `--type` | always | The kind of work is unknown, the `type:` search finds nothing, and `backlog check` fails. |
| Priority | the `Priority` field, over GraphQL | always | Without it the issue cannot be ordered, and a later sweep guesses `Low`. |
| Effort | the `Effort` field, over GraphQL | always | Without it a one-hour job and a session look identical in the list. |
| Dependency | `--blocked-by` | when another issue must land first | Without it a blocked issue looks available, and the order is kept in someone's head. |
| Parent | `--parent` | when this is one part of a larger issue (every tech-debt issue belongs under the umbrella #451) | Parts scatter, and the whole loses its checklist. |
| Milestone | `--milestone` | when a release or a date actually commits it | An empty milestone on every issue says nothing; on a few it means "due". |
| Assignee | `--assignee` | when one person owns it now | An issue assigned to nobody is not nobody's: it needs the owner to be honest about it. |
| Project | `--project` | when the board is the estate's, not this repository's | Needs the `project` scope; a second ranking here disagrees with the fields. |

## The type

The type is the native issue type, not a label: `gh issue create --type Feature` sets it, and
the web UI forms set the same value. One value per issue, from the account's list:

| Type | Form | For |
|---|---|---|
| `Bug` | Bug report | Something that should work does not |
| `Feature` | Enhancement or gap | The full story of a missing capability; its implementation is `Task` or `Bug` sub-issues |
| `Task` | — | A single-concern piece of work, one pull request; usually a sub-issue of a `Feature` |
| `Spike` | Spike or investigation | A question that needs evidence before a decision |
| `Documentation` | Documentation | A page that is wrong, stale or missing |
| `Question` | Question | How something works, when it is not a bug or a change |
| `Dashboard` | — | A generated dashboard or tracking page, not work |

`Bug`, `Feature` and `Task` exist in every account. The other four are this account's own,
declared in [`.github/issue-types/types.json`](../../../../.github/issue-types/types.json); a
repository in another account uses `Task` instead of `Spike`, `Documentation` and `Question`
unless it creates them. `Dashboard` has no form and marks generated pages that the backlog leaves out.

An issue with neither the `Priority` nor the `Effort` field has not been read yet, and
`cargo run -p scaffold-release -- backlog check` fails on it.

## Reading the field and option ids

The two axes are issue fields, and `gh` has no flag for either. Their ids are account
settings, so read them once and keep them for the session:

```bash
gh api graphql -f query='
{ organization(login: "pantheon-org") { issueFields(first: 10) { nodes {
  ... on IssueFieldSingleSelect { id name options { id name } } } } } }'
```

For `pantheon-org` on 2026-12-14:

| Field | id | Options |
|---|---|---|
| `Priority` | `IFSS_kgDOAiDYkg` | `Urgent` `IFSSO_kgDOA7ljGQ`, `High` `IFSSO_kgDOA7ljGg`, `Medium` `IFSSO_kgDOA7ljGw`, `Low` `IFSSO_kgDOA7ljHA` |
| `Effort` | `IFSS_kgDOAiDYlQ` | `High` `IFSSO_kgDOA7ljHQ`, `Medium` `IFSSO_kgDOA7ljHg`, `Low` `IFSSO_kgDOA7ljHw` |

An id belongs to one account, so re-read it in another. Do not copy these into a file: they are
an account setting, and a stale id fails with `Could not resolve to a node`.

## Which fields are a second copy

Priority, effort and dependency are the three that carry ordering. The triage rule derives the
order from them and forbids keeping a rank anywhere else — not in a milestone, not in a board
column, not in a hand-written list. Set the field, and the rendered page follows.

Milestone and project are for facts the fields cannot state: a release the work is committed to,
and a place the estate tracks it. Set them when that fact is true, not to make an issue look
organised.

## The labels are not fields

`bug`, `enhancement`, `documentation`, `question`, `priority: …` and `effort: …` are retired.
The type and the two fields carry everything they said, `Sync Labels` deletes them from the
repository, and `backlog check` reports one that comes back. A label is for the area or the app
that applied it — `dependencies`, `github-actions`, `rust`, `governance-drift`, `needs-human`
and this repository's own `tech-debt` — never for the kind, the priority or the effort.
`tech-debt` marks work that makes the project easier to maintain with no change in behaviour;
pair it with `--parent 451` so the umbrella issue tracks the whole.

## The dependency field is the one that replaces prose

Before `--blocked-by` existed, the order lived in a sentence in the body, and nobody read it. Now
it is a graph query:

```bash
gh issue list --state open --json number,title,blockedBy \
  --jq '.[] | select(.blockedBy.nodes|length>0) | "\(.number) waits on \([.blockedBy.nodes[].number]|join(","))"'
```

Add it when the issue cannot start, not when it would merely be nicer afterwards. A dependency
that is not real makes the order wrong in the other direction.
