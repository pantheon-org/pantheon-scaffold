# ADR-0088: Extend a rendered action with Presets and inputs only

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** Decided in the change that adds this file. The repository owner chose "Presets and inputs only" on 26-12-2026, in the project chat, for [#915](https://github.com/pantheon-org/pantheon-scaffold/issues/915).

## Context

[ADR-0085](0085-render-a-jobs-steps-as-a-local-action-after-presets-apply.md) renders a job's steps as a local composite action, and the owner wants such actions to be extensible and, later, published for other repositories to call ([#909](https://github.com/pantheon-org/pantheon-scaffold/issues/909)). A caller of a composite action sees its inputs and outputs, not its steps. A repository that renders the action has its own way to change a step, a Preset.

## Decision

A rendered action is extended in two ways and no others. The repository that renders it changes its steps with a Preset (`amendStep`, `insertStepsBefore`), which applies before the action is split out. A caller sets the action's inputs, and runs steps of its own before or after the call. The actions have no hook for a caller's steps.

## Alternatives considered

- **Hook steps:** a place inside the action where a caller's own steps run. The owner chose against it.

## Consequences

- Presets and inputs already cover the decision, so no Task is filed to implement it.
- No new option, and no change to the contract or the runner.
- A caller that does not render the action cannot add, remove or reorder a step inside it. It needs a new input or a new release of the action.
- The inputs and outputs are what a published action would promise its callers.

## Evidence

- [Local actions](../workflow-layer.md#local-actions)
- `pkl/Jobs.pkl`
- `pkl/Builtins/agnix/tests/agnix-local-action.feature`, the scenario with a Preset that amends a step
