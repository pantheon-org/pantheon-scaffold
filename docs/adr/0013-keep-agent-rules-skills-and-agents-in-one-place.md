# ADR-0013: Keep agent rules, skills and agent definitions in one place under `.agents/`

- **Status:** Accepted
- **Date:** 2026-12-03
- **Provenance:** Inferred on 2026-12-06 from [`.agents/rules/agent-artifacts.md`](../../.agents/rules/agent-artifacts.md), [`.agents/README.md`](../../.agents/README.md) and #193.

## Context

Claude Code and OpenCode each look for instructions in their own paths. Two copies of a rule would drift.

## Decision

Every rule, skill and agent definition is stored once under `.agents/` (`rules/`, `skills/`, `agents/`). `AGENTS.md` at the root is the common instruction file and links every rule. `CLAUDE.md` imports it. `.claude/rules`, `.claude/skills`, `.claude/agents` and `.opencode/agents` are symlinks into `.agents/`. `opencode.jsonc` loads `AGENTS.md` by discovery and `.agents/rules/*.md` and `.agents/skills` through its config. A tool-specific folder never holds a second copy.

## Alternatives considered

- **A copy per tool.** Rejected: a second version will drift.

## Consequences

- `crates/scaffold-package-tests/tests/agent_artifacts.rs` fails when a rule is not linked from `AGENTS.md`, when `AGENTS.md` is a symlink, or when a tool directory is not a symlink to its target. A new rule must be linked in `AGENTS.md`.
- A rule, skill or agent and every pointer to it change in one commit ([commits.md](../../.agents/rules/commits.md)).

## Evidence

- [agent-artifacts.md](../../.agents/rules/agent-artifacts.md), [`.agents/README.md`](../../.agents/README.md)
- #193, #219
