# ADR-0053: Re-run a cancelled bump check once, with the workflow token

- **Status:** Accepted
- **Date:** 2026-12-19
- **Provenance:** Decided by the owner in the change that adds this file, when approving issue [#602](https://github.com/pantheon-org/pantheon-scaffold/issues/602) and its proposed change.

## Context

`release-bump.sh` opens the version bump pull request after a release and merges it once its checks pass. It stopped at the first check in the `fail` or `cancel` bucket. On the 0.7.0 bump pull request (#598) the `Docs drift` job hit its `timeout-minutes` inside `actions/checkout`; GitHub reports a job that times out as `cancelled`. The bump stayed open, and `main` kept the published version, until a person re-ran the job (it passed in 7 seconds) and merged by hand. Re-running a run's failed jobs needs `actions: write`, which neither token of the `bump` job had.

## Decision

When a check of the bump pull request is cancelled, the script waits until no check is pending. If nothing has failed by then, it runs `gh run rerun <run> --failed` once for each GitHub Actions run behind a cancelled check, and goes on waiting within the same budget. The re-run uses the workflow's own `GITHUB_TOKEN`, passed to the script as `RERUN_TOKEN`, with `actions: write` added to the `bump` job. The App token keeps its two permissions, `contents` and `pull-requests`.

A failed check, a check cancelled again after its run was re-run, a cancelled check that is not an Actions job, or a re-run the API refuses still leaves the pull request open for a person.

## Alternatives considered

- **The App token, with `permission-actions: write` on the mint.** A run re-run by the App would trigger `workflow_run` workflows when it finishes, but release-bump polls the checks and needs no such trigger. It would fail the token request in every consumer whose App was installed without Actions write, so `upgrade` would break their release bump.
- **A longer `timeout-minutes` on `Docs drift`, or a timeout on its checkout step.** A longer limit only waits longer on a hang. A step timeout turns the hang into a `failure`, which is not safe to retry, and it fixes one job when the same cause can hit any job.

## Consequences

- A release whose bump pull request loses a job to a hung step or a lost runner ends with the bump merged and no person involved.
- The `bump` job's workflow token can re-run, cancel and delete runs of the repository for the life of the job. The job runs from `main` and executes nothing from a pull request, so that power stays with code already merged.
- A re-run that `GITHUB_TOKEN` starts does not trigger other `workflow_run` workflows when it finishes, so `retry-runnerless.yml` does not look at the re-run's result.
- Whether `GITHUB_TOKEN` may re-run a `pull_request` run that the App's pull request started was inferred from GitHub's documentation, not seen on a release. The first release after this change is the live check; a refusal leaves the pull request open with the API's reason, as before.
- The bats tests in `pkl/Builtins/release-bump/tests/release-bump.bats` cover the re-run, the second cancel, a failure beside a cancel, a non-Actions check, a refused re-run and a missing token. The Rust test `crates/scaffold-package-tests/tests/release_bump.rs` checks the job's permissions and the token passed to the script.

## Evidence

- Issue [#602](https://github.com/pantheon-org/pantheon-scaffold/issues/602), with the #598 timings.
- [pkl/Builtins/release-bump/assets/release-bump.sh.j2](../../pkl/Builtins/release-bump/assets/release-bump.sh.j2) and [pkl/Builtins/release-bump/Builtin.pkl](../../pkl/Builtins/release-bump/Builtin.pkl).
- [docs/release-process.md](../release-process.md), the 0.7.0 row, which records the finding.
