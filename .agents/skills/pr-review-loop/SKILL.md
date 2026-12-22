---
name: pr-review-loop
description: >-
  Drive a pull request from its first review to merge: take stock of every red check and every
  open review comment, decide which are real with pr-findings-review where contested, fix them,
  verify locally, push once, reply on the ones that are wrong or stale, and watch the new run to
  green. Use this whenever a pull request has failing checks or comments to answer, when asked
  to "address the review", "follow up on the PR", "get this merged", "why is the PR red", "check
  the open comment again" or "the pipeline is failing", and when a bot's comment is still open
  after a push. It is the queue and the loop around the pr-findings-review and
  pipeline-failures skills, which judge one finding and one job. Not for judging a single
  finding or documentation claim in isolation, for gating a completed Spike's evidence (use
  spike-review), for writing the change itself, or for reviewing somebody else's pull request
  you cannot push to.
---

# Pull request review loop

A pull request has two queues that both look like a verdict and neither is one. Checks report on a
commit, not on your working tree, and review comments report on a diff, not on the head. Between
them sit the three mistakes this skill exists to prevent: fixing a finding that a later commit
already fixed, answering a comment the next reader will never see, and pushing so that every green
tick you were waiting for disappears.

The loop is the same every time: establish the head, sort both queues, change what is real, answer
what is not, push once, and take stock again. It ends when the required checks pass on the head and
every open thread has an answer on the head.

## Mindset

A check reports on a commit and a comment reports on a diff, so both are history the moment you
push. Treat every item as evidence about a specific commit, verify it against the head, and answer
where the next reader looks. The loop costs one push per batch; the shortcuts — fixing a stale
finding, replying before the push, silencing a check — cost the reader a day.

## When to use

Use it whenever a pull request is open and not mergeable, or mergeable but unreviewed: a required
check is red, a reviewer or bot left comments, a bot's guide is still open after your push, the
branch is behind, or the owner asks what is left before a merge. It is also the right skill when a
pull request you just pushed has gone red and you need to know which failure is yours.

## When not to use

- **To write the original change.** That is the issue and the code; this skill starts once the
  change exists.
- **To judge one finding or one documentation claim in isolation.** `pr-findings-review` returns
  valid, invalid or unverifiable with the evidence; call it for that, and use this loop for the
  queue around it.
- **To diagnose one red job.** `pipeline-failures` holds the recipe book and the exact command to
  reproduce; call it once you have decided the failure is yours to fix.
- **To gate a completed Spike or its evidence bundle.** `spike-review` returns accept, accept with
  conditions, return for evidence, reject or decision needed; a pull request is not a Spike gate.
- **On a pull request you cannot push to.** Without write access there is no loop, only a review.

## The loop

### 1. Establish the head before you read anything

```bash
gh pr view 351 --json headRefOid,mergeStateStatus,reviewDecision,isDraft \
  --jq '{head: .headRefOid[0:7], state: .mergeStateStatus, review: .reviewDecision}'
```

Every check and comment you are about to read describes *some* commit. Write the short SHA down.
A push rewrites it, and from that moment every pending check and every "updated until commit"
line refers to a commit that no longer exists. Most of the wasted turns in this loop come from
skipping this one line.

`mergeStateStatus` is the merge's own view: `BLOCKED` means a required check or a required review
is outstanding, `BEHIND` means the base moved, `DIRTY` means a conflict, `UNKNOWN` means GitHub has
not recomputed it yet — read it again after a push rather than acting on it.

### 2. Take both queues

```bash
gh pr checks 351                       # every check, with pass/fail/pending and a link
gh pr view 351 --json comments --jq '.comments[] | "\(.createdAt) \(.author.login) \(.body[0:200])"'
```

Inline review threads are not in either: they are GraphQL, and `isResolved` is the only field that
says whether the conversation is closed. [references/triage.md](references/triage.md) has the query
and what each state means.

Read the required list before the results. The ruleset file `.github/rulesets/protect-main.json`
names the contexts that block a merge; a red advisory check does not block, but it is still a signal
that something is wrong, and ignoring it because it is yellow is how a real failure reaches `main`.

### 3. Sort every item into one of four piles

For each check and each comment, write one line: what it says, and which pile it is in.

| Pile | Test | What happens to it |
|---|---|---|
| **Blocks the merge** | A required check is red on the head, or a reviewer requested changes | Fix it, or get the request withdrawn |
| **Needs an answer** | A finding or question that is wrong, already fixed, or out of scope | Reply on the pull request, with the evidence |
| **Stale** | It describes a commit that is not the head | Check the head, then reply that it is addressed or obsolete |
| **Nothing** | An advisory check that passes, a resolved thread, a bot's summary | Leave it alone |

The distinction that matters is **stale versus open**. A bot's guide, an inline comment and a check
annotation all name a commit; when that commit is not the head, the item is evidence about history,
not about the code you are about to merge. Fixing a stale finding is the most expensive mistake in
this loop, because it looks like diligence and it changes code that was already correct.

### 4. Fix the blockers, one reason per commit

Reproduce with the command CI runs, not a nearby one: the same `cargo test`, the same script, the
same tool version. Before the push, run the repository's own gates, for example
`./target/debug/pantheon-scaffold check .scaffold/config.pkl --allow-local-package pkl`. The pipeline-failures skill has the recipe book; when the failure is a finding
rather than a job, the pr-findings-review skill decides whether it is real first, because a fix for a false finding adds code that hides the truth.

Commit small and atomically, as the commits rule says. If a check
fails because a page is stale, update the page in the same commit as the source change; the
`Docs-Not-Needed:` marker is for a change that genuinely needs no page, and it belongs at the start
of a line in a commit message or as the `docs-not-needed` label — the description alone does not
count.

### 5. Answer the rest on the pull request

A reply in chat is not an answer. The next reader, the reviewer and the bot all read the pull
request, and an unanswered comment is indistinguishable from an ignored one.

```bash
gh pr comment 351 --body-file /tmp/reply.md
```

Reply with the evidence that decides it: the command and its output, the path and line, the commit
that already fixed it. For an inline thread, reply in the thread and then resolve it once the head
contains the fix or the reply:

```bash
gh api graphql -f query='mutation($id: ID!) { resolveReviewThread(input: {threadId: $id}) { thread { isResolved } } }' -f id=PRRT_xxx
```

Resolve after the push, never before. A resolved thread whose fix never landed is worse than an open
one, because it hides the gap from everyone who reads the pull request after you.

### 6. Push once, then take stock again

Batch the fixes into one push unless a check needs its own run. Then go back to step 1: the head
has changed, so every result you were holding is history.

Run straight after a push, `gh pr checks --watch` exits at once with `no checks reported`, because
GitHub has not created the runs yet. Wait a few seconds and run it again; it is not a failure and
it is not a reason to re-push.

A bot does not re-run on every push. In this repository PR-Agent runs on `opened`, `reopened`,
`ready_for_review` and `issue_comment` only, so a push leaves its guide pinned to the old commit;
`/review` as a comment refreshes it. That refresh needs a provider, and when the providers answer
`402` or "payment required" the guide stays stale — say so on the pull request instead of waiting
for a comment that cannot arrive.

### 7. Finish, and say what is left

The pull request is done when the required checks pass on the head, every open thread has an answer
on the head, and the description still describes the change: `Closes #N`, or `Refs #N` on a `Feature` or beside a
`Remaining:` line naming the criteria left (the `Pull Request Issue` check fails any other `Refs`),
what moved, and what deliberately did not.

Report the state as a short table — item, pile, what happened to it — and name anything still open,
with the reason. "Green" is a claim about a commit; say which one.

## Waiting without burning the session

`gh pr checks 351 --watch --interval 20` blocks until every check settles and then prints the
result. Use it once rather than a loop of reads. When the thing you are waiting for is a person,
wait for the event instead:

```bash
gh event listen --resource https://github.com/pantheon-org/pantheon-scaffold/pull/351 \
  --event com.github.pull_request.review.submitted.v1,com.github.pull_request.state.changed.v1 \
  --timeout 30m
```

Do not sleep-and-read in a loop: each read costs a turn and tells you what the watch would have
told you once.

## Anti-patterns

Each of these has cost a turn on this repository's own pull requests. WHY: every one looks like
progress while it happens, and the cost lands on the next reader.

- **Fixing a finding from an older commit.** A bot's guide names the commit it reviewed; when the
  head has moved, the finding is evidence about that commit, not about the head. BAD: re-fixing
  the line the guide quotes. GOOD: compare the guide's commit with `headRefOid`, verify on the
  head, and reply.
- **Replying "fixed" before the push.** The next reader checks the head and finds nothing. BAD: a
  reply written while the commit is local. GOOD: push, then reply with the commit's short SHA.
- **Silencing `Docs drift` with the label.** The label is for a change that needs no page. BAD:
  `docs-not-needed` on a pull request that changed a command. GOOD: write the page, or say in the
  commit why the page is still true.
- **Acting on a run for an older SHA.** A red check that has already been fixed still looks red in
  the list. BAD: "fixing" a failure whose run is for the previous commit. GOOD: read
  `headRefOid`, then the checks.
- **Waiting for a re-review that cannot happen.** A push does not trigger every bot, and a provider
  outage is not something the pull request can fix. BAD: polling the comments for an update. GOOD:
  state that the guide is stale, with the error, and act on the head.
- **Treating a green advisory check as approval.** A passing advisory check says nothing about a
  finding, and a failing one is a signal of a real break whether or not it blocks. BAD: "PR Agent
  is green, so the comment is fine." GOOD: judge the finding, and fix what is real.
- **Force-pushing to tidy a branch.** It rewrites the head, marks review comments outdated and
  discards the record of what was reviewed. BAD: force-push for a cleaner history. GOOD: a new
  commit, unless a message must change, and then say so on the pull request.

## Deliverable

A short table in the final message, and the same answers on the pull request where a reader will
look:

```text
Item                          Pile        What happened
Build, test, lint (055edae)   blocks      fixed in 0b12c3d; green on 0b12c3d
Docs drift                    blocks      page updated in the same commit
PR-Agent: expect() at pkg:114 stale       fixed in 055edae; guide pinned to d3d2207, reply posted
```

Then one line on the state: which commit is green, what is still open, and why.

## References

- [references/triage.md](references/triage.md) — the queries for checks, threads and review states,
  and what each state means.
- The `pr-findings-review` skill — whether one finding is real.
- The `pipeline-failures` skill — why one job is red, and the recipe book.
- The `spike-review` skill — whether a completed Spike's evidence supports its recommendation.
- The `pull-requests` rule — the description, the title and the issue line this repository requires.
