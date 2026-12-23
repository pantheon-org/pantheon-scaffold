# ADR-0048: Render the analysis and testing recipes by default

- **Status:** Accepted
- **Date:** 2026-12-18
- **Provenance:** Recommended in the change that addresses spike [#569](https://github.com/pantheon-org/pantheon-scaffold/issues/569). thoroc chose, in the thread for that issue on 2026-12-18, one workflow file per domain with each job still switchable, Presets that add jobs and change a built-in job's fields, and an automatic move of existing consumers on `upgrade`. Accepted by thoroc on 2026-12-23 in the project thread that reviewed Feature [#769](https://github.com/pantheon-org/pantheon-scaffold/issues/769), recorded by issue [#783](https://github.com/pantheon-org/pantheon-scaffold/issues/783).

## Context

`options.workflowLayout` already renders one workflow with one job per tool for two recipes, `analysis` (zizmor, agnix, aislop, plumber) and `testing` (rust-ci, inline-scripts, scaffold-check). The default is `separate`, so none of the four consumers with a `scaffold.pkl` uses it and each renders eight files for those two domains. `ctxharness` (`agent-docs.yml`) has the same triggers as the recipes and belongs to no recipe. The measurements are in [workflow-domains-evaluation.md](../workflow-domains-evaluation.md).

## Decision

The `analysis` and `testing` recipes are rendered by default. `workflowLayout { ["analysis"] = "separate" }` (or `"testing"`) is the way back.

- `ctxharness` joins `analysis`, under its job id `ctxharness` and its current job name.
- Job ids, job names and `options.without` names do not change, so a required status check keeps its name. `without` keeps taking builtin names, not domain names.
- `upgrade` moves an existing consumer: it renders the recipe files and deletes the separate files it rendered before. A separate file edited by hand is kept, and `upgrade` and `check` warn that its tool now runs twice.
- A Preset that amends a workflow key a recipe moved fails with a message that names the merged workflow and the job to amend. Presets keep adding jobs and amending job fields (`amendJob`, `amendStep`, `insertStepsBefore`); replacing a whole job is a separate Feature ([#576](https://github.com/pantheon-org/pantheon-scaffold/issues/576)).
- The release is breaking: the title carries `!`, and `docs/adopting.md` Upgrading gets an entry.

## Alternatives considered

- **Keep `separate` as the default and tell consumers about `workflowLayout`.** Rejected: no consumer has set it, and the eight files stay.
- **Pin existing consumers to `separate` on upgrade and give new ones `merged`**, as pull request [#538](https://github.com/pantheon-org/pantheon-scaffold/pull/538) does for `releaseAutomerge`. Rejected by the owner for this change in favour of moving existing consumers; the pin stays available as the `separate` layout.
- **Domain names in `options.without`.** Rejected: it renames nothing a consumer can see and would need a migration of every `without` list.
- **New recipes for repository hygiene, release or pull-request checks now.** Rejected for this change: `no-cache-files` alone gains nothing from a file, the release workflows cannot share triggers, and `conventional-commits` and `pr-issue` differ in `pull_request` types. Each can be added later by the same mechanism.

## Consequences

- A repository with the default options goes from eight files to two, and a push to main in `analysis` is no longer cancelled by a newer run (as documented for the recipe).
- Every consumer moves on its next `upgrade`; a Preset that amends a moved key stops evaluating until it is changed. The frozen baseline changes for every configuration that has these builtins and is refreshed in the same commit.
- Enforcement is `check` failing on a stale separate file; the warning and the migration path are in the change that carries this out, issue [#579](https://github.com/pantheon-org/pantheon-scaffold/issues/579), per [consumer-impact.md](../../.agents/rules/consumer-impact.md).
- It interacts with [ADR-0047](0047-gate-required-checks-at-the-job-level-on-changed-paths.md), which gates the recipe jobs on changed paths; the two should land together or in that order.

## Evidence

- [workflow-domains-evaluation.md](../workflow-domains-evaluation.md)
- `pkl/Builtins/Recipes.pkl`, `pkl/Config.pkl` (`workflowLayout`), [workflow-layer.md](../workflow-layer.md#merged-workflows-recipes), [presets.md](../presets.md)
