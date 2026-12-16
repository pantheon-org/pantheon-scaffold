# ADR-0024: Gate the release automerge on the release pull request's checks

- **Status:** Proposed
- **Date:** 2026-12-07
- **Provenance:** Decided in the change that adds this file. thoroc asked for issue #232 to be fixed in the project thread on 2026-12-07; the approach is the one the issue proposes, less the `--auto` merge (see Alternatives).

## Context

`release-automerge.sh` squash-merged the release-please pull request after skipping only `BEHIND`, `DIRTY` and `BLOCKED`. In this repository the ruleset requires checks, so GitHub reports a release pull request with pending required checks as `BLOCKED`. A consumer repository whose `main` has no required checks has no such gate: a release pull request with pending or red checks could be merged and tagged.

## Decision

The script gates the merge itself. It waits for the release pull request's checks to be reported (20 tries, 15 seconds apart by default), watches them with `gh pr checks --watch --fail-fast`, and merges only when every one passed. A red check, or no check at all, fails the run and merges nothing. The checks are read with the workflow token, which the job is given `checks`, `statuses` and `pull-requests` read for, and the job's timeout is 30 minutes.

## Alternatives considered

- Rely on a ruleset with required checks. It protects this repository but not a consumer that has none, which is the case #232 is about.
- Try `gh pr merge --auto` first, as the issue proposes, so a later ruleset takes over the gating. Not taken: the merge now runs only after every check passed, so auto-merge would add nothing, and it needs auto-merge allowed in the repository settings.
- Read the checks with the App token. Not taken: it would need the App installation to grant `checks` read, which the App may not have, and asking for a permission the App lacks fails the token mint.

## Consequences

A release is never merged on a red or missing pipeline, with or without a ruleset. A run now lasts as long as the release pull request's checks, up to the 30-minute timeout; a run that times out merges nothing and the next one tries again. A repository whose release pull request has no checks at all can no longer auto-merge it: the run fails and says so.

## Evidence

- `pkl/Builtins/release-automerge/assets/release-automerge.sh` and `pkl/Builtins/release-automerge/Builtin.pkl`
- `pkl/Builtins/release-automerge/tests/release-automerge.bats` and `release_automerge_reads_the_checks_with_the_workflow_token_and_has_time_to_wait_for_them` in `crates/scaffold-package-tests/tests/release_builtins.rs`
- [docs/release-process.md](../release-process.md)
- Issue #232
