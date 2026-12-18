# ADR-0051: Record the Builtin behind each file in the manifest

- **Status:** Proposed
- **Date:** 2026-12-18
- **Provenance:** Proposed in the change that adds this file. thoroc chose this design over closing [#571](https://github.com/pantheon-org/pantheon-scaffold/issues/571) with the option-derived list, in the project thread ([#586](https://github.com/pantheon-org/pantheon-scaffold/issues/586)); the owner has not accepted the ADR yet.

## Context

The adoption report lists the Builtins a repository loads (`builtins_present`), but many of them render nothing, because the option that switches them is off. [#571](https://github.com/pantheon-org/pantheon-scaffold/issues/571) asked for the list of Builtins that render a file, built from the manifest. The manifest recorded only a class and a hash per file, so the first fix derived the list from the options that switch each Builtin on, a second copy of the gates in `pkl/Builtins.pkl` that could drift from what a render writes.

## Decision

The package names the Builtin or Builtins that render each file, in a `builtins` list on the file's contract entry (`ContractFile.builtins`, `GenFile.builtins`, `Workflow.builtins`). `render` copies the list into the file's manifest entry. A file no Builtin owns (a Preset's file, one the repository adds) has none, and a file two Builtins share names both. The adoption report's `builtins_rendered` is read from the manifest: the Builtins that own at least one non-external file, less those the configuration left out.

`contract.schema.json` gains an optional field and `schemaVersion` stays 2. The manifest gains an optional field and `manifestVersion` stays 1: an older runner ignores the field, and a manifest without it still parses. `check` and `doctor` warn when a manifest entry lacks the Builtins the contract names, with `render` as the fix, and `check --strict` fails on it. The report leaves `builtins_rendered` out, rather than reporting an empty list, while the manifest has none.

## Alternatives considered

- **Keep the option list (`idleBuiltins`).** Nothing changes in the contract or the manifest, but the gates live in two places, and a Builtin whose option is on can still render nothing for another reason. It was the first fix and was replaced.
- **Bump `manifestVersion` to 2.** An older runner would refuse the manifest outright. The field is additive and an older runner ignores it, so a bump costs consumers more than it protects.
- **Attribute files by path in the telemetry script.** The script would need its own table of paths per Builtin, a third copy of the same knowledge.

## Consequences

- Which Builtin wrote a file is a fact of the render, so `doctor`, `check` and the adoption report can all use it.
- Every file a Builtin renders must be tagged in `pkl/Builtins.pkl` (`ownedBy`, `workflowOf`); a package test fails when a rendered file names no Builtin.
- The manifest is larger, and a consumer's manifest changes on its first `render` after upgrading. No file content changes.
- A consumer on the new package with an old manifest sees a warning until it renders; under `--strict` that fails `check`.

## Evidence

- [#586](https://github.com/pantheon-org/pantheon-scaffold/issues/586), [#571](https://github.com/pantheon-org/pantheon-scaffold/issues/571)
- [adoption.md](../adoption.md), [adopting.md](../adopting.md#upgrading)
- `crates/scaffold-core/src/attribution.rs`, `crates/scaffold-package-tests/tests/telemetry.rs`, `pkl/Builtins/telemetry/tests/send-adoption-report.bats`
