# ADR-0086: Retry an outage once and offer a re-run from the pull request

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** Decided in the change that adds this file: the owner asked for it and agreed to try the design in the project chat. The owner accepted it in the project chat on 26-12-2026.

## Context

Checks went red because a service they download from failed: GitHub answered 503 during `setup-mise` on one pull request, and npm answered 404 for a published package on another. Nothing retried either, and a person had to work out that the change was not at fault and re-run the jobs.

## Decision

A run whose failed jobs all match a short list of download errors is re-run once, and when it is still red from an outage the pull request gets one comment whose checkbox re-runs the failed jobs.

- The list is matched only on the lines just before a job's first error: a 5xx or a timeout is an outage; an npm registry 404 for a tarball is retried but not called an outage, as it can be a real mistake.
- `release` runs are never re-run for this.
- The tick is answered only for a person with write access, on the comment the workflow token wrote, and allows attempts up to four.

## Alternatives considered

- A comment that asks the author to re-run the workflows: most would only press the button the workflow can press itself, and a bot author cannot act on it.
- A button in the comment: GitHub comments cannot hold one.
- A `/rerun` reply, for people without write access: left as a possible follow-up.

## Consequences

An outage costs at most one tick. A new workflow runs on `issue_comment`, with the default branch's permissions and the App token's `actions: write`; its guards are the condition of the job and the checks in `ci-outage.sh`, tested with bats. An error the list does not know is treated as a real failure. A real mistake that looks like an outage costs one extra run.

## Evidence

[#945](https://github.com/pantheon-org/pantheon-scaffold/issues/945), `.github/scripts/ci-outage.sh`, `.github/workflows/repo-retry-runnerless.yml`, `.github/workflows/repo-rerun-checkbox.yml`, [docs/ci-outage-retry.md](../ci-outage-retry.md).
