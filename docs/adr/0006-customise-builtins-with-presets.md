# ADR-0006: Customise Builtins with Presets

- **Status:** Accepted
- **Date:** 2026-11-11
- **Provenance:** Inferred on 2026-12-06 from [presets-design.md](../presets-design.md), which is the full design record, run against pkl 0.32.2. The owner answered open question 4 on 2026-11-11.
- **Legacy refs:** D1 to D8 of the Presets design

## Context

The refocus ([ADR-0002](0002-define-pantheon-ci-cd-as-pkl-builtins.md)) put Presets in scope: a repository must add to or override a Builtin without forking the package. Plain pkl has traps: spreading a mapping and then assigning the same key is an error, and amending a name that does not exist silently creates a new, empty one.

## Decision

A Preset is a `.pkl` module in a fixed `presets/` directory that takes a Builtin's value and returns a changed one. `scaffold.pkl` imports and applies Presets in the order it lists them; the last change to a field wins. The package offers helpers that throw when the target is missing (`amendWorkflow`, `amendJob`, `amendFile`, `amendStep`, `insertStepsBefore`). The runner hashes the listed Presets into the manifest, `check` lists them in order and warns about an unlisted file, and the contract carries an optional `presets` list. `upgrade` moves the package imports inside Presets with the config and evaluates the result before it writes.

## Alternatives considered

- **Presets anywhere the config imports.** Rejected by the owner: the runner would have to follow imports.
- **A conflict between two Presets as an error.** Rejected: pkl cannot detect it without a helper tracking who set a field, and the case is rare. Revisit if a real repository hits it.
- **The runner parsing Preset files.** Rejected: only pkl evaluates pkl.
- **A new pkl construct.** Not needed.

## Consequences

- Precedence is order of application, and a silent last-wins is a deliberate trade-off.
- A Preset made by `migrate --as-presets` is a fork that no longer follows the Builtin ([ADR-0017](0017-adopt-existing-repositories-with-migrate.md)).
- This repository applies its own Presets from `presets/`.

## Evidence

- [presets-design.md](../presets-design.md), [presets.md](../presets.md), [runner-upgrade.md](../runner-upgrade.md)
- #91 to #98
