# ADR-0065: Let a Preset remove a built-in job with removeJob

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Decided by the owner on 2026-12-23 in [#774](https://github.com/pantheon-org/pantheon-scaffold/issues/774)
  (the issue body and its validation comment), choosing the helper over a `docs/not-doing.yaml` entry. The details below
  (where the required-check warning lives, when `needs` is checked, how a removed-then-added key is named, the header line)
  were decided by the owner the same day, after a three-lens review of the plan.

## Context

A consumer could take a built-in job out only by leaving its whole Builtin out with `options.without`, which also drops the
Builtin's config and script files. Once several Builtins share one domain workflow ([ADR-0048](0048-render-the-analysis-and-testing-recipes-by-default.md)),
a consumer who wants that workflow without one job, and the Builtin's files kept, had no way to say so. pkl amending cannot delete
a mapping key, so a Preset could not do it by hand either. A job can be the target of another job's `needs`, of a cancel-on-failure
watcher and of a required status check, so removing one can break all three.

## Decision

`Workflow.removeJob(jobKey)` removes one job from a rendered workflow. Its watcher goes with it, because watchers are derived from
the jobs. It fails, naming the jobs, when the workflow has no such job, when another job `needs` it at the time of the call, or
when it is the workflow's only job. The contract records the removed keys in an optional `removedJobs` field of the workflow's
file, `check` prints `removed    <job> in <file> by a Preset`, and the workflow's header gains `A Preset removed: <jobs>.`. A job
a Preset added and then removes is in no list; a built-in job a Preset removes and then adds back is recorded as replaced.
`doctor` and the `rulesets` script warn about a required status check that no job of any workflow produces, so a removed job that
was a required check is reported.

## Alternatives considered

- **Record in `docs/not-doing.yaml` that a job goes only with its Builtin.** Lost: the owner chose the helper in #774.
- **Domain names in `options.without`.** Ruled out by ADR-0048.
- **Check `needs` at render time, for every workflow.** Lost: it would be a new failure for any consumer's existing Presets,
  with its own consumer-impact work; `removeJob` checks at the call, and the docs say a later Preset is not checked.
- **Print `removed` and `added` for a key removed and then added back.** Lost: two lines would describe one replaced job.
- **Rebuild a merged workflow's header from the jobs left.** Lost: it changes how the recipes build their headers, and the
  removed job's Builtin notes still describe files that stay. One header line names the removed jobs instead.
- **Put the unproduced-check warning in the `rulesets` script only, or in `doctor` only.** Lost: the script runs after a merge,
  when a pull request is already waiting, and the docs present the two as a pair.

## Consequences

A Preset can trim a domain workflow without losing a Builtin's files. A repository whose Preset calls `removeJob` needs the runner
of the release that ships it, because an older runner refuses the unknown `removedJobs` field. A later Preset that adds a `needs`
on a removed job is not caught by the helper; GitHub rejects that workflow when it runs. The `rulesets` script's job parser, which
read only the first job of each workflow, was fixed for the new warning, so its path-filter warning now sees every job too. A
required check reported by an App with no `integration_id` in the ruleset is warned about until the ruleset names the App.

## Evidence

- [docs/presets.md](../presets.md), the `removeJob` recipe and its messages.
- [docs/workflow-layer.md](../workflow-layer.md#the-rulesets-builtin) and [docs/doctor.md](../doctor.md), the unproduced-check warning.
- `pkl/Workflows.pkl` (`removeJob`, `removedJobs`), `crates/scaffold-core/src/presets.rs` (`removed_jobs`),
  `crates/scaffold-core/src/required_checks.rs` (`unproduced`), `pkl/Builtins/rulesets/assets/check-rulesets.sh`.
- `features/presets.feature`, the seven `removeJob` scenarios, and `pkl/Builtins/rulesets/tests/check-rulesets.bats`.
