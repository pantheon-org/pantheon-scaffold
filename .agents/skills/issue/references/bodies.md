# Issue bodies

Five shapes, one per form. An issue filed with `gh` gets none of this from the form, so the
section names are written by hand and must match.

## The five shapes

| Type | Sections |
|---|---|
| `Feature` | Gap, Evidence, Proposed change, Consumer impact |
| `Bug` | What is broken, Steps to reproduce, Expected behaviour, Actual behaviour, Consumer impact, Version, Environment |
| `Spike` | What, Why, Questions to answer, Scope |
| `Documentation` | Where, What is wrong or missing |
| `Question` | Question, Context |

A `Task` body uses the Feature shape. Every `Bug`, `Feature` and `Task` body has a `## Consumer impact` section, which
`backlog check` requires: see [Consumer impact](#consumer-impact). Every shape ends with the blocking fact, in one line: what would make this not worth doing.

A tech-debt issue — work that makes the project easier to maintain with no change in
behaviour — uses the shape of its native type and is filed with the `tech-debt` label and the
umbrella issue as its parent:

```bash
gh issue create --type Task --label tech-debt --parent 451 \
  --title "chore: ..." --body-file /tmp/issue.md
```

The type and the two fields still carry the axes; the label cross-cuts the backlog, and the
parent puts the issue under the umbrella (#451).

## Gap

What is missing or wrong, and the consequence. Name the failure, not the missing file. One
paragraph: a reader should be able to decide whether to read on.

## Evidence

The paths, line numbers, quoted lines and commands that prove the gap. Each bullet is something
the reader could check in a minute. A quote survives a refactor; a paraphrase does not.

If the evidence is a measurement, give the population and the date — "0 of 77 issues carry a
type, 2026-12-14" is evidence, "nobody uses types" is an opinion.

## Proposed change

What to build, in enough detail to estimate, then the cost and what it deliberately does not do.
The last part is not filler: it stops the next reader from widening the scope, and it is the
sentence a reviewer quotes when the issue is done.

## Consumer impact

Whether the change reaches consumer repositories, and if it does, how it is enforced, how a consumer on the old shape
is warned, and how they migrate. The rule is `.agents/rules/consumer-impact.md`. One line is enough when it reaches
nobody, and the reason is required:

```markdown
## Consumer impact

None: this repository's own CI only; nothing under `pkl/` or the runner changes.
```

Remember that every Builtin is on by default, so a new Builtin reaches every consumer unless it is opt-in.

## Worked example

```markdown
## Gap

There is no rule for filing an issue, so every session invents a shape and sets no more than a
title, a body and a label. Five fields are at zero across 77 issues.

## Evidence

- `AGENTS.md:55` says "Keep changes scoped to the request. Report unrelated findings once, at
  the end", and names no destination for one.
- 0 of 77 issues carry a native type; 0 carry a dependency; 2 carry an assignee.
- `priority: now` was created 2026-12-14T02:19:24Z, against `bug` created 2026-11-07, so the
  axes are one retrofit rather than a habit.

## Proposed change

Add a skill that sets the type and both axes at filing time and requires the blocking fact.
Cost: one skill and its eval scenarios. Deliberately not done: backfilling the existing issues,
which is a separate sweep.

## Consumer impact

None: an agent skill of this repository; nothing it renders changes.

Blocking fact: waiting on the triage rule, so there is a shape to enforce.
```

## What the reader is owed

- **Why this and not something else.** One sentence, or the issue invites the same debate again.
- **The cost.** A number of files, a number of hours, or "a session".
- **What was ruled out.** The option you considered and rejected is the most valuable line in a
  body, because it is the one nobody can reconstruct later.
- **The blocking fact.** Without it the issue is indistinguishable from abandoned.

## Length

A gap is one paragraph; evidence is bullets; the proposed change is a list. A body that runs past
a screen is usually two issues wearing a trench coat — split it, and make the second one a
`--blocked-by` of the first if it cannot start until the first lands.
