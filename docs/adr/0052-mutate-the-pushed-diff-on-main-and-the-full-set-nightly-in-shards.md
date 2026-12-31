# ADR-0052: Mutate the pushed diff on main and the full set nightly in shards

- **Status:** Superseded by [ADR-0103](0103-run-the-nightly-mutant-set-in-twelve-shards-of-at-most-90-minutes.md) (the number of shards and their time limit; the pushed diff on `main`, the nightly full set and the one open issue stand)
- **Date:** 2026-12-18
- **Provenance:** Recommended in the answer to spike [#524](https://github.com/pantheon-org/pantheon-scaffold/issues/524) and filed as [#591](https://github.com/pantheon-org/pantheon-scaffold/issues/591). thoroc accepted the recommendation, the issue and the plan for it on 2026-12-18, and chose three details in the same session: survivors from the first full run are fixed in the pull request that brings in the nightly run, a nightly run that stays red adds to one open issue, and a push with no usable base commit skips mutation.

## Context

Every push to `main` that changed Rust source ran the whole mutant set in `ci`'s `Mutation tests` job, under a 45-minute limit. The set had grown to 2447 mutants (1327 in `scaffold-core`, 1120 in `scaffold-cli` and `scaffold-release`) and no longer fits: in the last 100 push runs before this decision (14-12 to 18-12-2026), 13 hit the limit, 22 were cancelled by the next push, and none finished. Each timeout left `ci` red on `main`, which filed a bug and stopped `release-automerge`, since it merges only behind a green `ci` push run. Pull requests already mutated only their own diff, in 0 to 12 minutes.

## Decision

A push to `main` mutates only the lines it changed (`--in-diff` against `github.event.before`), the same way a pull request does; a push with no usable base commit skips mutation and says so in the job summary. The whole set runs in a separate `mutation` workflow, every night and on demand, split into eight shards with `cargo mutants --shard k/8` so each shard finishes well inside its own 45-minute limit. A red run of that workflow on `main` is reported by `retry-runnerless`, on one open issue for the workflow.

## Alternatives considered

- **A longer limit for the full set in `ci`.** 22 of the 36 push runs that mutated were cancelled by the next push before 45 minutes, so a longer limit would still rarely finish, and it would keep `ci` slow.
- **No mutation testing on a push.** The merged tree would no longer be checked at all between pull requests.
- **The full set in `ci` when a push has no base commit.** It would time out exactly as before; the nightly run already covers the whole set.
- **One bug per red nightly run.** A survivor that stays for a week would file seven bugs about one cause.

## Consequences

- `ci` on `main` stops going red on the mutation budget, so `release-automerge` can merge again.
- A push run cancelled by a newer push leaves its diff untested until the next nightly run, up to a day later.
- A survivor found by the nightly run files or updates a bug but does not gate `release-automerge`, which reads only `ci`. This is an accepted risk.
- The nightly run costs about 200 runner minutes. Standard runners are free for a public repository; the cost returns if the repository becomes private.
- Cancelling a nightly run by hand on `main` is reported as a red run.
- Changing `mutation.yml` runs all eight shards on its own pull request, so a change to the workflow proves itself before it merges.

## Evidence

- The run figures: the comment on [#524](https://github.com/pantheon-org/pantheon-scaffold/issues/524#issuecomment-7851734067).
- [.github/workflows/ci.yml](../../.github/workflows/ci.yml) (`Mutation tests`), [.github/workflows/mutation.yml](../../.github/workflows/ci-mutation.yml), [.github/workflows/retry-runnerless.yml](../../.github/workflows/repo-retry-runnerless.yml) and [.github/scripts/retry-runnerless-jobs.sh](../../.github/scripts/retry-runnerless-jobs.sh), with its tests in [tests/shell/retry-runnerless-jobs.bats](../../tests/shell/retry-runnerless-jobs.bats).
- [.agents/rules/failures.md](../../.agents/rules/failures.md) and [.agents/rules/validation.md](../../.agents/rules/validation.md).
