# Status transitions and commands

This repository records work status in native GitHub signals, including the native issue
Status (`Backlog`, `Todo`, `In progress` and so on, ADR-0072), not in a project board. The issue
review moves a passing issue to `Todo` when it is filed; a person or this flow moves it there
after validation. The backlog page (published with `--gate status`) and `backlog check` read
those signals, so every transition below is one of the real states the tracker can show. The
gate reads a status's category (`backlog`, `planned`, `started` and so on), not its name.

## The signals

| Stage | Signal | Backlog page section |
|---|---|---|
| Needs information or a person | Open issue with the `needs-human` label | Needs a person |
| Blocked | Open issue with an open issue in `blockedBy` | Blocked |
| Waiting on review | Open, Status unset or in the `backlog` category, nothing above applies | Needs review |
| Ready | Open, Status `Todo` or `In progress`, no `needs-human`, no open blocker | Under its `Priority` |
| In progress | Open issue with a pushed remote branch named `<type>/<issue>-<slug>` | In progress |
| In review | Open issue with an open pull request that says `Closes #N` | In progress |
| Done through a pull request | Closed with reason `completed` | Leaves the page |
| Done without a pull request | Closed with reason `completed` | Leaves the page |
| Not planned / superseded | Closed with reason `not planned` and a marker in the body | Leaves the page |

There is no signal for "someone is editing a local branch" that has not been pushed. Do not add a label, project item
or milestone to stand in for one: it would not be read by the backlog page and would disagree
with it.

## Read the tracker

```bash
gh issue view 123 --json number,title,body,state,stateReason,issueType,labels,blockedBy,closedByPullRequestsReferences,comments
```

A compact read-back after a transition:

```bash
gh issue view 123 --json state,stateReason,labels,blockedBy,closedByPullRequestsReferences \
  --jq '{state, reason: .stateReason, labels: [.labels[].name], blockedBy: [.blockedBy.nodes[].number], prs: [.closedByPullRequestsReferences[].number]}'
```

`gh issue view` does not return the `Priority` and `Effort` fields. Read them over GraphQL when
you need to check or set them; the `issue` skill's field reference holds the query and the
account's field ids. Set a missing field only when the issue itself makes the value clear.

## Needs a person

Add the label, post the findings, and stop:

```bash
cat > /tmp/issue-findings.md <<'EOF'
## Validation findings

Checked against `origin/main` at abc1234.

- ...
EOF
gh issue comment 123 --body-file /tmp/issue-findings.md
gh issue edit 123 --add-label needs-human
gh issue view 123 --json labels --jq '[.labels[].name]'
```

Remove it only after validation passes (including a re-validation after the user answers):

```bash
gh issue edit 123 --remove-label needs-human
gh issue view 123 --json labels,state,blockedBy \
  --jq '{state, labels: [.labels[].name], blockedBy: [.blockedBy.nodes[].number]}'
```

## Blocked

If the dependency is already recorded, just report it; if it is missing and real, record it and
read it back:

```bash
gh issue edit 123 --add-blocked-by 456
gh issue view 123 --json blockedBy --jq '[.blockedBy.nodes[].number]'
```

Do not start the issue while the blocker is open. When the blocker closes, the backlog derives
the issue back to its priority section, and validation should be run again before work starts.

## Ready and in progress

Post the confirmed scope, remove `needs-human` if present, move the native Status to the
repository's first status in the `planned` category (`Todo`), and start the branch from
`origin/main`. `gh issue edit` has no flag for the Status: read the issue's id and the
repository's statuses over GraphQL, then set it by id. Move it only out of the `backlog`
category or from no Status; leave an issue already at `In progress` where it is.

```bash
cat > /tmp/issue-validation.md <<'EOF'
## Validation confirmed

Checked against `origin/main` at abc1234. Scope: ...
EOF
gh issue comment 123 --body-file /tmp/issue-validation.md
gh issue edit 123 --remove-label needs-human
gh api graphql -F n=123 -f query='query($n: Int!) { repository(owner: "pantheon-org", name: "pantheon-scaffold") {
  issue(number: $n) { id status { name category { key } } }
  planningStatuses(first: 50) { nodes { id name category { key } } } } }' > /tmp/issue-status.json
issue_id="$(jq -r '.data.repository.issue.id' /tmp/issue-status.json)"
todo_id="$(jq -r '[.data.repository.planningStatuses.nodes[] | select(.category.key == "planned")][0].id' /tmp/issue-status.json)"
gh api graphql -f issue="$issue_id" -f status="$todo_id" -f query='mutation($issue: ID!, $status: ID!) {
  setIssueStatus(input: {issueId: $issue, statusId: $status}) { issue { status { name } } } }'
git fetch origin main
git switch -c feat/123-short-slug origin/main
```

Opening the pull request is the transition to in progress. Use the template headings and
`Closes #123` when the pull request finishes the issue; `Refs #123` when it is one part, which
the `Pull Request Issue` check accepts only on a `Feature` or beside a `Remaining:` line naming
the criteria left:

```bash
gh pr create --title "type(scope): lowercase summary" --body-file /tmp/pr-body.md
gh issue view 123 --json closedByPullRequestsReferences \
  --jq '[.closedByPullRequestsReferences[].number]'
```

Do not close the issue by hand while the pull request is open. After the merge, confirm the
issue closed as `completed`; if it did not, close it with a comment naming the pull request:

```bash
gh issue view 123 --json state,stateReason --jq '{state, reason: .stateReason}'
gh issue close 123 --reason completed --comment "Fixed in PR #456."
```

## Done without a pull request

### Answered or concluded

Post the answer and its evidence, then close as completed:

```bash
cat > /tmp/issue-answer.md <<'EOF'
## Answer

...
EOF
gh issue comment 123 --body-file /tmp/issue-answer.md
gh issue close 123 --reason completed --comment "Answered with evidence in the comment above."
```

### Duplicate or superseded

Preserve the existing body, append the marker, edit the body, then close as not planned:

```bash
gh issue view 123 --json body --jq .body > /tmp/issue-body.md
printf '\nSuperseded-by: #456\n' >> /tmp/issue-body.md
gh issue edit 123 --body-file /tmp/issue-body.md
gh issue close 123 --reason "not planned"
```

`Superseded-by: #456` says the work happens in issue #456. A duplicate and a redirect both use
this marker, not a not-doing entry.

### Refused as not doing

First add the entry to `docs/not-doing.yaml` with its `what`, `why`, `reopen_if`, `decided` and
`decided_in`, then add the `Not-doing: <id>` marker to the issue body and close as not planned:

```bash
gh issue view 123 --json body --jq .body > /tmp/issue-body.md
printf '\nNot-doing: no-example-entry\n' >> /tmp/issue-body.md
gh issue edit 123 --body-file /tmp/issue-body.md
gh issue close 123 --reason "not planned"
```

The id must match the entry in `docs/not-doing.yaml`. A close as not planned with neither
`Not-doing: <id>` nor `Superseded-by: #<issue>` fails `backlog check`, so read the issue back
and run the check:

```bash
gh issue view 123 --json state,stateReason,body \
  --jq '{state, reason: .stateReason, markers: (.body | split("\n") | map(select(startswith("Not-doing:") or startswith("Superseded-by:"))))}'
cargo run -q -p scaffold-release -- backlog check
```
