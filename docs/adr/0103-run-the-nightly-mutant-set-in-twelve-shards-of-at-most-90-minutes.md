# ADR-0103: Run the nightly mutant set in twelve shards of at most 90 minutes

- **Status:** Accepted
- **Date:** 2026-12-30
- **Provenance:** Decided by thoroc on 2026-12-30 in the session that adds this file, for [#1142](https://github.com/pantheon-org/pantheon-scaffold/issues/1142), from three options with their measurements. Supersedes the number of shards and the time limit of [ADR-0052](0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md); the rest of it stands.

## Context

ADR-0052 split the nightly mutant set into eight shards, and the limit of a shard had since gone from 45 to 60 minutes. On 29-12-2026 all eight passed, the slowest in 59.5 minutes; on 30-12-2026 seven of the eight were cut off at 60. Between the two runs `scaffold-core` went from 2,382 to 2,632 mutants, and the time each one took from 6.6 to 9.5 seconds on average, mostly in the tests. The mutants of the two other crates barely grew (1,361 to 1,378). The new `site` module landed in that interval, and in the shard whose results were kept, one of its property tests was the last to finish in 305 of 309 test runs. Caches played no part: the workflow caches only the `cargo-mutants` binary, and both runs found it. The slowest shard needs about 85 minutes at eight shards, an estimate, because it was stopped at 60.

## Decision

The full mutant set runs nightly in twelve shards, each with a limit of 90 minutes. The matrix of `ci-mutation.yml` is the only place in the workflow that says how many shards there are. A shard that takes more than three quarters of its limit adds a warning to the run, and every shard writes its time to the job summary.

## Alternatives considered

- **Sixteen shards of at most 60 minutes.** About 44 minutes for the slowest, but it takes 16 of the 20 jobs the organisation can run at once, and the scheduled run often starts in the working day, so pull requests would wait.
- **Eight shards of at most 120 minutes.** The slowest would need about 85 minutes, a smaller share to spare than twelve shards give, and the run would hold its jobs for longer.
- **Faster tests only.** Building the Markdown parser with optimisation did not make the slow property test faster (about 3.5 seconds before and 3.4 after, on a Mac), and running fewer cases or excluding mutants would test less.

## Consequences

- The slowest shard is expected to take about an hour, which leaves about 30 minutes to grow into.
- The nightly run takes 12 of the 20 jobs the organisation can run at once, for about an hour.
- Each shard builds and tests the unmutated code once for each package set, about two minutes, so four more shards cost about eight more runner minutes.
- The warning is on a green run, and nobody is notified of it. It tells whoever opens the run, or whoever looks for the cause of a later red one.
- The limit is written twice in the workflow, since no expression can read `timeout-minutes`. `tests/shell/ci-mutation-workflow.bats` fails when the two differ, when a shard number is missing, or when the count is written outside the matrix.

## Evidence

- The two runs: [29-12-2026](https://github.com/pantheon-org/pantheon-scaffold/actions/runs/52508351704) and [30-12-2026](https://github.com/pantheon-org/pantheon-scaffold/actions/runs/52734820489).
- [.github/workflows/ci-mutation.yml](../../.github/workflows/ci-mutation.yml) and its test, [tests/shell/ci-mutation-workflow.bats](../../tests/shell/ci-mutation-workflow.bats).
- [.agents/rules/validation.md](../../.agents/rules/validation.md) and [.agents/rules/failures.md](../../.agents/rules/failures.md).
