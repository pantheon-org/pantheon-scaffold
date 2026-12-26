# ADR-0083: Split the oversized modules by command and hold a module to 1,000 production lines

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** Recommended by the spike [#729](https://github.com/pantheon-org/pantheon-scaffold/issues/729). The owner accepted it on 26-12-2026.

## Context

The clippy limits bound a function, not a module. Production lines are the lines before a file's test module. Measured at 5135cd4, two source files, test files aside, hold more than 1,000: `crates/scaffold-cli/src/lib.rs` (2,302, up from 1,484 on 15-12-2026) and `crates/scaffold-core/src/backlog.rs` (1,164, up from 734). The next largest has 744. The other files #729 lists are long because of their tests: `upgrade.rs` has 598 production lines, `apply.rs` 691, `adoption.rs` 559 and `migrate.rs` 465. `lib.rs` changed in 41 of the last 30 days' 308 commits, so it is also where branches meet. The typed errors of #432 touch the same crates and wait for an order.

## Decision

**Layout.** Only the two files over 1,000 lines are split. A split moves code and changes only `mod`, `use` and visibility lines.

| Crate | Module | Holds | About |
|---|---|---|---|
| `scaffold-cli` | `lib.rs` | `Flags`, `Env`, `Io`, exit codes, `resolve`, `finish`, the dispatch | 310 |
| | `config.rs`, `gate.rs` | shared: finding and evaluating the config; the preflight gate | 65, 65 |
| | `releases.rs`, `detach.rs`, `doctor.rs`, `telemetry.rs` (exists) | `latest` with `freshness`, and one command each | 100, 35, 90, 280 |
| | `adopt.rs`, `init.rs`, `migrate.rs` | what `init` and `migrate` share, then each command | 300, 75, 620 |
| | `render.rs` | `contract`, `render` and `check`, which are one pipeline | 410 |
| | `upgrade.rs` | `upgrade` | 140 |
| `scaffold-core` | `backlog.rs` | the issue model, body sections and order | 280 |
| | `backlog/tracker.rs`, `backlog/page.rs`, `backlog/publish.rs` | reading through `gh`; the page; publishing and the command | 410, 185, 290 |

**Order.** One pull request each: the shared and small CLI modules, then `adopt` with `init`, `migrate`, and `render`. `upgrade` follows [#899](https://github.com/pantheon-org/pantheon-scaffold/issues/899), which edits it. `backlog` is in another crate and can land at any time.

**Typed errors.** A module is split before #432 changes its errors, never in the same pull request. Only `backlog` waits for a split. #432 can start now on the modules that are neither split nor being fixed.

**Bound.** Once no file is over the limit, which takes the `migrate` and `backlog` splits, a test in `crates/scaffold-package-tests` fails when a file under `crates/*/src` has more than 1,000 production lines. It has no exception list.

**Proof.** The unit tests move unchanged and keep their number, the features pass, `Baseline render` passes with no refresh, and the `Mutation tests` job passes on the moved lines.

## Alternatives considered

- One module for every command: `contract`, `render` and `check` share one function (`command_inner`), so three modules would need a fourth for it, or a rewrite in the same change.
- Moving the `init` and `migrate` flows into `scaffold-core`: it changes who prints and who rolls back, so it is not a move. It is easier to judge once each has its own module.
- Splitting `apply.rs` and `upgrade.rs` too: each is one plan or one transaction under 700 lines, and [#897](https://github.com/pantheon-org/pantheon-scaffold/issues/897) and #899 are changing them. Moving only their tests would conflict with the same work and make no production module smaller.
- One pull request for all of `lib.rs`: its 266 mutants would take about 21 minutes of the job's 45, so it would run. It would conflict with every open branch at once and is hard to review.
- Typed errors first, or together: the move would no longer be a move, so a reviewer could not check it by comparing lines.
- No bound: `aislop` already reports both files as too large, and they still grew by more than half in ten days.
- The `aislop` rule as the gate: it counts test lines, so it flags `apply.rs` and `upgrade.rs`, and it only lowers a score. On 25-12-2026 a pull request scored 86 against a floor of 65.
- The ratchet Builtin of [#343](https://github.com/pantheon-org/pantheon-scaffold/issues/343): it serves consumers, and none has asked. It stays open on its own terms.
- A bound of 800: it would leave 56 lines of room for `promote.rs` and 63 for the CLI's `cli.rs`, which is declarations.

## Consequences

- A branch that touches only one command stops meeting the others in one file.
- Each split makes every open branch that touches the same file merge `main` once. `branch-skew` refuses the push until it does.
- Until those two splits land nothing stops the growth. This is an accepted gap: a limit at today's size would fail most work on `lib.rs`.
- 1,000 is a judgement. It catches the two files that caused the problem and lets the others grow by a third or more.
- Raising the bound is an edit to the test, visible in the diff.

## Evidence

- [#729](https://github.com/pantheon-org/pantheon-scaffold/issues/729) and [#432](https://github.com/pantheon-org/pantheon-scaffold/issues/432)
- The mutation run of 25-12-2026 at 5135cd4: 1,286 mutants of the CLI and release crates in 101 shard minutes, 2,047 of `scaffold-core` in 155. In a trial move of `run_detach` to its own file, `cargo mutants --in-diff` listed all 7 of its mutants.
- [ADR-0052](0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md) for the mutation job, and [ADR-0078](0078-check-crate-dependency-direction-with-a-test-over-cargo-metadata.md), which leaves module size to this record
