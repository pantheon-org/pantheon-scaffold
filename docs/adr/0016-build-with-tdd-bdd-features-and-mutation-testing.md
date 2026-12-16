# ADR-0016: Build the runner with TDD, black-box cucumber features and mutation testing

- **Status:** Accepted
- **Date:** 2026-11-10
- **Provenance:** Inferred on 2026-12-06 from [refocus-2026-11-10.md](../refocus-2026-11-10.md), [AGENTS.md](../../AGENTS.md), [features/README.md](../../features/README.md), [failures.md](../../.agents/rules/failures.md) and the design record [migrate-accept-builtins-design.md](../migrate-accept-builtins-design.md). The harness landed in #65 and cargo-mutants in #73.

## Context

The runner writes into other repositories ([ADR-0008](0008-classify-files-and-guard-writes-and-deletes.md)), and its behaviour had to survive a language change ([ADR-0003](0003-write-the-runner-in-rust-and-evaluate-pkl-with-the-pinned-binary.md)).

## Decision

The engineering principles, in order, are TDD, BDD, KISS, YAGNI, DRY and SOLID, the last three where they apply. The test or feature is written first. Runner behaviour is specified as cucumber `.feature` files in `features/` and in each Builtin's `tests/` folder where a feature covers that Builtin alone, black-box: each scenario runs a binary and looks at its exit code, output and files, so the same files can run against any build. Step definitions stay thin and say nothing about the language of the runner. Mutation testing (`cargo-mutants`) runs on the Rust a pull request touches (`--in-diff`); a survivor is excluded by name in `.cargo/mutants.toml` with the reason beside it. `cargo-deny` checks advisories, licences and sources.

## Alternatives considered

None recorded.

## Consequences

- Mutation testing runs only a package's own tests, so a behaviour covered only by a feature is not mutation-covered. Commands that need it also get CLI tests in `crates/scaffold-cli/tests/`, using a real git repository.
- A CI failure no local command reproduces is a missing rule ([failures.md](../../.agents/rules/failures.md)).

## Evidence

- [features/README.md](../../features/README.md), [validation.md](../../.agents/rules/validation.md), `.cargo/mutants.toml`
- #65, #73
