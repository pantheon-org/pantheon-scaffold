# Bug issues for red bot pull requests

When a pull request that a bot opened goes red, `.github/workflows/repo-bot-pr-failures.yml` files one Bug issue for it. The issue says what failed, where, and the error, without anyone opening the job logs. The issue closes itself when the pull request is green, merged or closed. The workflow is this repository's own, not a Builtin. [ADR-0066](adr/0066-file-a-red-bot-pull-request-as-a-bug-issue.md) records the decision, and #717 the request.

## What files an issue

A pull request counts when its author's type on GitHub is `Bot`. Today that means Renovate, the release App (the release-please and release-bump pull requests) and `update-pins`. A pull request a person opened never files one, even if a bot later pushes to it.

A run counts as red when it is a `pull_request` run of a watched workflow and ends `failure`, `timed_out` or `startup_failure`, or ends `cancelled` with a job that ended `failure` or `timed_out`:

- **A run that fail-fast cancelled is red.** `ci` cancels its own run as soon as a job fails (#413), so that run ends `cancelled`, not `failure`. The issue lists the jobs that failed or timed out, not the ones the cancel stopped.
- **A run cancelled with no failed job is not red.** `ci`, `testing` and `shell-tests` cancel a run when a newer push replaces it. A replaced run is also stale, so it files nothing even if one of its jobs had failed.
- **The watched workflows** are every workflow with a `pull_request` trigger, listed by name under `workflow_run`. `tests/shell/bot-pr-failures-workflow.bats` fails when one is missing from the list, for example after a workflow is added or renamed.
- **A stale run files nothing.** When the run's commit is no longer the pull request's head, because Renovate rebased it, the newer run decides.
- **A macOS job with no runner files nothing yet.** When every failed job of a `ci`, `mutation` or `features-macos` run is a macOS job that got no runner, and the run is below attempt 3, `repo-retry-runnerless.yml` re-runs it. Nothing is filed until the retries are used up, and both scripts default to the same limit (`MAX_ATTEMPTS`, 3).

Red runs on `main` are not filed here. `repo-retry-runnerless.yml` files those, one issue per run ([runner-binary.md](runner-binary.md)).

## What the issue holds

The issue's first line is a hidden marker naming the pull request, `<!-- bot-pr-failure: <number> -->`. That marker is how the workflow finds the issue again. The issue is titled `ci: bot pull request #<number> is red` and holds:

- the run, with its link, the commit and the attempt;
- each failed job, up to 20, with its failing step;
- the job's error lines (`##[error]`) and the 5 lines before each, without timestamps. Each job gets at most 40 lines, and all jobs together at most 8 KB, cut on line boundaries; When a log cannot be read, the issue says so and the run logs a warning.
- the Consumer impact, Acceptance criteria and Conditions of satisfaction sections that `backlog check` asks of a Bug.

The issue gets Priority `High`, Effort `Medium` and Readiness `Ready`, and its native Status moves to the first planned status (`Todo`), so it is ranked on the backlog page. `issue-review` never reviews it, because it skips issues a bot opened.

Log text is untrusted input, so it is handled with care:

- Terminal escape sequences, such as colour codes, and other control characters are removed. gh refuses to print a log that holds them unless it is passed `--allow-escape-sequences`, so the script passes that flag when the installed gh knows it.
- It sits in a code fence longer than any run of backticks inside it, so it cannot close the fence.
- Every `<!--` in it is broken up, so it cannot forge the marker.
- The marker only counts on the body's first line.

## When the pull request goes red again

- **The issue is open:** the run is added as a comment, once per run.
- **The issue was closed after the pull request went green:** the issue is reopened and the run added. No second issue is filed. GitHub puts a reopened issue at `Backlog`, so the script moves it to the first planned status (`Todo`) again. Its Priority and Effort stay as they are.
- **Two watched workflows file at the same moment:** the run whose issue is not the oldest open one adds itself to the oldest. It then closes its own issue as not planned, with `Superseded-by: #<oldest>` in the body.

There is no concurrency group. GitHub would cancel a pending job in the group, and that failure would be lost. Keeping every pending job needs `queue: max`, which the pinned `actionlint` does not accept yet.

## What closes the issue

Every close is as completed, with a comment that says why:

- **Green.** A watched run of the pull request ends without being red, on the pull request's current commit. The workflow then reads the newest run of every workflow on that commit. When all have completed and none is red, counting a cancelled run with a failed job as red, every open issue of the pull request is closed.
- **Merged or closed.** Every open issue of the pull request is closed, and the comment says whether it merged. [How that starts](#how-closing-starts) is below.

## How closing starts

GitHub refuses `pull_request_target` on this public repository, so the workflow cannot listen for the close itself (#951). Instead:

1. `.github/workflows/pr-bot-closed-trigger.yml` (**PR: Bot closed trigger**) runs on `pull_request` `closed` for a pull request a bot opened. It has no token scopes and does nothing else.
2. When it completes successfully, `repo-bot-pr-failures.yml` starts on `workflow_run`, from the default branch, and runs `close-on-closed`. A pull request a person opened skips the trigger's job, so no sweep follows it.
3. The same job also runs once a day, on a schedule. GitHub starts no `pull_request` run for some closes, such as a pull request with a merge conflict, so the schedule picks those up.

The job takes nothing from the event. It reads the open issues that carry a marker, asks GitHub about each one's pull request, and closes the issues of the closed ones. A pull request it cannot read keeps its issue and fails the run, after the others are done.

## Tokens

Each job holds the workflow token with only the scopes its part needs:

| Job | Scopes | Reads |
| --- | --- | --- |
| `gather` | `contents`, `actions` and `pull-requests`, all read | the run, the pull request, the job logs |
| `file` | `contents` read, `issues` write | gather's report, never a log |
| `close-on-green` | `contents`, `actions` and `pull-requests` read, `issues` write | the runs on the commit, never a log |
| `close-on-closed` | `contents` and `pull-requests` read, `issues` write | the open issues and their pull requests, never a log |
| `dry-run` | `contents`, `actions` and `pull-requests`, all read | the run, the pull request, the job logs |

Every job checks out only `.github/scripts` from `main`, without credentials. No job runs code from the pull request.

The three issue field ids are the organisation's: Priority `35707026`, Effort `35707029` and Readiness `51745934`. The workflow passes them to `.github/scripts/set-issue-fields.sh`. A refused write is a warning: the issue stays filed, and `backlog check` would then name it. The same script sets the Status over GraphQL and needs no id for it. A Status that cannot be read or set is a warning too: the issue then waits under "Needs review" on the backlog page until a person moves it.

The workflow spends one short job on every completed pull request run of a watched workflow, including runs of pull requests a person opened. The author is only known once the script reads the pull request.

## Run it by hand, or turn it off

- **Dry run.** On the repository's **Actions** tab:
  1. Pick **bot-pr-failures** in the list of workflows.
  2. Choose **Run workflow** and enter the id of a finished run of a bot pull request. The id is the number at the end of the run's URL.
  3. Open the **Show the issue a past run would file** job. Its summary holds the issue the workflow would file, and nothing is written.

  The pull request may be closed, or on a newer commit. A closed pull request's old runs no longer name it, so the dry run finds it through the run's commit, and failing that takes the newest pull request on the run's branch.

- **Turn it off.** Set the repository variable `BOT_PR_ISSUES` to `off`: **Settings**, then **Secrets and variables**, **Actions**, the **Variables** tab. Every job is then skipped. Delete the variable, or set any other value, to turn it back on.

## What it does not cover

- **Checks from apps outside the workflows,** such as a status from an external service. Renovate still counts them red.
- **A run that ends `cancelled` with no failed or timed out job,** including a macOS job that never got a runner after the last retry.
- **Release pull requests also get the [#739 comment](release-process.md)** when `ci` is red. The issue and the comment both stay: the comment only covers `ci`.
