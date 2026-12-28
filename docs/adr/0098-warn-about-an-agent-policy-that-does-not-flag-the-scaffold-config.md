# ADR-0098: Warn about an agent policy that does not flag the scaffold config

- **Status:** Accepted
- **Date:** 2026-12-28
- **Provenance:** Decided by the owner on 2026-12-28, in the plan accepted before the change that adds this file was written (#959)

## Context

The `agent-policy` Builtin seeds `.scaffold/agent-policy.conf`, which lists the files a person must look at when a pull request changes them. Up to 0.13 the seeded text listed `scaffold.pkl` and `.scaffold/*` but not `.scaffold.pkl`, a third place where the runner reads the config, so a pull request could change such a config without the `path` rule flagging it. The policy is a seed, and [ADR-0008](0008-classify-files-and-guard-writes-and-deletes.md) says a seed is written once and is then the repository's, so correcting the package does not reach a repository that already has the file.

## Decision

The seeded policy flags every place in `CONFIG_PATHS`. `check`, `doctor` and `render` compare the policy on disk with the config that is in the repository, and warn when no `path` line matches it, whichever of the three places it is in. The warning names the exact line to add. The runner never writes the policy. `check --strict` fails with exit 4 while the warning stands; `doctor` keeps its verdict, and `render`, also under `--strict`, and `upgrade` only print it. There is no option that silences it.

## Alternatives considered

- **Warn in `check` and `doctor` only, as the issue asked.** An upgrade ends with a render, which would say nothing at the moment a person can act on it.
- **Add the line to the file on `render`.** The file is the repository's to edit, and a write would undo a line someone took out.

## Consequences

- A consumer with `.scaffold.pkl` and an older policy adds one line by hand. It takes effect once it is on the base branch, because the gate reads the policy from there.
- A repository that leaves its config unflagged on purpose is warned on every run, and cannot use `check --strict`. The rendered CI job runs `check` without `--strict`.
- The runner matches patterns itself: `*`, `?`, `[...]` and `\`. A test compares it with bash. An extended glob such as `@(a|b)`, or a named class such as `[[:alpha:]]`, is not read, so a policy that covers the config only that way is warned about although the gate flags it.
- A repository without `options.agentPolicy`, or without the file, is told nothing.

## Evidence

- `crates/scaffold-core/src/agent_policy.rs`, `crates/scaffold-package-tests/tests/agent_policy.rs`
- `pkl/Builtins/agent-policy/tests/agent-policy.feature`
- [workflow-layer.md](../workflow-layer.md#the-agent-policy-builtin), [adopting.md](../adopting.md#upgrading)
