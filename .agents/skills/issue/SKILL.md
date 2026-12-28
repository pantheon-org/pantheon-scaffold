---
name: issue
description: >-
  File a GitHub issue so it carries every field the tracker has, not just a title and a
  body. Use this when creating an issue, opening a ticket, logging a bug, filing a gap or
  a spike, recording an investigation result as work, or when a session ends with
  "shall I file it" or "that should be an issue". It picks the form and the native issue
  type, sets the Priority and Effort fields at filing time, and links what blocks it, so the
  backlog stays ordered and an issue waiting on a decision reads differently from one
  nobody will ever do. Do not use it for a pull request, a local note or a decision that
  belongs in the not-doing record.
---

# File an issue

An issue is the repository's public memory of a gap. It is read months later by someone who
was not there, so it must carry its own proof, its own size and the fact that is blocking it.

## Three fields, and labels that are not axes

The kind of an issue is its **type** (`Bug`, `Feature`, `Task`, `Spike`, `Documentation`,
`Question`), its priority is the **Priority** field (`Urgent`, `High`, `Medium`, `Low`) and
its effort is the **Effort** field (`Low`, `Medium`, `High`). `gh issue create` can set the
type with `--type`; it has no flag for an issue field, so the two axes are written over
GraphQL after the issue exists. No label carries any of the three: the labels the type and
the fields replaced are deleted by `Sync Labels`, and the backlog check reports one that
comes back.

An area label is different: it says something the type and the fields cannot. This
repository's `tech-debt` label marks work that makes the project easier to maintain with no
change in behaviour. A tech-debt issue is filed with `--label tech-debt` and `--parent 451`,
so it sits as a sub-issue of the umbrella issue.

The web UI is the other way in: the forms set the type, and the sidebar sets both fields.
GitHub reads a form only in the web UI, never through `gh` or the API, so an issue filed
from a terminal writes its own body.

## Steps

First check that an issue is due: the new-issues rule in the agent rules folder files a finding only for a bug that reaches
consumers or a check that misleads, and pauses new Features and onboarding Spikes. What the owner asks for is still filed.

1. **Search before writing.** Search open issues, closed issues and merged pull requests, and
   look at the pinned Backlog. A closed issue is the answer more often than it is the duplicate:

   ```bash
   gh issue list --state all --search "backlog in:title" --json number,title,state
   gh pr list --state merged --search "backlog in:title" --json number,title,url
   ```

   If the answer exists, link it in a comment rather than filing a second copy. If the work
   already shipped, close the issue as completed with a link to the pull request instead of
   starting it again.

2. **Pick the form and its type.** The five forms are a bug, an enhancement or gap, a spike, a
   documentation problem and a question, and the type is the same choice: `Bug`, `Feature`,
   `Spike`, `Documentation`, `Question`. The body sections are in
   [references/bodies.md](references/bodies.md); an issue filed with `gh` does not get them
   from the form. A `Spike` produces evidence rather than a change, so do not type it `Feature`;
   it ends in an ADR, the new issues its decision calls for, both, or a `docs/not-doing.yaml`
   entry, and each of those new issues carries `Refs #<spike>`.
   Every `Bug`, `Feature` and `Task` body carries `## Acceptance criteria` (a checkbox list of
   binary, testable criteria that decide when it can be closed) and `## Conditions of
   satisfaction` (one sentence naming the observable outcome, plus only the issue-specific
   gates beyond the standing rules). `Spike`, `Documentation` and `Question` do not carry them.

   **A `Feature` is a story, not a task.** It describes the overarching goal in full and carries no
   implementation detail. The implementation is filed as `Task` or `Bug` sub-issues under it
   (`--parent <feature>`), each one a single concern that one pull request finishes. Work that is
   one concern on its own is a `Task`, not a `Feature`.

   **Ask who will use a `Feature`, before drafting its design.** Ask how this repository will use it and how a
   consumer will, and write the answer under `## Proposed change`. The rule that decides the answer is "Design a
   feature for this repository and for consumers" in `.agents/rules/consumer-impact.md`.

3. **Name the blocking fact.** Every issue states, in one line, what would make it not worth
   doing: a decision, a release, a consumer, or "nothing, it is only waiting on capacity".
   Without that line the tracker cannot tell deferred from abandoned, and no triage can order it.

4. **Rate it before you leave it.** The triage rule rates an issue when somebody reads it, not
   when it is filed — and filing is reading: you are the one person who knows why it was worth
   writing. Set `Priority` to `Urgent`, `High`, `Medium` or `Low` and `Effort` to `Low`,
   `Medium` or `High` in the same sitting, so the issue is never left unread. A later reader
   corrects the mark; only a sweep by someone who never read it has nothing to go on.

5. **Link what it depends on.** `--blocked-by 319` when it cannot start until another issue
   lands; `--parent` when it is one part of a larger issue; every `Task` or `Bug` that implements a `Feature` is its sub-issue. Tech-debt issues use `--parent 451`,
   the umbrella issue. The dependency fields say *order*, and a board column or a milestone
   cannot stand in for them.

6. **Write the body to a file, then create.** A quoted heredoc delimiter keeps the shell from
   touching backticks and `#`; the shapes are in [references/bodies.md](references/bodies.md):

   ```bash
   cat > /tmp/issue.md <<'EOF'
   ## Gap
   ...
   ## Evidence
   - `path/file.rs:42`, which does X.
   ## Proposed change
   ...
   ## Consumer impact
   None: this repository's own tests only.
   ## Acceptance criteria
   - [ ] The check fails on the case above
   ## Conditions of satisfaction
   The outcome is visible end to end.
   EOF

   gh issue create --type Task --blocked-by 319 \
     --title "feat(doctor): say the verdict is unknown instead of false" \
     --body-file /tmp/issue.md
   ```

   For a tech-debt issue, add `--label tech-debt --parent 451`: the label cross-cuts the
   backlog, and the parent puts the work under the umbrella issue.

7. **Set the two fields.** The field and option ids belong to the account; read them once with
   the query in [references/fields.md](references/fields.md). Then, for the number the command
   printed:

   ```bash
   issue="$(gh issue view 340 --json id --jq .id)"

   gh api graphql -f query='
   mutation($issue: ID!, $field: ID!, $option: ID!) {
     createIssueFieldValue(input: {issueId: $issue, issueField: {fieldId: $field, singleSelectOptionId: $option}}) {
       issue { number }
     }
   }' -f issue="$issue" -f field="<Priority field id>" -f option="<Priority option id>"
   ```

   Run it once more with the `Effort` field and option. `updateIssueFieldValue` changes a value
   that is already set.

8. **Read the issue back.** The command printing a URL is not evidence the fields landed:

   ```bash
   gh issue view 325 --json issueType,labels,blockedBy \
     --jq '{type: .issueType.name, labels: [.labels[].name], blockedBy: [.blockedBy.nodes[].number]}'
   gh api graphql -f query='
   { repository(owner: "pantheon-org", name: "pantheon-scaffold") { issue(number: 325) {
     issueFieldValues(first: 10) { nodes {
       ... on IssueFieldSingleSelectValue { field { ... on IssueFieldSingleSelect { name } } value } } }
   } } }'
   ```

   A missing type, a label, or an empty `nodes` list is a field the command did not set.

## When to use

Use it whenever something must outlive the session as work: a gap found while doing something
else, a bug with steps to reproduce, a spike that needs evidence before a decision, a page that
is wrong. Also when a finding has been reported in chat and the owner says "file it".

## When not to use

- **A pull request is the request, not an issue.** A change you are already making gets a PR,
  and the PR names its issue; do not open an issue to describe work in progress.
- **A decision considered and refused is not an issue.** It belongs in the not-doing record,
  which carries the event that would reopen it. An issue that only says "we discussed this"
  is a tombstone with no reader.
- **A local note is not an issue.** Working notes stay uncommitted; an issue is public and
  someone will start work from it.
- **Do not file the same gap twice** because the first issue was not shaped the way you like.
  Edit it.

## Anti-patterns

Each of these has been filed here and cost the next reader. WHY: every one looks like diligence
at the time, and the cost lands months later on someone who was not in the session.

- **Filing with three fields and leaving the rest at zero.** It is a note to the tracker, not an
  orderable unit of work, and nothing ever fails on it. BAD: `gh issue create --title "No issue
  skill" --body "We should add one" --label enhancement`. GOOD: `--type Task`, both fields,
  and the dependency on what it waits for.
- **Typing a spike `Feature`.** A spike produces evidence, and the type is what a reader filters
  on. BAD: `--type Feature` on a question that ends in a decision. GOOD: `--type Spike`.
- **Reaching for a label to carry the kind, priority or effort.** The type and the fields are
  the single place for those axes; a label beside them is a second copy that goes stale. BAD:
  add `priority: now` back because it is quicker than the field. GOOD: set `Priority` to
  `Urgent`. An area label is not that: `tech-debt` belongs beside a native type and both fields,
  with the umbrella issue as its parent.
- **Leaving it unrated for a later sweep.** A reader who did not file it has only the body to
  guess from, and the guesses are all `Low`. BAD: label 36 issues the night they appear. GOOD:
  the filer rates it, and each later reader corrects the mark.
- **Writing a body with no quoted evidence.** "The runner mishandles this" is unactionable in a
  month. BAD: "the exit code looks wrong." GOOD: "`crates/scaffold-cli/src/main.rs:214` returns
  `ExitCode::SUCCESS` when the package predates the runner."
- **Ranking in a milestone or a project column.** Order is derived from priority, then effort,
  then age, and a second copy goes stale without anything failing. BAD: reorder a board and call
  it triage. GOOD: change the field and let the rendered page follow.
- **Filing a vacuous gate.** An issue asking for a check that cannot fail reads as coverage and
  teaches readers to ignore green ticks. BAD: "add a check that the file exists." GOOD: "fail when
  the rendered workflow references a secret the repository does not define."
- **Filing with no definition of done.** An issue with no acceptance criteria and no conditions
  of satisfaction cannot be judged finished, and `backlog check` fails it. BAD: a proposed change
  with no checklist. GOOD: a checkbox list of binary criteria and one sentence naming the
  observable outcome.
- **Filing an issue for work already in a branch.** The issue duplicates what the pull request
  says, and the two disagree within a week. BAD: open an issue for a change you are mid-way
  through. GOOD: let the pull request name its issue and keep the branch as the record.
- **Filing implementation work as a `Feature`.** The `Feature` is the story and its sub-issues are
  the work, so a `Feature` that is one code change has no story to close. BAD: `--type Feature`
  for "add a flag to `check`". GOOD: `--type Task --parent <feature>`.
- **Starting work that already shipped.** A search of issues alone misses the merged pull request.
  BAD: implement the issue, then find the same change in `git log`. GOOD: search merged PRs first,
  and close the issue as completed with a link to the PR.
- **A finishing PR that does not close its issue.** BAD: "Refs #12" on the last pull request of a
  `Task`. GOOD: `Closes #12`, and close the `Feature` once its story is complete.
- **Polishing the title and skipping the blocking fact.** The title is what a reader scans; the
  blocking fact is what decides whether they can start. BAD: "improve backlog hygiene." GOOD:
  "waiting on the triage rule landing, so there is a shape to enforce."

## References

- [references/fields.md](references/fields.md) — every field, its flag or command, and the trap in each.
- [references/bodies.md](references/bodies.md) — the five body shapes, and a worked example.
- The repository's issues page — the forms, the five types and the fields.
- The triage rule in the agent rules folder is the policy for anyone reading, closing or
  ordering issues; this skill is the procedure that files them.
