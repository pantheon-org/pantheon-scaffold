# ADR-0014: Gate agent skills with the skill auditor, at grade B, in its eval layout

- **Status:** Accepted
- **Date:** 2026-12-04
- **Provenance:** Inferred on 2026-12-06 from [agent-skills.md](../agent-skills.md), [not-doing.md](../not-doing.md) and #213, #216.

## Context

Shared skills live under `.agents/skills/` ([ADR-0013](0013-keep-agent-rules-skills-and-agents-in-one-place.md)). Something has to say when one is good enough to merge.

## Decision

A skill is not ready to merge below grade **B**, 112 of 140 points over nine dimensions (D1 to D9), as scored by `pantheon-skill-auditor`. A skill is a folder with `SKILL.md`, `references/` read on demand, and `evals/` in the auditor's `scenario-NN` layout (`task.md`, `capability.txt`, `criteria.json`). The auditor is not pinned in `mise.toml`: install the release for the platform and verify its digest.

## Alternatives considered

- **Keep both the skill-creator eval layout and the auditor's.** Rejected on 2026-12-04: the auditor does not read the plugin layout, the same scenarios scored 17 of 20 on D9 in its form against 4 in the plugin layout, and two descriptions of one test drift. Reopen if the auditor learns the plugin layout.
- **A dedicated agent beside the `port-audit` skill.** Rejected the same day ([not-doing.md](../not-doing.md)).

## Consequences

- A B is the floor, not the goal; judgement still applies.
- Two skills exist: `pipeline-failures` and `port-audit`.

## Evidence

- [agent-skills.md](../agent-skills.md), [not-doing.md](../not-doing.md)
- #213, #215, #216
