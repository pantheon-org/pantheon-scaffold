# ADR-0037: Cancel the run from a watcher job when a job fails

- **Status:** Proposed
- **Date:** 2026-12-15
- **Provenance:** Proposed in the change that adds this file, for [issue #413](https://github.com/pantheon-org/pantheon-scaffold/issues/413), which the owner asked to have addressed. The issue named the choice of mechanism as its only open question; the owner has not chosen yet.

## Context

GitHub Actions has no workflow-level `fail-fast`: `strategy.fail-fast` stops only the sibling legs of one matrix job. The jobs of a run that have no `needs` between them all run to the end after one has failed, so a red push or pull request burns runner minutes on jobs whose outcome cannot change the verdict, and the author waits longer for the red status. `ci.yml` runs twelve jobs, most of them side by side, and the package's merged `analysis` and `testing` workflows and its `mise-ci` workflow (one job per task) have the same shape. Cancelling a run needs a token with `actions: write`, and GitHub grants permissions per job, not per step.

## Decision

Each job that another job of the same workflow can still be running beside when it fails gets a watcher job, `<job>-cancel-run`. The watcher needs only that job, runs only on `failure()`, holds `actions: write` and nothing else, checks out nothing, and runs `gh run cancel` on its own run. A job has something running beside it unless every other job is one it waits for (it has already finished) or one that waits for it (it is skipped when the job fails), so a workflow of one job or of a chain renders no watcher.

The package renders the watchers in every workflow of `workflows` when `options.cancelOnFailure` is true, the default; a workflow opts out alone with `cancelOnFailure = false`, and the `secrets` Builtin does, because betterleaks and kingfisher are two reports and kingfisher's live check matters most on the push where betterleaks found something. This repository's hand-written `ci.yml` carries the same watchers by hand, and its two matrix jobs fail fast. `release.yml` is left as it is: its jobs are a chain apart from `build` and `package`, and its build matrix keeps `fail-fast: false` on purpose so that a failure on one target does not hide the others (`release_workflow.rs`).

## Alternatives considered

- **A final step in every job, guarded by `if: failure()`.** It reacts as fast and adds no job, but the step would need `actions: write` on every job, including the ones that build and test code. A token that can cancel, re-run and dispatch workflows next to third-party build scripts is the widening the issue asked to avoid.
- **One monitor job that needs every job.** A job starts only when everything it needs has finished, so it would see the failure only once the run was over.
- **Serialising the jobs with `needs`.** Already refused in the issue: it trades parallelism for early failure and makes a green run slower.

## Consequences

- A failing job stops the rest of its run within seconds of failing, and the watcher that did it shows which job it was. The run's failed job keeps its `failure` conclusion; the jobs it stopped show as cancelled.
- Every watched workflow lists one skipped watcher per job on a green run. That is noise in the checks list; a watcher is never a required check.
- A pull request from a fork gets a read-only token, so the cancel is refused there: the watcher warns and the run goes on as before.
- A job with `if: always()` is not stopped by a cancel, by GitHub's design.
- The watchers of a matrix job start only once every leg has finished, so a matrix that should stop early also needs `fail-fast: true`.
- A consumer whose workflows have jobs side by side (the merged `analysis` and `testing` recipes, `mise-ci` with two tasks or more, or workflows of their own in `workflows`) gains the watchers on its next `upgrade`; `check` keeps them, and `cancelOnFailure = false` turns them off.
- Guarded by `crates/scaffold-package-tests/tests/cancel_on_failure.rs`, which also checks that every job of `ci.yml` has its watcher in the rendered shape.

## Evidence

- [Issue #413](https://github.com/pantheon-org/pantheon-scaffold/issues/413)
- [`pkl/Workflows.pkl`](../../pkl/Workflows.pkl) (`cancelOnFailure`, `watchers`) and [`pkl/Config.pkl`](../../pkl/Config.pkl) (`options.cancelOnFailure`)
- [`crates/scaffold-package-tests/tests/cancel_on_failure.rs`](../../crates/scaffold-package-tests/tests/cancel_on_failure.rs)
- [workflow-layer.md](../workflow-layer.md#cancelling-the-run-when-a-job-fails)
