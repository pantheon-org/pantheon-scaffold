---
name: project-retrospective
description: Look back at this project over a period and write a validated report on what went right, what was missed, what to improve, and the shape, health and quality of the code, with measured figures, recommended actions and what changed since the last report; or review one minor release on a page and propose the next round of issues. Use when asked for a retrospective, a project health report, a project review, a release review, "what have we missed", "how healthy is the project", "run the retrospective again", "review the release" or "what should we work on next after this release". Not for judging one Spike (use spike-review), one pull request (use pr-findings-review), one red CI job (use pipeline-failures) or another repository (use onboarding-report).
---

# Project retrospective

## Mindset

The report answers "is this project doing what it is for, and what should change first". Green checks and a high merge count do not answer it: the first report found fast delivery that no consumer had received. Start from the outcome, then look for the reason, and give each claim a proof a reader can open.

## Prerequisites

- A checkout of the project, on a fetched default branch, and `GH_REPO` set to it as `owner/name`.
- `gh` signed in, `git`, `jq` and mikefarah `yq` v4.
- The shape of the report: copy [assets/templates/retrospective.yaml](assets/templates/retrospective.yaml); [assets/schemas/retrospective.schema.json](assets/schemas/retrospective.schema.json) is the source of truth.
- The shape of a release review: [assets/templates/release-review.yaml](assets/templates/release-review.yaml) and [assets/schemas/release-review.schema.json](assets/schemas/release-review.schema.json).

## When to Use

- The owner asks how the project went over a period, or how healthy it is now.
- An earlier report exists and the owner wants to know what changed.
- A minor release is out and the owner asks what it achieved and what comes next.

## When Not to Use

- The question is about one change, one failure or one decision: use the skill for that.
- The owner wants a finding fixed. The report ends with proposals; each fix is work of its own.

## Which report to write

| What happened | What to write |
|---|---|
| A minor release, such as 0.13.0 | A release review: follow [references/release-review.md](references/release-review.md) instead of the procedure below |
| About a month since the last full report, or the owner asks for one | The full report: the procedure below |
| A patch release, such as 0.12.1 | Neither, unless the owner asks |

## The report is private

The project can be public, and the report names its open security gaps. Keep the report in the ignored working folder, or on a page only the owner can open. Never commit it, and never post it or a part of it to an issue, a pull request or a discussion. Never write the name or value of a secret in it.

## Procedure

This is the full report. Everything here reads. Change no file outside the working folder, no issue and no setting. File an issue or change its fields only after the owner has approved the list.

### 1. Fix the period and find the last report

```bash
export GH_REPO=pantheon-org/pantheon-scaffold
git fetch origin main && git rev-list --left-right --count origin/main...HEAD
reports="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.context/findings"
ls "$reports" | grep -E -- '-(retrospective|release-review-.*)\.yaml$'
```

That folder is the main checkout's ignored one. A report kept in a worktree goes when the worktree is removed, and the next run then has nothing to compare with.

Start the period the day after the `to` of the last full report, unless the owner names one. `since_last.report` is the newest file of either kind. With no earlier report, ask for the start date or use the first commit's. Set `since_last` to `null` then.

Verify: the left count is 0, and you can say both dates.

### 2. Collect the figures

```bash
work="$(mktemp -d)"
scripts/collect-figures.sh 2026-11-07 2026-12-27 > "$work/figures.json"
scripts/consumer-versions.sh <owner/repo>... > "$work/consumers.json"
```

Take the consumers from the last report, and add any adopted since. Each `null` figure is named on standard error: try once more, then leave it `null` and say so under `limits`.

Verify: both files are JSON, and you can explain every `null`.

### 3. Run the checks

Run the project's own validation commands, the independent ones side by side, each with its output in a file. Record every check considered, with `not-run` for those you skipped and why.

Verify: each `passed` rests on an exit code of 0 and a count of zero failures, not on a count of passes.

### 4. Look where the figures do not

Go through [references/where-to-look.md](references/where-to-look.md). It lists the questions for each section and the readings that were wrong before.

Verify: each finding has evidence you read yourself, and `issue` is a number you opened or `null` after a search of open and closed issues.

### 5. Write the report

Start from the template with the collected fields merged in, then replace every other value:

```bash
report="$reports/$(date +%Y-%m-%d)-retrospective.yaml"
yq -o=json '.' assets/templates/retrospective.yaml |
  jq --slurpfile f "$work/figures.json" --slurpfile c "$work/consumers.json" '. * $f[0] | .consumers = $c[0]' |
  yq -p=json -o=yaml '.' > "$report"
scripts/validate-retrospective.sh "$report"
```

The template's example values are valid, so `valid` does not prove that you replaced them: read the report once from top to bottom.

Order `missed` and `actions` by what the owner should do first. Give each action a `why`, and a `dropped` one the owner's `reason`. When the last report is a release review, add each action that `scripts/open-actions.sh` prints for it, with its text unchanged: the validator asks for them. Verify: `valid`.

### 6. Compare with the last full report

```bash
scripts/compare-figures.sh "$reports/<last date>-retrospective.yaml" "$report"
```

Under `since_last.changes`, say which of the last report's actions are done, dropped or still open, and which figures moved enough to matter. Compare totals only between periods of similar length. Verify: every open action of the last report is accounted for.

### 7. Recheck, render and deliver

```bash
scripts/recheck-issues.sh "$report"
scripts/render-retrospective.sh "$report" > "${report%.yaml}.md"
```

Run the recheck last. When it fails, correct the report, and read what closed the issue: the finding may be gone. Then set `rechecked_at` and render.

Give the owner the main finding, the three verdicts and the first action, with a link to the report. Ask which actions to file; file only those.

Verify: the recheck exited 0 after the last edit.

## Quick Commands

Paths are relative to this skill's folder; `collect-figures.sh` measures the checkout you run it from.

```bash
scripts/collect-figures.sh <from> <to>            # JSON; a figure it cannot read is null and named
scripts/consumer-versions.sh <owner/repo>...      # JSON; adopted, not-adopted or unknown
scripts/validate-retrospective.sh report.yaml     # Expected result: report.yaml: valid; also for a review
scripts/open-actions.sh last.yaml                 # JSON; what a report or a review left open
scripts/compare-figures.sh last.yaml report.yaml  # before, now and the change of each figure
scripts/recheck-issues.sh report.yaml             # Expected result: exit 0
scripts/render-retrospective.sh report.yaml       # prints Markdown, posts nothing
```

## Anti-Patterns

### NEVER deliver without rechecking the live state

WHY: work goes on while you write. Two findings of the first report, one of them urgent, were fixed within hours of being measured.

BAD: "Hold Monday's release", from a state read that morning.

GOOD: `recheck-issues.sh` says the issue is closed; read the fix, mark the action `done` and drop the urgency.

Consequence: the owner stops a release that was already safe.

### NEVER write zero for a figure you could not read

WHY: a failed call and an empty result look the same once both are 0, and the next report compares against it.

BAD: "0 failed runs", after a 502.

GOOD: `failed: null`, with a line under `limits`.

Consequence: the report shows an improvement that never happened.

### NEVER take a green check as proof that it did its job

WHY: in the first report, a reviewer was green when every model had failed, and a workflow had never started.

BAD: "Review: healthy, all runs green."

GOOD: open the last run and find what it produced: a comment, a file, a verdict.

Consequence: the gap the check was meant to close stays open, and looks closed.

### NEVER publish the report where the project is public

WHY: it names weaknesses before anyone has fixed them.

BAD: a GitHub issue with the rendered report.

GOOD: a private page for the owner, and a neutral issue per action once they approve it.

Consequence: the report becomes a list of targets.

### NEVER present a sample as the whole

WHY: the causes of hundreds of failed runs come from reading a few of them.

BAD: "76 runs failed on issue metadata."

GOOD: "76 runs failed; the six opened failed on issue metadata", and a line under `limits`.

Consequence: the owner funds a fix for a cause nobody confirmed.

### NEVER file the next round before the owner approves it

WHY: the Backlog page takes its order from the issue fields, so filing an issue or changing a `Priority` decides what is worked on next.

BAD: three new issues filed, then "here is what I propose".

GOOD: the list with each item `proposed`; after the answer, file and change only the `approved` ones.

Consequence: the owner's order is replaced by yours, and nobody sees when it happened.

## References

- [references/release-review.md](references/release-review.md): the review of one release, step by step.
- [references/where-to-look.md](references/where-to-look.md): the questions for each section, and the traps in the numbers.
- [assets/templates/retrospective.yaml](assets/templates/retrospective.yaml) and [assets/schemas/retrospective.schema.json](assets/schemas/retrospective.schema.json): the shape of the report.
