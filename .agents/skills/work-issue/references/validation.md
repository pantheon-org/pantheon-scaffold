# Validation checklist

Validation answers one question: **is this issue clear, true and actionable at the commit I
just fetched?** It is read-only. If any blocking check fails, the flow returns to the user with
findings and a `needs-human` label; it does not start a branch.

## Pin the state first

```bash
git fetch origin main
git log -1 --format='%h %s' origin/main
gh issue view 123 --json number,title,body,state,stateReason,issueType,labels,blockedBy,closedByPullRequestsReferences,comments
gh pr list --state open --limit 100 --json number,title,headRefName,body,url
```

Name the commit in every validation comment. An issue's evidence is only true or false at one
commit; a line quoted before the last merge may already have moved.

Check for work already in flight:

```bash
gh issue view 123 --json closedByPullRequestsReferences \
  --jq '[.closedByPullRequestsReferences[] | {number, state, url}]'
git ls-remote --heads origin | grep -E '/[0-9]+-'
```

Read matching branches and pull requests before deciding the issue is free. If one already
serves it, do not duplicate the branch or pull request.

## Checks that apply to every issue

| Check | Passes when | Returns to the user when |
|---|---|---|
| Open and not already resolved | State is `OPEN` and current code does not already do it | Closed, or already fixed on `origin/main` |
| Shape | The body has the sections its type requires | Required sections are missing or empty |
| Evidence | Paths, lines, quotes, links and commands exist and match at `origin/main` | A quoted line is gone, a path does not exist, a reproduction fails to reproduce, or a link is dead |
| Scope | What is in and out is stated, and a reviewer can tell when it is done | The request is open-ended, has several incompatible readings, or lacks done criteria |
| Decision | Every choice that changes behaviour is made or explicit | The issue asks a question the user must answer, or a design choice is unresolved |
| Dependencies | No open `blockedBy` issue and no hidden prerequisite | An open blocker exists, or the work needs another issue first |
| Duplication | No open or closed issue, pull request or current implementation covers the outcome | It duplicates or is superseded by another issue or change |
| Access | The commands, environment and data needed to do it are available | It needs a credential, machine, environment or external answer you lack |
| Consumer impact | A `Bug`, `Feature` or `Task` has `## Consumer impact`, with `None: <reason>` accepted | The section is missing on a change that reaches `pkl/`, the runner or the package |

## Checks by type

### Bug

- Run the smallest reproduction on `origin/main` and record the exact command, exit code and
  output. A bug that does not reproduce, or that needs a version or environment you cannot
  match, is a validation gap, not a guess.
- Confirm expected and actual behaviour are both stated, with the error or UI text quoted.
- Check the version and environment fields make sense against the repository; a report for a
  release that does not exist or a toolchain the repository no longer supports is a finding.

### Feature and Task

- Confirm the gap exists at `origin/main`: read the code or page, do not trust the issue's
  description alone. Quote the current line or show the missing behaviour.
- Confirm the proposed change is concrete enough to estimate and test: what moves, what is
  added, and what is deliberately not done.
- Confirm every architectural choice is made. A new option, a default change, a file move or a
  breaking change needs its alternatives weighed or the user's decision before code exists.
- Confirm `## Consumer impact` answers enforcement, warning and migration when the change
  reaches consumers. `None: <reason>` is a valid answer; an omission is not.
- When the issue adds a feature, confirm it says how this repository and its consumers will each
  use it, and check that answer against "Design a feature for this repository and for consumers"
  in `.agents/rules/consumer-impact.md`. `None` under `## Consumer impact` does not answer it.

### Spike

- Confirm the questions are answerable with the tools and access available, and the deliverable
  is named: an ADR, a new `Bug`, `Feature` or `Task` issue for the work the decision calls
  for, both, or a `docs/not-doing.yaml` entry when the answer is no.
- Confirm the scope is bounded. A spike whose scope is "investigate everything" returns to the
  user for a smaller question set.

### Documentation

- Confirm the page exists at the named path or URL and the quoted sentence is actually there.
- Check the claim against the code or the command itself, not against another page. If the
  quoted sentence is already corrected on `origin/main`, report that instead of editing it.
- Confirm what a corrected reader should be able to do or find, so "missing" has a done
  criterion.

### Question

- Try to answer it from the repository at `origin/main`: search the docs and code, run the
  command, and cite the path or output.
- If the answer needs a decision, a private credential or context the issue does not give,
  return the question to the user. If it is answerable, the resolution can be a comment and a
  close as completed, with no pull request.

## Output of validation

Write a short findings block on the issue and in the reply to the user. A passing check can be
one line; a failing check names the exact evidence and the question that would resolve it:

```markdown
## Validation findings

Checked against `origin/main` at abc1234.

| Check | Verdict | Evidence / question |
|---|---|---|
| Shape | Valid | Body has Gap, Evidence, Proposed change and Consumer impact |
| Evidence | Gap | `crates/scaffold-core/src/doctor.rs:61` now returns `Ok(())`; the quoted line moved to line 78. Is the issue about the new branch? |
| Scope | Gap | The issue does not say whether `--strict` should fail or warn. Which should it do? |
| Duplicate | Valid | No open or closed issue covers this outcome |
```

Use **gap** for anything that blocks work and **note** for a non-blocking observation. End
with the smallest set of questions the user must answer, each with concrete options when there
are only a few reasonable choices. A vague "please add more detail" is not a validation
finding.

## After the user answers

Re-read the issue and the answer, fetch `origin/main` again when time has passed, and rerun the
checks the answer was supposed to fix. Record what changed in a new comment if the answer is
still incomplete; if everything passes, record the confirmed scope and move to Ready, removing
`needs-human`.
