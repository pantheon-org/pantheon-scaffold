# ADR-0066: File a red bot pull request as a Bug issue

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Decided in the change that adds this file. The owner set the scope on #717 on 23-12-2026 (issuecomment-8007773080) and accepted the reviewed plan the same day.

## Context

Renovate pull requests #677, #671 and #678 went red for three different reasons. Finding each cause meant opening eleven jobs and searching their logs, and nothing outside those logs recorded the failures. `retry-runnerless.yml` filed an issue only for a red run on `main`. With Renovate merging green pull requests itself (#716), a red one now sits unattended until someone notices.

## Decision

`.github/workflows/bot-pr-failures.yml` keeps one Bug issue per red pull request that a bot opened.

- **When it runs:** on `workflow_run` `completed` of every workflow with a `pull_request` trigger, and on `pull_request_target` `closed` (replaced for #951 by [ADR-0099](0099-close-bot-failure-issues-by-sweeping-from-the-default-branch.md), because GitHub refuses that trigger here).
- **How the work is split:** a read-only `gather` job reads the logs. A `file` job holding only `issues: write` reads gather's report. Two close jobs hold no log text.
- **What the issue gets:** Priority `High`, Effort `Medium` and Readiness `Ready`.
- **When it closes:** when the pull request is green on its current commit, merges, or is closed.
- **Red runs on `main`** stay with `retry-runnerless.yml`, which gives its issue Priority `Urgent`, Effort `Medium` and Readiness `Ready`.

The field ids are passed as workflow `env`, as the issue-review Builtin passes Readiness.

## Alternatives considered

- **Every pull request, or every non-draft one,** rather than bot pull requests only. A person already sees their own red pull request, and filing for it would fill the backlog.
- **One filer for `main` and for pull requests,** either a new workflow that owns both, or `retry-runnerless-jobs.sh` extended. Each would rework the retry logic that already works. With two filers, each run is still filed by one of them only.
- **Leave Readiness unset.** The backlog page ranks only `Ready` issues, so a High or Urgent issue would sit under "Needs review".
- **A model diagnosis step in the same change.** It is optional in #717, and moved to an issue of its own to keep this change's security and drift surface small.
- **A concurrency group per pull request.** Without `queue: max`, which the pinned `actionlint` rejects, the group cancels a pending job and loses its failure. A run that filed beside an older open issue closes its own as superseded instead.
- **Skip release pull requests,** because #739 already comments on them. That comment covers only `ci`.

## Consequences

- A red bot pull request leaves one ranked issue that names the failed jobs, steps and error lines.
- `pull_request_target` runs with a write token on a pull request's event. No job checks out or runs pull request code, and zizmor's `dangerous-triggers` finding is ignored with that reason (the trigger is gone since ADR-0099; the same ignore now covers `workflow_run`).
- Every completed pull request run costs one short job, because the author is only known once the pull request is read.
- Two issues can exist for a moment. The later one closes itself, and every close closes them all.
- Checks from apps outside the workflows, and cancelled runs with no failed job, are not covered. A run that fail-fast cancelled counts as red (corrected for #935).
- `tests/shell/bot-pr-failures-workflow.bats` guards the watched list and each job's scopes. `tests/shell/bot-pr-failure-issue.bats` covers the script.

## Evidence

- [docs/bot-pr-failures.md](../bot-pr-failures.md)
- `.github/workflows/bot-pr-failures.yml`, `.github/scripts/bot-pr-failure-issue.sh`, `.github/scripts/set-issue-fields.sh`
- #717, #716, #739, #523
