# ADR-0098: Approve a flagged pull request from a code owner's comment

- **Status:** Accepted
- **Date:** 2026-12-29
- **Provenance:** Decided in the change that adds this file. thoroc asked in the project thread for a `/approve` comment limited to the code owner, offered to consumers as a Builtin option (#1083). The refusals of App comments and late heads were added in the change.

## Context

A flagged pull request is approved with the `agent-policy-approved` label (ADR-0077). The GitHub mobile app makes adding a label awkward. Agent sessions write comments under the owner's own account, through a GitHub App, so the login of a commenter does not show that a person wrote the comment.

## Decision

With `options.agentPolicyCommand`, a `/approve` comment from a login on the `*` line of `CODEOWNERS` adds the approval label with the release App's token, unless the comment was posted through a GitHub App or the head arrived after it. The option is off by default.

## Alternatives considered

- Trusting the login alone: an agent's comment made with the owner's app token would pass.

## Consequences

The owner approves from a phone. A program holding a person's own token can still approve, as it can already add the label. A team in `CODEOWNERS` is not expanded. Guarded by `agent-policy-approve.bats` and `agent_policy.rs`.

## Evidence

Issue #1083, [the script](../../pkl/Builtins/agent-policy/assets/agent-policy-approve.sh), [its tests](../../pkl/Builtins/agent-policy/tests/agent-policy-approve.bats), [workflow-layer.md](../workflow-layer.md#the-agent-policy-builtin).
