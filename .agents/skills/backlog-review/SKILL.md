---
name: backlog-review
description: >-
  Review every open issue at once and report what must ship for the project to be clean, what is already done, what to
  park and why the list keeps growing. Use when asked to go through the backlog, to cut the backlog, "what do we need to
  ship", "why do we have so many open issues", "we open more issues than we close" or "get to a clean project". Not for
  filing one issue (use issue), working one (use work-issue), looking back over a period (use project-retrospective) or
  judging one Spike (use spike-review).
---

# Review the backlog

## Mindset

The owner does not want the list described. They want to know the smallest set of issues that makes the project clean, and
what can stop being their problem. A report that calls everything important has failed. So define "clean" first, sort every
issue against that definition, and make the counts add up.

## When to use

- The owner asks what to ship, what to drop or how to shrink the open list.
- Issues are being opened faster than they are closed.
- Before a round of work, when the ranked page no longer says what matters.

## When not to use

- One issue is in question: validate it with `work-issue`.
- The question is about the code or a past period: use `project-retrospective`.

## Procedure

Steps 1 to 5 only read. Step 6 writes, and only after the owner answers.

### 1. Read the whole list

REST works where GraphQL is refused, as in a cloud session. Page until a page is short of 100.

```bash
work="$(mktemp -d)"
for page in 1 2 3 4; do
  gh api "repos/{owner}/{repo}/issues?state=open&per_page=100&page=$page" > "$work/open-$page.json"
done
jq -s 'add | map(select(.pull_request | not))' "$work"/open-*.json > "$work/open.json"
jq -r '.[] | [.number, .type.name, .status.name,
  ([.issue_field_values[]? | select(.issue_field_name == "Priority") | .single_select_option.name] | first),
  .parent_issue_url, .title] | @tsv' "$work/open.json"
```

Verify: the number of rows equals the open issues in the tracker. Read the pinned Backlog page as well.

### 2. Find what is already done or under way

```bash
git fetch origin main && git log origin/main --format='%h %s%n%b' | grep -iE '(closes|refs|fixes) #[0-9]+'
gh api "repos/{owner}/{repo}/pulls?state=open" --jq '.[] | "#\(.number) \(.head.ref) \(.title)"'
```

- An issue a merged pull request finished, or one whose condition now holds (a red run that has since passed), goes under
  "close now". Open the run or the pull request before saying so.
- Other sessions work the same repository. Mark an issue with an open pull request or a pushed branch as in flight, and
  never park it.

### 3. Count the flow

Count issues opened and closed since the start of the month and over the last seven days, from
`issues?state=all&since=<date>`. Filter on `created_at` and `closed_at`: `since` alone also returns old issues that were
only edited.

### 4. Sort every issue into one group

Follow [references/sorting.md](references/sorting.md). Check the sum: the groups must equal the count from step 1, with no
issue in two.

### 5. Report

Fill [assets/report.md](assets/report.md) and give it as a document the owner can open; without one,
write it to the ignored working folder's `findings/`, dated. Say how sure you are: which issues you re-checked in the code and
which you sorted by title, type and `## Consumer impact` only.

Then ask one question: what to do with the parked issues. Offer closing them, closing all but the High ones, and keeping
them open at `Low`.

### 6. Apply the answer

Follow [references/applying.md](references/applying.md). Read each issue again just before writing: other sessions close and
file issues while you work.

## Anti-patterns

Each one produces a report that reads well and leaves the list as long as before.

- **NEVER park by count.** WHY: a target number makes real consumer bugs disappear. BAD: "close the oldest 80". GOOD: park a
  group with the event that would reopen it.
- **NEVER trust the priority field alone.** WHY: whoever filed set it, one issue at a time. BAD: ship every High. GOOD: ship
  what breaks the definition of clean, and name the High ones you parked.
- **NEVER give a list the owner cannot check.** WHY: an uncounted group hides issues nobody sorted. BAD: "about 90 can
  wait". GOOD: every number, in one group.
- **NEVER file issues from the review.** WHY: the review exists because the list grows. BAD: a follow-up issue for each
  observation. GOOD: propose a rule, and file only what the owner asks for.
- **NEVER keep a ranking outside the tracker.** WHY: a second copy goes stale and nothing fails. BAD: a hand-kept order in
  a document. GOOD: change the fields and let the Backlog page follow.

## References

- [references/sorting.md](references/sorting.md): the definition of clean, the groups and the reopen events.
- [references/applying.md](references/applying.md): the commands for each answer, and how to check them.
- [assets/report.md](assets/report.md): the shape of the report.
