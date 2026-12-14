# Reading the two queues

The commands behind the procedure, and what each state means. Everything here reads the
pull request; nothing here changes code.

## The head, and the merge's own verdict

```bash
gh pr view 351 --json headRefOid,mergeStateStatus,reviewDecision,isDraft,baseRefName \
  --jq '{head: .headRefOid, state: .mergeStateStatus, review: .reviewDecision, draft: .isDraft}'
```

| `mergeStateStatus` | Means |
|---|---|
| `BLOCKED` | A required check or a required review is outstanding |
| `BEHIND` | The base branch moved; the branch needs a rebase or a merge |
| `DIRTY` | A conflict with the base |
| `UNSTABLE` | A non-required check is red; the merge is still possible |
| `UNKNOWN` | GitHub has not recomputed it yet; read it again |

`reviewDecision` is `APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED` or null. A request for
changes blocks even when every check is green.

## Checks: which ones block

```bash
gh pr checks 351
gh pr view 351 --json statusCheckRollup --jq '.statusCheckRollup[] | {name, status, conclusion, detailsUrl}'
```

The required contexts are the `required_status_checks` entries of the active ruleset, in
`.github/rulesets/protect-main.json`:

```bash
jq -r '.rules[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context' \
  .github/rulesets/protect-main.json
```

A check whose name is not in that list can be red without blocking the merge. It is still worth
reading: the advisory checks here are Plumber, agnix, aislop, betterleaks, ctxharness and PR Agent,
and each of them can see a real problem that the required checks do not.

`gh pr checks --watch --interval 20` blocks until every check settles. Run straight after a push it
prints `no checks reported on the '<branch>' branch` and exits 0, because GitHub has not created
the runs yet; wait a few seconds and run it again.

## The run behind a red check

The link in `gh pr checks` is the job. `gh run view <job-id> --log` prints its log; the step that
exited non-zero is the one to read, not the run summary. `pipeline-failures` turns that into a
diagnosis and a recipe.

## Review threads: the only record of "resolved"

Inline comments are not in `gh pr view --json comments`. They are review threads, and only GraphQL
says whether one is closed:

```bash
gh api graphql -f query='
query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      reviewThreads(first: 100) {
        nodes {
          id
          isResolved
          isOutdated
          path
          line
          comments(first: 10) { nodes { author { login } body } }
        }
      }
    }
  }
}' -f owner=pantheon-org -f name=pantheon-scaffold -F number=351 \
  --jq '.data.repository.pullRequest.reviewThreads.nodes[]
        | {id, isResolved, isOutdated, path, line, first: .comments.nodes[0].body[0:120]}'
```

| Field | Means |
|---|---|
| `isResolved` | Someone closed the conversation; it says nothing about whether the code changed |
| `isOutdated` | The lines the comment was written against have moved or changed since |
| `path`, `line` | Where it was written; `line` is null for a comment on the whole file |
| `comments` | The thread, oldest first; the first is the finding, the rest are replies |

A thread that is `isOutdated` is not necessarily fixed, and one that is not outdated may still be
stale: compare the commit the review names with `headRefOid`.

## Review summaries and plain comments

```bash
gh pr view 351 --json reviews --jq '.reviews[] | {author: .author.login, state, submittedAt, body}'
gh pr view 351 --json comments --jq '.comments[] | "\(.createdAt) \(.author.login) \(.body[0:200])"'
```

A review summary carries the state (`APPROVED`, `CHANGES_REQUESTED`, `COMMENTED`) and the body a
reviewer wrote above the inline comments. A plain comment is where a bot posts its guide, and where
`/review` goes.

## Replying and resolving

Reply in the thread, not beside it:

```bash
gh api graphql -f query='
mutation($thread: ID!, $body: String!) {
  addPullRequestReviewThreadReply(input: {pullRequestReviewThreadId: $thread, body: $body}) {
    comment { id }
  }
}' -f thread=PRRT_xxx -f body="Fixed in 055edae: the helper filters the line instead of compiling a pattern."
```

For a whole pull request, a plain comment is enough:

```bash
gh pr comment 351 --body-file /tmp/reply.md
```

Resolve only once the head contains the fix or the reply:

```bash
gh api graphql -f query='
mutation($thread: ID!) { resolveReviewThread(input: {threadId: $thread}) { thread { isResolved } } }
' -f thread=PRRT_xxx
```

## Re-running a review bot

This repository's PR-Agent runs on `opened`, `reopened`, `ready_for_review` and `issue_comment`.
A push does not trigger it, so its guide stays pinned to the commit it reviewed until a comment asks
for a new one:

```bash
gh pr comment 351 --body "/review"
```

The guide updates in place, and its first line names the commit it covers. When the run cannot
reach a model, the guide does not move; `gh run view <job-id> --log` shows why, and the honest move
is to say on the pull request that the guide is stale and which commit it covers.

## Waiting

```bash
gh pr checks 351 --watch --interval 20
gh event listen --resource https://github.com/pantheon-org/pantheon-scaffold/pull/351 \
  --event com.github.pull_request.review.submitted.v1,com.github.pull_request.state.changed.v1 \
  --timeout 30m
```

The first waits for the checks; the second waits for a review or a state change. Both are one call,
not a loop. `gh event listen` exits with status 8 on timeout.
