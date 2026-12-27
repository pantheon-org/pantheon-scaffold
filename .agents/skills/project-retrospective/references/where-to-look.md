# Where to look

The figures show how much happened. These questions show whether it worked. Answer each with something you opened.

## What went right

- Which earlier failure now has a check that would catch it?
- Which decision was measured before it was taken, and where is the record?
- Which action of the last report is done, and did it have the effect it was meant to have?

## What was missed

- **Did the work arrive?** Compare each consumer's version with the latest release. A consumer's own weekly check compares with the version it pinned, so green there does not mean current.
- **Is the upgrade tested from a version someone runs?** A dry run from a made-up starting point proves only that one.
- **Which checks passed without doing anything?** For each bot and scheduled workflow, open the last run and find its output. Look for runs that never started (`startup_failure`), jobs that are always skipped, and scripts that exit 0 when they could not read their input.
- **Are closed issues finished?** Compare completed issues that have a checklist with those that have an unticked box, then open a few. An unticked box does not prove that work is missing.
- **Does the first page tell the truth?** Read the version, status and platforms in the README against the latest release.

## What to improve

- **Rework:** find areas changed several times in a week with a different approach each time, and ask which fact was missing at the first.
- **Noise:** group failed runs by workflow, open up to six of each large group, and separate product failures from quota, permission and outage ones.
- **Priority:** compare the rating of a red run with the rating of the issue that causes it.
- **Weight:** list the rules, workflows and tools that manage the work itself, and ask what each has caught.

## Shape

- The largest modules and pages, and how many commits changed each in the period. Size with churn matters; size alone does not.
- Whether the direction of dependencies is enforced by a test or only described.
- Code that serves this repository next to code that serves its consumers.

## Health

- The four settings that `collect-figures.sh` reads, and Dependabot alerts, which need an administrator to read.
- Whether `SECURITY.md` names this project, and whether the route it gives works.
- Dependencies: the audit's result, and the review date of each ignored advisory.
- How many people could release this without the owner.
- Open bugs by priority, and how long the urgent ones have been open.
- The Actions cache against its limit, and what holds the space.

## Quality

- The last full mutation run: missed mutants, not only the workflow's colour. A timeout or a flake turns it red as well.
- Lint exceptions, and whether each has a reason.
- What no test can reach from here: triggers, permissions, quotas and tool versions show only on a real run.

## Traps in the numbers

- `without_review_decision` counts merged pull requests that were neither approved nor asked for changes. Some of them have comments.
- `open_now` is the state when it was read. The other issue figures cover the period.
- `plain_text_errors` and the line counts come from a text search. Use them to see a trend, not as an exact count.
- Cancelled runs are not in `failed`. When jobs fail fast, real failures hide among the cancelled ones.
- `still_prerelease` is the state now. A release from the last day of the period may not have been promoted yet.
