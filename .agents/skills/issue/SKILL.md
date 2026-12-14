---
name: issue
description: >-
  File a GitHub issue so it carries every field the tracker has, not just a title and a
  body. Use this when creating an issue, opening a ticket, logging a bug, filing a gap or
  a spike, recording an investigation result as work, or when a session ends with
  "shall I file it" or "that should be an issue". It picks the form, sets the native
  issue type, a priority and an effort at filing time, and links what blocks it, so the
  backlog stays ordered and an issue waiting on a decision reads differently from one
  nobody will ever do. Do not use it for a pull request, a local note or a decision that
  belongs in the not-doing record.
---

# File an issue

An issue is the repository's public memory of a gap. It is read months later by someone who
was not there, so it must carry its own proof, its own size and the fact that is blocking it.

## The field nobody sets

`gh issue create` has had `--type`, `--blocked-by`, `--blocking`, `--parent`, `--milestone`,
`--project` and `--template` for several releases, and almost nobody uses them. The web UI's
issue forms cannot fill the native type either, and a form is read only by the web UI, never by
`gh` or the API. So a habit of "title, body, one label" leaves five fields at zero across the
whole tracker, and no check ever fails on it.

The single command below fills them all. Verify the flags against your `gh --version` once, then
keep using it:

```bash
gh issue create \
  --type Feature \
  --label enhancement --label "priority: next" --label "effort: half-day" \
  --blocked-by 319 \
  --title "feat(doctor): say the verdict is unknown instead of false" \
  --body-file /tmp/issue.md
```

`--type` takes a type name the organisation enabled, not a label — `Bug`, `Feature` or `Task`
here. [references/fields.md](references/fields.md) reads the list and maps each form to its type
and its label.

## Steps

1. **Search before writing.** Search open *and* closed, because a closed issue is the answer
   more often than it is the duplicate:

   ```bash
   gh issue list --state all --search "backlog in:title" --json number,title,state
   ```

   If the answer exists, link it in a comment rather than filing a second copy.

2. **Pick the form, and its label.** The five forms are a bug, an enhancement or gap, a spike, a
   documentation problem and a question. The type is the same choice: `Bug`, `Feature`, `Task`.
   The body sections are in [references/bodies.md](references/bodies.md); an issue filed with
   `gh` does not get them from the form.

3. **Name the blocking fact.** Every issue states, in one line, what would make it not worth
   doing: a decision, a release, a consumer, or "nothing, it is only waiting on capacity".
   Without that line the tracker cannot tell deferred from abandoned, and no triage can order it.

4. **Rate it before you leave it.** The triage rule rates an issue when somebody reads it, not
   when it is filed — and filing is reading: you are the one person who knows why it was worth
   writing. Set `priority: now`, `next` or `later` and `effort: small`, `half-day` or `days` in
   the same command, so the issue is never left unread. A later reader corrects the mark; only a
   sweep by someone who never read it has nothing to go on.

5. **Link what it depends on.** `--blocked-by 319` when it cannot start until another issue
   lands; `--parent` when it is one part of a larger issue. This is the only field that says
   *order*, and a board column or a milestone cannot stand in for it.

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
   EOF
   ```

7. **Read the issue back.** The command printing a URL is not evidence the fields landed:

   ```bash
   gh issue view 325 --json issueType,labels,blockedBy,milestone \
     --jq '{type: .issueType.name, labels: [.labels[].name], blockedBy: [.blockedBy.nodes[].number]}'
   ```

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
  skill" --body "We should add one" --label enhancement`. GOOD: the full command above, with
  `--type`, both axes and the dependency on what it waits for.
- **Leaving it unrated for a later sweep.** A reader who did not file it has only the body to
  guess from, and the guesses are all `priority: later`. BAD: label 36 issues the night they
  appear. GOOD: the filer rates it, and each later reader corrects the mark.
- **Writing a body with no quoted evidence.** "The runner mishandles this" is unactionable in a
  month. BAD: "the exit code looks wrong." GOOD: "`crates/scaffold-cli/src/main.rs:214` returns
  `ExitCode::SUCCESS` when the package predates the runner."
- **Ranking in a milestone or a project column.** Order is derived from priority, then effort,
  then age, and a second copy goes stale without anything failing. BAD: reorder a board and call
  it triage. GOOD: change the label and let the rendered page follow.
- **Filing a vacuous gate.** An issue asking for a check that cannot fail reads as coverage and
  teaches readers to ignore green ticks. BAD: "add a check that the file exists." GOOD: "fail when
  the rendered workflow references a secret the repository does not define."
- **Filing an issue for work already in a branch.** The issue duplicates what the pull request
  says, and the two disagree within a week. BAD: open an issue for a change you are mid-way
  through. GOOD: let the pull request name its issue and keep the branch as the record.
- **Polishing the title and skipping the blocking fact.** The title is what a reader scans; the
  blocking fact is what decides whether they can start. BAD: "improve backlog hygiene." GOOD:
  "waiting on the triage rule landing, so there is a shape to enforce."

## References

- [references/fields.md](references/fields.md) — every field, its flag, and the trap in each.
- [references/bodies.md](references/bodies.md) — the five body shapes, and a worked example.
- The repository's issues and triage rules, one file each in the agent rules folder, are the
  house account of the same shape and the two axes; this skill is the procedure that fills them.
