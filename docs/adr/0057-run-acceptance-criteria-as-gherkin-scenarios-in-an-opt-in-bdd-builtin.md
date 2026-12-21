# ADR-0057: Run acceptance criteria as Gherkin scenarios in an opt-in bdd Builtin

- **Status:** Proposed
- **Date:** 2026-12-21
- **Provenance:** Decided in the change that adds this file, for [#663](https://github.com/pantheon-org/pantheon-scaffold/issues/663). The owner chose to ship
  `typescript` and `rust` together, a permanent CI proof of the seeded example, and the mise-only route for TypeScript, on 20 and 21
  December 2026, from a plan reviewed by three reviewers and a Phase 0 run of both runners.

## Context

A consumer's acceptance criteria are a checkbox list in an issue, and nothing runs them (#663). The idea, from the essay "How to Kill the
Code Review", is to write each criterion as a Given/When/Then scenario before the code, and run the scenarios as tests, so a reviewer
reads the scenarios and goes into the implementation only when one fails. This repository already works that way for its own runner
(`crates/scaffold-features`, cucumber 0.23). The package needs a runner per ecosystem that it can pin, a place for the scenarios, a task
that runs them and a CI job that fails a pull request when one fails, without changing anything for a consumer that does not opt in.

## Decision

`options.bdd = true` turns on the `bdd` builtin for `typescript` and `rust`; `python` and `go` are refused until their runner lands. It is
an opt-in builtin like `biome`: while the option is off it is left out, so nothing renders, no pin and no task included.

- **Seeds under `features/`.** `README.md`, `example.feature` and its steps, written once and then the repository's; a file already there
  is kept.
- **TypeScript: cucumber-js through mise only.** `.mise.toml` pins `node` and `npm:@cucumber/cucumber` (`Tools.node`,
  `Tools.cucumberJs`). The steps are CommonJS (`.cjs`), and the task sets `NODE_PATH` to mise's copy of cucumber-js, because a runner
  installed outside `node_modules` cannot be found by an ES module `import`, which ignores `NODE_PATH`.
- **Rust: a standalone crate.** `features/Cargo.toml` has an empty `[workspace]` table, so it never joins or breaks the repository's
  workspace, and pins `cucumber` and `tokio` exactly (`Tools.cucumberRs`, `Tools.tokio`). Its one test target runs cucumber with its own
  harness and `fail_on_skipped`, so a step with no definition fails. `features/Cargo.lock` is external, written by the first run.
- **The task lives in the owned `.mise.toml`.** `[tasks."test:bdd"]` is the first task in that file: a task seeded into `mise.toml`
  would never reach an existing consumer. A `test:bdd` in `mise.toml` loses to it, as a tool does (decision 29).
- **Its own workflow, not `options.miseTasks`.** `.github/workflows/bdd.yml` runs one job, `bdd`, built like the mise-ci job
  (mise-action with the job token, the install task, a trusted checkout). The option renders it with no list entry to keep in step, and
  the mise-ci workflow, which renders only when `miseTasks` is non-empty, stays independent. It runs on every change, because the
  scenarios exercise the whole repository.
- **The issue forms.** With the option on, the Acceptance criteria field of the bug and enhancement forms asks for each criterion as a
  Given/When/Then scenario written as a `- [ ]` checkbox item, so the backlog check still counts it. The field stays a textarea.
- **A permanent proof in this repository's CI.** The `bdd examples` job of `ci.yml` renders a consumer for each ecosystem and runs its
  seeded example: it must pass as rendered and fail once its expected result is changed (`.github/scripts/run-bdd-examples.sh`).

## Alternatives considered

- **`rust-idioms`'s model, present by default and gated in the aggregators.** It renders the cucumber-js pin for every TypeScript
  consumer, because a tool is present when its owner is: the plan review found it before any code.
- **TypeScript through the consumer's `package.json`.** The steps could be ES modules, but the scaffold would pin nothing, a consumer that
  already has a `package.json` keeps it unchanged, and the runner would depend on the consumer acting on a warning.
- **The scenarios as a `miseTasks` entry of the mise-ci workflow.** The consumer would have to list the task by hand, and the workflow
  would render only for a repository that lists at least one task.
- **One-off evidence instead of the CI job.** A seed reaches a consumer once and cannot be repaired there, so a later pin bump that breaks
  the example has to be caught before a release, not after.
- **Both ecosystems in two pull requests.** The owner chose one.

## Consequences

- A consumer that opts in writes acceptance criteria as scenarios, and its pull request fails when one fails, provided it makes the `bdd`
  check required; the seeded README says so.
- The owned `node` pin overrides a `node` the consumer set in `mise.toml`. The consumer commits `mise.lock` and the npm backend's
  `.mise/locks/` folder, written with the mise version CI uses: a newer mise writes a lockfile version an older one refuses.
- `features/` is the scaffold's chosen folder; a repository whose `features/` already holds something else keeps it, and the task and the
  job run what is there.
- Known gaps, accepted: no updater watches `features/Cargo.toml`, and `rust-ci` does not lint or test the `features/` crate. A consumer
  whose CI does not run GitHub Actions with mise gets the scenarios and the task but no gate.
- The `bdd examples` job adds a few minutes to a pull request that changes the package or a script. If its median time on pull requests
  passes 10 minutes it moves to a nightly schedule, as mutation testing did ([ADR-0052](0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md)).
- This repository does not opt in: its `features/` is the `scaffold-features` harness.

## Evidence

- [#663](https://github.com/pantheon-org/pantheon-scaffold/issues/663), the issue and its acceptance criteria.
- `pkl/Builtins/bdd/Builtin.pkl`, the seeds, the task and the workflow; `pkl/Presence.pkl`, `bddProblem` and the opt-in list.
- `crates/scaffold-package-tests/tests/bdd.rs` and `pkl/Builtins/bdd/tests/bdd.feature`, the option on and off for both ecosystems.
- `.github/scripts/run-bdd-examples.sh` and the `bdd examples` job of `.github/workflows/ci.yml`, the example run green and red.
- [docs/workflow-layer.md](../workflow-layer.md#the-bdd-builtin), what a consumer gets.
