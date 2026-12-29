---
name: work-issue
description: >-
  Work a GitHub issue from pick-up to resolution: read and validate it against the repository
  before changing code, send an unclear or incomplete issue back to the user with concrete
  findings and wait, transition the tracker at every step, then implement and open a pull
  request that closes it or close it without a pull request with the right outcome. Use when
  asked to work on, pick up, start, implement, fix, investigate or resolve an issue ("work on
  #123", "pick up #123", "close #123"), or when a session begins from an open issue. Not for
  filing an issue, driving review comments on an open pull request, or triaging the whole
  backlog.
---

# Work an issue

An issue is a request, not a work order. The flow has one gate: **validate the issue before
changing anything**. While the issue is unclear, incomplete, blocked or contradicts the
repository, the only correct output is findings and a question: no branch, no code, no pull
request.

Status in this repository is derived from native tracker signals, never from a new label or
board column: an open issue with `needs-human`, an open `blockedBy` issue, an open pull request
that says `Closes #N`, and a closed issue whose reason is `completed` or `not planned`. The one
status is GitHub's native issue Status (`Backlog`, `Todo`, `In progress` and so on, ADR-0072):
the issue review moves a passing issue to `Todo`, this flow moves it there once the issue is
validated, and the backlog page ranks only issues at a planned or started Status. The page
already shows each signal, so a second copy would drift.

## When to use

Use it when you are asked to work on a specific issue, or when a session is assigned one:

- "work on #123", "pick up #123", "start #123", "implement #123", "fix #123", "resolve #123".
- An open issue carrying `needs-human` has just been answered and the work is to continue.
- The outcome is deliberately no code: answering a `Question`, concluding a `Spike`, or closing
  a duplicate or refused issue.

## When not to use

- **Filing a new issue.** That is the `issue` skill, which sets the type, fields and body shape.
- **Driving an open pull request to green.** Use `pr-review-loop` once the pull request exists.
- **Triaging the backlog.** Rating and ordering many issues is the triage rule, not this flow.
- **A closed issue.** Report its state and reason and stop; reopening needs an explicit request.

## Status at every step

Transition the issue with the command for that row, and read the issue back. The commands and
read-back queries are in [references/status.md](references/status.md).

| Stage | Tracker status | The transition |
|---|---|---|
| Picked up, validating | Open, unchanged | Read-only. Leave labels and links alone while you validate. |
| Needs information or a decision | Open + `needs-human` | Post the findings on the issue, add `needs-human`, reply to the user and stop. |
| Blocked by another issue | Open + open `blockedBy` | Record the dependency if it is missing; report it and stop. |
| Validated, ready | Open, Status `Todo`, no `needs-human`, no open blocker | Post the confirmed scope on the issue, remove `needs-human`, move the Status to `Todo`. |
| In progress / in review | Open + open pull request saying `Closes #N` | Open the pull request; the backlog derives "In progress". Do not close the issue by hand. |
| Done through a pull request | Closed, `completed` | Merge; verify the pull request closed the issue. |
| Done without a pull request | Closed, `completed` or `not planned` | Post the outcome, then close with the reason that matches it. |

There is no separate tracker status for a local branch: the issue stays ready and open while
you work, and becomes "In progress" when the pull request opens. Do not invent a status label
or project column to fill the gap.

## 1. Pick up and read the tracker first

Read the issue, its comments and its links before touching the working tree:

```bash
gh issue view 123 --json number,title,body,state,stateReason,issueType,labels,blockedBy,closedByPullRequestsReferences,comments
git fetch origin main
git log -1 --format='%h %s' origin/main
```

- Read every comment: a previous validation, a user answer or a design decision may be there.
- If the issue is closed, stop and report its state and reason.
- If an open pull request or branch already works it, do not duplicate the work; report it and
  pick up the pull request with `pr-review-loop` if that is the request.
- If `blockedBy` has an open issue, the tracker status is **Blocked**. Record a missing blocker
  if you found one, report it and stop; do not start work ahead of the dependency.

## 2. Validate against `origin/main` before changing code

Validation is read-only. Check the issue against the commit you just recorded, not against the
issue's own wording. The full checklist is in
[references/validation.md](references/validation.md); the essential checks are:

- **Shape and evidence.** The body matches its issue type and every claim has real evidence:
  the path and line exist at `origin/main`, the quote matches, the reproduction runs, the link
  opens, and the described gap is still present.
- **Scope and done criteria.** What changes is clear, what is deliberately out of scope is
  clear, and a reviewer could tell when the issue is finished. A design choice the user has
  not made is a gap, not something to guess.
- **Dependencies and duplication.** No open blocker is unresolved, and no existing issue,
  merged pull request or current code already answers it.
- **Consumer impact.** A `Bug`, `Feature` or `Task` that reaches `pkl/`, the runner or the
  package answers whether consumers are affected, and how enforcement, warning and migration
  work. `None: <reason>` is an answer; a missing section is not.
- **Use here and by consumers.** An issue that adds a feature says how this repository and its
  consumers will each use it, as "Design a feature for this repository and for consumers" in
  `.agents/rules/consumer-impact.md` asks. No answer is a gap: ask before any design is settled.
- **Access and decisions.** Nothing needed to do the work (a credential, environment, owner
  decision or external answer) is missing.

A valid, clear issue goes to step 4. Any failed check goes to step 3: **do not code around a
gap or fill it with a guess**.

## 3. When validation fails, send it back and stop

1. Write the findings as a short table: the check, **valid** or **gap**, the evidence (a
   `path:line`, command output or commit), and the specific question or decision needed.
   Separate blocking gaps from optional suggestions.

2. Post the same findings as an issue comment, so the public record carries them, naming the
   commit they were checked against:

   ```bash
   cat > /tmp/issue-findings.md <<'EOF'
   ## Validation findings

   Checked against `origin/main` at abc1234.

   - `path/file.rs:42` no longer matches the quoted line; the line now says ...
   - The issue does not say whether ... Should it ... or ...?
   EOF
   gh issue comment 123 --body-file /tmp/issue-findings.md
   ```

3. Transition to **Needs a person** and verify the label landed:

   ```bash
   gh issue edit 123 --add-label needs-human
   gh issue view 123 --json labels --jq '[.labels[].name]'
   ```

4. Reply to the user in chat with the same findings and stop. Do not create a branch, edit code
   or open a pull request. Wait for instructions rather than polling.

5. When the user answers, re-read the issue and the answer and re-run validation against the
   current `origin/main`. If a gap remains, repeat this step with the updated findings. Only a
   re-validated, complete issue moves on.

If validation shows the issue is invalid, duplicated or should not be done, report that finding
and the proposed resolution instead of implementing it. Do not close it unilaterally unless the
user has already confirmed that outcome; then go to step 7.

## 4. On a valid, clear issue, make it ready

- Post a short validation comment on the issue recording the confirmed scope, any answers the
  user gave and the done criteria. Decisions made in chat are invisible to the next reader
  otherwise.

- Transition to **Ready** by removing `needs-human` if it was set and moving the native Status
  to the repository's planned status, `Todo`. The Status is set over GraphQL by id: read the
  issue's id and the statuses, then set it, as
  [references/status.md](references/status.md#ready-and-in-progress) shows, and read it back:

  ```bash
  gh issue edit 123 --remove-label needs-human
  gh api graphql -f query='query($n: Int!) { repository(owner: "pantheon-org", name: "pantheon-scaffold") {
    issue(number: $n) { status { name category { key } } } } }' -F n=123 \
    --jq '.data.repository.issue.status'
  gh issue view 123 --json state,labels,blockedBy \
    --jq '{state, labels: [.labels[].name], blockedBy: [.blockedBy.nodes[].number]}'
  ```

The issue is ready when it is open, its Status is `Todo` (category `planned`), it has no
`needs-human` label and no open blocker. Leave an issue already at `In progress` where it is.
An issue the review left at `Backlog` is validated here like any other:
the review is decision support, and this validation is the person's call it supports. If the
issue lacks its type, `Priority` or `Effort` and the issue itself answers them, set them as the
triage rule says while you are here; otherwise treat the missing fact as a validation gap.

## 5. Implement on a branch from `origin/main`

```bash
git fetch origin main
git switch -c feat/123-short-slug origin/main
```

- Name the branch `<type>/<issue>-<slug>`, with the type from `.github/commit-types.txt`; the
  pre-push hook and the pull request gate both expect it.
- Keep unrelated dirty changes; do not revert them. Keep the change to the validated scope and
  report unrelated findings once at the end instead of fixing them here.
- Follow the repository's rules for the area: test first, docs in the same commit, regenerate
  rendered files and the frozen baseline when a Builtin changes, regenerate
  `contract.schema.json` when the contract changes, and run the validation commands before
  pushing.
- Commit in small conventional commits with no session link or session ID.
- The issue stays open and ready while the branch is local. If the session stops mid-work,
  write a handover and leave the issue open; a handover is not a resolution.

## 6. Open the pull request and close through it

Build the description from `.github/pull_request_template.md`: keep `## What`, `## Why` and
`## Notes` in order, write the `Consumer-Impact:` line when the change touches `pkl/` or the
runner, and end with `Closes #123` only when every scoped item and acceptance criterion is
done. If the pull request is only one part of the issue, use `Refs #123` and leave the issue
open, but only on a `Feature` or with a `Remaining:` line naming the acceptance criteria left:
the `Pull Request Issue` check fails `Refs` to any other issue (`options.prIssueRefs`).

```bash
cat > /tmp/pr-body.md <<'EOF'
## What

...

## Why

...

## Notes

- Verification: ...

Consumer-Impact: none: ...
Closes #123
EOF
git push -u origin HEAD
gh pr create --title "type(scope): lowercase summary" --body-file /tmp/pr-body.md
```

Opening the pull request with `Closes #123` is the transition to **In progress**; the issue
appears under that section of the backlog page and GitHub links the pull request. Do not close
the issue by hand while the pull request is open. Use `pr-review-loop` for red checks and
review comments until the pull request merges, then read the issue back to confirm it closed as
`completed`. If a merged pull request did not close the issue, close it as completed with a
comment naming the pull request.

A concluded `Spike` closes here when its deliverable is a committed file: an ADR, a
`docs/not-doing.yaml` entry, or both. The pull request that adds it carries `Closes #<spike>`,
and an ADR in it is set to `Accepted`, because the owner's merge is the decision; a `Proposed`
ADR does not close a Spike. File every `Bug`, `Feature` or `Task` the decision calls for with
the `issue` skill before that pull request merges, give each one `Refs #<spike>`, and list them
in the pull request's Notes. They are not sub-issues of the Spike.

## 7. Resolve without a pull request

Some issues end without code. The outcome decides the close, and the tracker requires the
marker for a refusal:

- **Answered** (a `Question`): post a comment with the answer and its evidence, then close as
  completed:

  ```bash
  gh issue close 123 --reason completed --comment "Answered with evidence in the comment above."
  ```

- **Concluded with new issues only** (a `Spike` whose decision needs no ADR and no not-doing
  entry): file each `Bug`, `Feature` or `Task` the decision calls for with the `issue` skill,
  with `Refs #<spike>`, post a comment with the evidence that lists them, then close as
  completed. A Spike whose deliverable includes an ADR or a not-doing entry closes through its
  pull request (step 6). A Spike that concludes "no" also closes as completed, linking its
  not-doing entry; `not planned` is for refusing the Spike itself.

- **Duplicate or superseded:** add `Superseded-by: #456` to the issue body, then close as not
  planned.

- **Refused as not doing:** add the entry to `docs/not-doing.yaml` with its `reopen_if`, add
  `Not-doing: <id>` to the issue body, then close as not planned.

Never close as `not planned` without one of those two markers; `backlog check` fails on it.
The body edit and close commands are in [references/status.md](references/status.md). After any
close, read the issue back and run `cargo run -q -p scaffold-release -- backlog check`.

## Anti-patterns

Each of these looks like progress and costs the next reader. WHY is the reason behind the rule.

- **Coding before validation.** BAD: branch on a vague issue and patch the first plausible
  cause. GOOD: check the claim at the recorded commit; if a gap remains, post findings, add
  `needs-human` and stop. WHY: a plausible patch for the wrong problem is harder to remove
  than to avoid, and the user cannot correct a decision they were never asked about.
- **Starting a blocked issue.** BAD: work now and rebase on the blocker later. GOOD: report the
  open `blockedBy` issue and wait. WHY: the dependency may change the design, and the backlog
  page already says the issue is blocked.
- **Removing `needs-human` before the answer is validated.** BAD: clear the label as soon as
  the user replies. GOOD: re-check the reply against `origin/main`, then clear it. WHY: a
  partial answer still leaves an unclear issue, and the backlog page would call it ready.
- **Leaving the findings only in chat.** BAD: ask the user in chat and leave the issue blank.
  GOOD: post the same findings as a dated comment on the issue. WHY: the next session and the
  reviewer see the issue, not the conversation.
- **Inventing a status label or board column.** BAD: add `status: in-progress` so the issue
  moves before a pull request exists. GOOD: use the native signals in
  [references/status.md](references/status.md). WHY: the backlog derives status from those
  signals and a second copy drifts silently.
- **Manually closing while a pull request is open.** BAD: close the issue after pushing, or
  use `Refs #123` when the work is complete. GOOD: use `Closes #123` and let the merge close
  it. WHY: a closed issue makes the remaining review invisible, and `Refs` leaves finished
  work looking unfinished.
- **Closing not planned with no marker.** BAD: `gh issue close 123 --reason "not planned"`.
  GOOD: add `Superseded-by: #456` or `Not-doing: <id>` first, then close. WHY: `backlog check`
  fails an unrecorded refusal, and the next reader cannot tell it from an accidental close.
- **Fixing large unrelated findings in the same change.** BAD: a drive-by change of more than an hour because the issue is
  nearby. GOOD: report it once at the end, and file it only as the new-issues rule allows. A finding under an hour is not
  this case: fix it in its own commit and name it in the Notes. WHY: a large extra change stops the pull request matching the
  issue it claims to close.

## References

- [Status transitions and commands](references/status.md) — the exact tracker mutations, the
  markers and the read-back checks.
- [Validation checklist](references/validation.md) — the checks by issue type, evidence
  commands and the findings template.
- The repository's rules for issues, triage, pull requests, consumer impact, commits,
  rendered files and validation remain authoritative where this procedure names them.
