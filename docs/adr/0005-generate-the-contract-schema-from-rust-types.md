# ADR-0005: Generate the contract schema from the Rust types and guard it against drift

- **Status:** Accepted
- **Date:** 2026-12-04
- **Provenance:** Inferred on 2026-12-06 from [contract-drift.md](../contract-drift.md) and the commit message of #221. The contract itself dates from 2026-11-07 (#3).
- **Legacy refs:** decision 44

## Context

The contract is the one JSON document the pkl package renders and the runner reads. Its schema was a second, hand-written copy of the Rust types. Drift is not always loud: `schemaVersion` catches a version mismatch but not a field that one copy renamed while another kept the old name, and the failure then waits for a released package and a released runner to meet.

## Decision

The `serde` types in `crates/scaffold-core/src/contract.rs` are the source of truth. `contract.schema.json` is generated from them with `schemars`, behind the `schema` Cargo feature, committed, and compiled into the runner. It is never edited by hand. `pkl/Config.pkl` is the producer and is checked against the schema.

Guards: `contract_drift` compares the committed schema with the types; `contract_schema` compares the package's render with the schema; the `contract-schema` hook step regenerates and stages the schema; the `Contract schema drift` workflow is a required check in `protect-main.json`.

## Alternatives considered

- **Keep the hand-written schema.** Replaced: it left the failure described above waiting for a release.

## Consequences

- Changing a contract type means running the generator and committing the file it writes ([validation.md](../../.agents/rules/validation.md)).
- `schemars` is not compiled into the released runner. The mutation job builds `scaffold-core` with the feature so the generator is covered.
- `RUNNER_ONLY` records the properties a local checkout cannot produce.
- A package that needs a newer runner says so with `requiresRunner`; templates raised `schemaVersion` to 2 ([ADR-0007](0007-render-builtin-templates-with-minijinja.md)).

## Evidence

- [contract-drift.md](../contract-drift.md), `crates/scaffold-core/src/contract.rs`, `crates/scaffold-core/examples/render-contract-schema.rs`
- #221
