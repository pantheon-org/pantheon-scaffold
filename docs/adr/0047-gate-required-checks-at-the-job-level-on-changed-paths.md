# ADR-0047: Gate required checks at the job level on changed paths

- **Status:** Accepted
- **Date:** 2026-12-17
- **Provenance:** Recommended in the change that addresses issue [#206](https://github.com/pantheon-org/pantheon-scaffold/issues/206). Accepted by thoroc on 2026-12-23 in the project thread that reviewed Feature [#769](https://github.com/pantheon-org/pantheon-scaffold/issues/769), recorded by issue [#783](https://github.com/pantheon-org/pantheon-scaffold/issues/783).

## Context

A pull request that changes a page of documentation built the release binary, ran the feature suite, re-rendered the
baseline and ran the skill audit, though none of those can be affected by a Markdown change. The same was true for the
workflows the package renders for consumers. A workflow-level `on.pull_request.paths` filter cannot be put on a workflow
that produces a required status check: GitHub creates no check run for a skipped workflow, so the required check never
reports and the pull request waits forever. A job skipped by a job-level `if:` still reports `skipped` and does not block.

## Decision

Every rendered workflow either carries a changed-path policy or says in its header why it runs on every change.

- Required-by-default checks (`rust-ci`, `cargo-deny`, `zizmor`, `agnix`, `aislop`, `plumber`, `scaffold-check`,
  `inline-scripts`) keep their pull-request trigger, run the shared `.github/scripts/changed-paths.sh` classifier in a
  `changes` job, and gate each job at the job level with `needs: changes` and an `if:` over its categories. A merged
  recipe (`analysis`, `testing`) gates its jobs on the union of the present jobs' categories; `options.without` narrows
  the union.
- Workflows that are not meant to be required (`commit-types`, `audit-skill`, `dist-check`, `sync-labels`) use a
  workflow-level `paths` filter. Workflows that must see every change (`conventional-commits`, `pr-issue`,
  `no-cache-files`, `actions-lock`, `agent-docs`, `secret-scan`, `pr-agent`, `mise-ci`, `pages`) explain that in their
  header.
- `options.alwaysRun` names workflow keys whose policy is turned off, so a repository can trust a gate to run on every
  change even if it does not trust the classifier.
- The classifier writes the categories `docs`, `code`, `rust`, `pkl`, `workflows`, `skills`, `deps`, `release` and
  `scripts`; a documentation-only diff sets `docs` and leaves the rest false, and a change to the pipeline itself
  turns every category on. This repository's `ci.yml` gates the same way with its own repository-specific outputs.
- The package test `crates/scaffold-package-tests/tests/workflow_path_policy.rs` enforces the policy and that no
  required workflow uses `on.pull_request.paths`. `check-rulesets.sh` and `doctor` warn about any required context in
  `.github/rulesets/*.json` whose workflow is path-filtered, naming the workflow file and `options.alwaysRun`.

## Alternatives considered

- **Keep the required workflows unfiltered and filter only the non-required ones.** Rejected because it leaves the expensive
  required checks running on every documentation change.
- **Shrink the required set to checks that always run and filter the rest.** Rejected because it gives up the gates the
  repository relies on; the issue chose to keep the required set and move the filtering to the job level.
- **Use workflow-level `paths` filters on every workflow.** Rejected because a required check whose workflow is skipped
  never reports and blocks every pull request outside the paths.
- **One classifier per workflow written inline.** Rejected in favour of one shared script and one shared category list
  rendered by the package.

## Consequences

- Documentation-only pull requests run the title check and the documentation checks, and skip compiles, scans and renders.
- Required checks still report on every pull request, as `skipped` when the changed paths cannot affect them.
- A consumer's required check whose workflow is path-filtered is warned about by `check-rulesets.sh` and `doctor`, with
  the `options.alwaysRun` line that fixes it. The package's own rendered workflows meet the rule by construction.
- A change to a workflow or script under `.github` turns every category on, so the pipeline proves itself at the cost of
  one full run on pipeline changes.
- The rendered workflows and `contract.schema.json` change; the release carries a breaking-change marker and the
  Upgrading note in `docs/adopting.md`.

## Evidence

- Issue [#206](https://github.com/pantheon-org/pantheon-scaffold/issues/206).
- [`pkl/PathPolicy.pkl`](../../pkl/PathPolicy.pkl), [`pkl/Builtins/changed-paths.sh`](../../pkl/Builtins/changed-paths.sh)
  and [`pkl/Workflows.pkl`](../../pkl/Workflows.pkl).
- [`crates/scaffold-package-tests/tests/workflow_path_policy.rs`](../../crates/scaffold-package-tests/tests/workflow_path_policy.rs),
  [`tests/shell/changed-paths.bats`](../../tests/shell/changed-paths.bats) and
  [`features/path-policy.feature`](../../features/path-policy.feature).
- [`crates/scaffold-core/src/required_checks.rs`](../../crates/scaffold-core/src/required_checks.rs),
  [`pkl/Builtins/rulesets/assets/check-rulesets.sh`](../../pkl/Builtins/rulesets/assets/check-rulesets.sh) and
  [`docs/workflow-layer.md`](../workflow-layer.md#changed-path-policy).
