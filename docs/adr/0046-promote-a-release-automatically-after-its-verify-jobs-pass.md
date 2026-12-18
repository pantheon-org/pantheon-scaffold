# ADR-0046: Promote a release automatically after its verify jobs pass

- **Status:** Proposed
- **Date:** 2026-12-18
- **Provenance:** Asked for by thoroc on 2026-12-18 in the thread for [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533) ("do we not have an issue to address the fact this is not automated?", then "yes please" to [#528](https://github.com/pantheon-org/pantheon-scaffold/issues/528)). The design is the recommendation of the session that wrote it; the owner has not yet accepted it.

## Context

A merged release pull request ends with a pre-release that stays one until somebody dispatches `promote.yml` (decision 46, "a separate step"). v0.6.0 was merged on the assumption that it promoted itself, and v0.6.1 waited on the same hand step. The guards that make promotion safe already run twice inside `promote.yml`, and one of them refuses unless the release run's `verify-release` job succeeded. The only thing the manual step adds is a person pressing a button.

## Decision

`promote.yml` also starts when the `release` workflow has completed (`workflow_run`), for a run of a tag push only. The tag is the run's `head_branch`. The run is not a dry run. Every guard, the `promote` environment and the post-edit checks are unchanged, so a verify job that failed, a missing job, a known-bad version or an asset that does not match leaves the release a pre-release and the failed job's log names the reason. The manual dispatch, with its dry run, stays for a retry.

`release-bump.yml` is triggered by the same event and the two do not depend on each other: a failed promotion does not stop the bump, and the reverse.

## Alternatives considered

- **A job at the end of `release.yml`.** It would run in the same run as the verify jobs but inside the workflow that also holds the publish permissions, and the promote tool needs its own build job with no token. A separate workflow keeps the permissions apart.
- **Keep it manual and add a reminder.** The reminder is what failed twice.
- **Add a required reviewer to the `promote` environment.** Decision 91 left it without rules while there is one contributor; with automatic promotion a reviewer would have to approve every release anyway, which is the manual step again.

## Consequences

Merging the release pull request is now the whole go: a release that verifies becomes the stable `latest` without a further decision. The accepted risk of decision 91 grows by one step, because nobody presses the button any more; the guards are what stand between a bad build and `latest`, and `known-bad.json` still blocks a version. A run of the workflow for a release that failed to verify ends red, which is the notice. The owner can still stop a release before it publishes by not merging the release pull request, and can mark a version known bad before verify finishes.

## Evidence

[#528](https://github.com/pantheon-org/pantheon-scaffold/issues/528); [release-process.md](../release-process.md#promoting-a-release); `.github/workflows/promote.yml`; `.github/workflows/release-bump.yml`; `crates/scaffold-package-tests/tests/promote_workflow.rs`.
