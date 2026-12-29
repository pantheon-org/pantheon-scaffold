# ADR-0099: Close bot failure issues by sweeping from the default branch

- **Status:** Accepted
- **Date:** 2026-12-29
- **Provenance:** thoroc asked for #951 to be fixed, in the project on 2026-12-29. The design was chosen in the change that adds this file.

## Context

[ADR-0066](0066-file-a-red-bot-pull-request-as-a-bug-issue.md) closes a bot pull request's failure issue on `pull_request_target` `closed`. GitHub refuses that trigger on public repositories, so every such run ended `startup_failure` with no jobs and the issue stayed open ([#951](https://github.com/pantheon-org/pantheon-scaffold/issues/951)). [ADR-0077](0077-judge-pull-requests-from-the-default-branch-on-workflow-run.md) had already moved the Agent Policy check off the same trigger.

## Decision

The close job of `repo-bot-pr-failures.yml` sweeps every open failure issue and closes those whose pull request is closed. It starts on `workflow_run` of `pr-bot-closed-trigger.yml`, a `pull_request` `closed` workflow with no token scopes, and once a day on a schedule.

## Alternatives considered

- **Allow `pull_request_target` with an Actions event policy.** It loosens a default that exists because those runs hold a write token.
- **Run the close job in a `pull_request` `closed` workflow.** The workflow file then comes from the pull request, not from the default branch.
- **Pass the pull request number from the trigger to the close job.** The number would come from a run the pull request controls, and a close that starts no run would still be missed.
- **A schedule alone.** An issue would stay open for up to a day after every close.

## Consequences

- A closed bot pull request's issue closes within minutes, and within a day when GitHub starts no run for the close.
- The close job reads nothing from the event, so a changed trigger file can only start an extra sweep or none.
- The sweep makes one API read for each pull request that has an open failure issue.
- `tests/shell/bot-pr-failures-workflow.bats` fails on a `pull_request_target` trigger in either workflow.

## Evidence

- [docs/bot-pr-failures.md](../bot-pr-failures.md)
- `.github/workflows/repo-bot-pr-failures.yml`, `.github/workflows/pr-bot-closed-trigger.yml`, `.github/scripts/bot-pr-failure-issue.sh`
- #951, #864, #717
