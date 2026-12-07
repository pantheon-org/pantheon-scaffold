# ADR-0001: Record architecture decisions as ADRs

- **Status:** Accepted
- **Date:** 2026-12-06
- **Provenance:** Requested by the owner on 2026-12-06 ("infer ADRs for what has already been built" and "have instructions to create new ADR when a decision is made").

## Context

The repository had no ADRs, but it had decisions everywhere: design records ([presets-design.md](../presets-design.md), [templates-design.md](../templates-design.md), [migrate-accept-builtins-design.md](../migrate-accept-builtins-design.md)), a dated refocus page, an evaluation ([git-cliff-evaluation.md](../git-cliff-evaluation.md)), a port plan, and [not-doing.md](../not-doing.md) for decisions not taken. Docs cite numbered decisions ("decision 44", "decision 74", "decision 91") that come from planning documents which are not in the repository. Nothing answered "why is it built this way" from one place.

## Decision

Architecture decisions are recorded as ADRs in `docs/adr/`: one file per decision, numbered, from [template.md](template.md), listed in the [index](README.md). The process is the rule [`.agents/rules/adr.md`](../../.agents/rules/adr.md), which every agent loads. An ADR is the short, indexed statement of a decision; a design record stays where it is as the evidence and is linked, not copied. Decisions taken before this date were written down afterwards and are marked `Inferred`.

## Alternatives considered

- **Extend `not-doing.yaml`.** It holds decisions not taken, each with an event that would reopen it. A decision taken has no such event, so the schema does not fit.
- **Rely on the design records and git history.** This is the state that prompted the ADRs: the reasons exist but are spread over pages with different shapes.
- **A dated log of everything learned.** Rejected on 2026-12-04 (see [not-doing.md](../not-doing.md)) as unsearchable and duplicating git history. An ADR differs by being one file per decision, indexed, and written only for decisions.

## Consequences

- Each architectural change carries one more short file. The rule says when that is and is not worth it.
- A test, `crates/scaffold-package-tests/tests/adr.rs`, fails when an ADR is missing from the index or lacks a status and a date, as `agent_artifacts.rs` does for rules.
- Inferred ADRs record the reasons the sources give. Where a source gave none, the ADR says "None recorded." The owner is expected to correct any that read the reason wrongly.

## Evidence

- [`.agents/rules/adr.md`](../../.agents/rules/adr.md), [README.md](README.md), [template.md](template.md)
- [AGENTS.md](../../AGENTS.md), which links the rule
