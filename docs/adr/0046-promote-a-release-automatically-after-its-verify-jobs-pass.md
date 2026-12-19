# ADR-0046: Promote a release automatically after its verify jobs pass

- **Status:** Accepted
- **Date:** 2026-12-18
- **Provenance:** Asked for by thoroc on 2026-12-18 in the thread for [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533) ("do we not have an issue to address the fact this is not automated?", then "yes please" to [#528](https://github.com/pantheon-org/pantheon-scaffold/issues/528)). The design is the recommendation of the session that wrote it. Accepted by thoroc on 2026-12-18 in the thread for #528, with the answer to its gate question (Decision, last paragraph) and the wider accepted risk of decision 91 named under Consequences.

## Context

A merged release pull request ends with a pre-release that stays one until somebody dispatches `promote.yml` ([ADR-0009](0009-release-as-a-pre-release-and-promote-separately.md), decision 46, "a separate step"). v0.6.0 was merged on the assumption that it promoted itself, and v0.6.1 waited on the same hand step. The guards that make promotion safe already run twice inside `promote.yml`, and one of them refuses unless the release run's `verify-release` job succeeded. The only thing the manual step adds is a person pressing a button. This decision supersedes the "run by hand" part of ADR-0009; its pre-release gate, its guards and its rule that a version is never re-published stand.

## Decision

`promote.yml` also starts when the `release` workflow has completed (`workflow_run`), for a run of a tag push only. The tag is the run's `head_branch`. The run is not a dry run. Every guard, the `promote` environment and the post-edit checks are unchanged, so a verify job that failed, a missing job, a known-bad version or an asset that does not match leaves the release a pre-release and the failed job's log names the reason. The manual dispatch, with its dry run, stays for a retry. A `release` run started by hand (a dry run on the release branch) promotes nothing: the first job of `promote.yml` runs only for a tag push.

`release-bump.yml` is triggered by the same event and the two do not depend on each other: a failed promotion does not stop the bump, and the reverse.

Once a second contributor exists, the `promote` environment keeps its gate: the steps under "Before onboarding a contributor" in [release-process.md](../release-process.md#before-onboarding-a-contributor) add a required reviewer, and the automatic run then waits for that person's approval before it edits the release. The independent check replaces the button; it does not bring it back.

## Alternatives considered

- **A job at the end of `release.yml`.** It would run in the same run as the verify jobs but inside the workflow that also holds the publish permissions, and the promote tool needs its own build job with no token. A separate workflow keeps the permissions apart.
- **Keep it manual and add a reminder.** The reminder is what failed twice.
- **Add a required reviewer to the `promote` environment now.** Deferred while the repository has one contributor: decision 91 left the environment without rules, and with one contributor the reviewer would be the owner approving every release, which is the manual step again. With a second contributor the reviewer is an independent check, and it is added (Decision, last paragraph).

## Consequences

While the repository has one contributor, merging the release pull request is the whole go: a release that verifies becomes the stable `latest` without a further decision. Once a reviewer is added, the release stays a pre-release until that person approves the waiting run. The accepted risk of decision 91 grows by one step, because nobody presses the button any more; the guards are what stand between a bad build and `latest`, and `known-bad.json` still blocks a version. A run of the workflow for a release that failed to verify ends red, which is the notice. The owner can still stop a release before it publishes by not merging the release pull request (while the repository variable `RELEASE_AUTOMERGE_SCHEDULE` is `true`, the Monday schedule merges it, so unset the variable first), and can mark a version known bad before verify finishes.

## Evidence

[#528](https://github.com/pantheon-org/pantheon-scaffold/issues/528); [release-process.md](../release-process.md#promoting-a-release); `.github/workflows/promote.yml`; `.github/workflows/release-bump.yml`; `crates/scaffold-package-tests/tests/promote_workflow.rs`.
