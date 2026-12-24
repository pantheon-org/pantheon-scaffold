# ADR-0077: Judge pull requests from the default branch on workflow_run

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** thoroc chose on 2026-12-24, on a decision card in the project, to start the gate another way rather than allow `pull_request_target` or run the pull request's copy. Supersedes [ADR-0075](0075-gate-pull-requests-on-their-diff-from-the-base-branch.md).

## Context

The gate of ADR-0075 ran on `pull_request_target`, which GitHub blocks on public repositories by default. Every run ended `startup_failure`, so the check never reported ([#864](https://github.com/pantheon-org/pantheon-scaffold/issues/864)).

## Decision

A `pull_request` workflow, `agent-policy-trigger.yml`, does nothing but start. `agent-policy.yml` follows it on `workflow_run`, so it is read from the default branch, checks that branch out, and posts the verdict as the `Agent Policy` commit status on the pull request's head. It takes nothing from the event but the head: the approval label stays only when it was added after GitHub first saw that head, or when the pull request changes what it changed when the label was last accepted, which the status description records.

What the policy flags, which pull requests are checked and the label are as ADR-0075 decided.

## Alternatives considered

- Allow `pull_request_target` with an Actions event policy: each public consumer would have to loosen a default that exists because those runs have write access on fork pull requests.
- Run the gate on `pull_request`: a pull request could rewrite the gate that judges it.

## Consequences

The verdict is a commit status, not a job, so anything that reads job names does not see it. The checks notice ([ADR-0070](0070-sum-up-every-check-in-one-comment-from-a-workflow-run-workflow.md)) therefore reads the status itself, follows the gate, and takes the commit from the gate's `run-name`. The policy and scripts are the default branch's, also for a pull request into another branch. A pull request that changes the trigger so that it does not run gets no status, which holds it where the status is required. Anyone who can push a workflow can post a status with the same name from it, so the gate informs a reviewer and is no barrier against a writer. Nothing runs until both workflows are on the default branch.

## Evidence

- [#864](https://github.com/pantheon-org/pantheon-scaffold/issues/864)
- [`pkl/Builtins/agent-policy/`](../../pkl/Builtins/agent-policy/Builtin.pkl) and its bats tests
- [workflow-layer.md](../workflow-layer.md#the-agent-policy-builtin)
