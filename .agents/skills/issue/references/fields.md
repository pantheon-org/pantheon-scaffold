# Issue fields

Every field below exists in this repository's tracker today. The column that matters is the last
one: what goes wrong when it is left empty.

| Field | Flag | Set it when | Trap when empty |
|---|---|---|---|
| Title | `--title` | always | The symptom for a bug, the imperative change for work. A title that names a file is not a title. |
| Body | `--body-file` | always | Written to a file, never inline: the shell eats backticks, `$` and `#`. |
| Type | `--type` | always | The native field, separate from the label, and the only one the forms cannot set. |
| Labels | `--label` | always | One type label, plus both axes. Two `priority:` labels on one issue is a disagreement, not a refinement. |
| Priority | `--label "priority: …"` | always | Without it the issue cannot be ordered, and a later sweep guesses `later`. |
| Effort | `--label "effort: …"` | always | Without it a one-hour job and a session look identical in the list. |
| Dependency | `--blocked-by` | when another issue must land first | Without it a blocked issue looks available, and the order is kept in someone's head. |
| Parent | `--parent` | when this is one part of a larger issue | Parts scatter, and the whole loses its checklist. |
| Milestone | `--milestone` | when a release or a date actually commits it | An empty milestone on every issue says nothing; on a few it means "due". |
| Assignee | `--assignee` | when one person owns it now | An issue assigned to nobody is not nobody's: it needs the owner to be honest about it. |
| Project | `--project` | when the board is the estate's, not this repository's | Needs the `project` scope; a second ranking here disagrees with the labels. |

## Which fields are a second copy

Priority, effort and dependency are the three that carry ordering. The triage rule derives the
order from them and forbids keeping a rank anywhere else — not in a milestone, not in a board
column, not in a hand-written list. Set the label, and the rendered page follows.

Milestone and project are for facts the labels cannot state: a release the work is committed to,
and a place the estate tracks it. Set them when that fact is true, not to make an issue look
organised.

## Types against labels

The native type and the type label answer different questions. The type is what the tracker
filters on; the label is what a form applies and what a reader sees in a list. Set both, so a
search by type and a search by label agree.

| Form | Type | Label |
|---|---|---|
| Bug report | `Bug` | `bug` |
| Enhancement or gap | `Feature` | `enhancement` |
| Spike or investigation | `Task` | `enhancement` |
| Documentation | `Task` | `documentation` |
| Question | `Task` | `question` |

A spike is a `Task` with the `enhancement` label because it produces evidence, not a change to
the product. Do not invent a type for it: the organisation's list is small on purpose.

## The dependency field is the one that replaces prose

Before `--blocked-by` existed, the order lived in a sentence in the body, and nobody read it. Now
it is a graph query:

```bash
gh issue list --state open --json number,title,blockedBy \
  --jq '.[] | select(.blockedBy.nodes|length>0) | "\(.number) waits on \([.blockedBy.nodes[].number]|join(","))"'
```

Add it when the issue cannot start, not when it would merely be nicer afterwards. A dependency
that is not real makes the order wrong in the other direction.
