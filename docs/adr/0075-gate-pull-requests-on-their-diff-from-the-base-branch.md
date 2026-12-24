# ADR-0075: Gate pull requests on their diff from the base branch

- **Status:** Superseded by [ADR-0077](0077-judge-pull-requests-from-the-default-branch-on-workflow-run.md)
- **Date:** 2026-12-24
- **Provenance:** Decided in the change that adds this file. thoroc asked for #506 to be built without waiting for a consumer, and chose on 2026-12-24 that the gate checks every pull request except a bot's. The other points were proposed to thoroc with that choice.

## Context

Every other gate the package renders looks at a pull request's shape or at rendered files, so a patch that adds a network call, an `unsafe` block, a hidden bidirectional character or a change to CI can pass them all (#506). Agents here push branches under many names, so a branch prefix does not tell an agent's pull request from a person's. A check read from the pull request's own tree can be weakened by the patch it judges.

## Decision

The opt-in `agent-policy` Builtin checks every pull request, except one an app opened and wrote every commit of, against a policy. It runs on `pull_request_target` from the base commit, reads the pull request's commits as data only, and fails a flagged diff until the pull request carries an approval label. A push that changes what the pull request changes removes the label.

## Alternatives considered

- Check only listed branch prefixes, such as `agent/*`: it misses most agent pull requests here, and a branch name is the author's choice.
- Report only: nothing would be held.
- A second tier of paths that no label clears, as in the upstream policy #506 cites: with one maintainer who also opens the pull requests, it would block their own changes to those paths.
- `pull_request`: GitHub reads the workflow from the pull request, which could then remove the check.

## Consequences

A pull request that touches a listed path waits for a label, which on this repository is often: 30 of 50 recent pull requests by people changed CI or agent files. The label does not prove that a person looked, because an agent acting with a person's token can add it. `pull_request_target` is flagged by zizmor and needs its ignore comment; the job must never check out or run the pull request's code. A cancelled run could leave a stale label, so the workflow has no concurrency group.

## Evidence

- [#506](https://github.com/pantheon-org/pantheon-scaffold/issues/506)
- [`pkl/Builtins/agent-policy/`](../../pkl/Builtins/agent-policy/Builtin.pkl) and its bats tests
- [`crates/scaffold-package-tests/tests/agent_policy.rs`](../../crates/scaffold-package-tests/tests/agent_policy.rs)
- [workflow-layer.md](../workflow-layer.md#the-agent-policy-builtin)
