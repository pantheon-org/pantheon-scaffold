# ADR-0031: Test scaffold-core's laws with quickcheck properties

- **Status:** Proposed
- **Date:** 2026-12-15
- **Provenance:** Recommended in issue #269, which thoroc picked for implementation in the project thread on 2026-12-15. The choice of quickcheck over proptest is the issue's recommendation; the owner has not ruled on it separately.

## Context

The unit tests of `scaffold-core` pin chosen examples, and `tests/hostile_inputs.rs` pins the shapes known to break parsers. Neither checks a rule over inputs nobody thought of: that semver precedence is a total order, that a manifest or a checksums file reads back as written, or that `resolve_inside` never accepts a path outside the root. A proof of concept for #269 planted a bug (pre-release numbers compared as text) that passes every order law and every example test, and a model property caught it at once, shrunk to `(2, 10000000000000000000)`.

## Decision

`scaffold-core` has a property suite, `crates/scaffold-core/tests/properties.rs`, written with `quickcheck` 1.1 as a dev-dependency without default features. Each module it covers has at least one property tied to what the function means (a model check, a round trip or a bound), not only algebraic laws. CI runs it at quickcheck's defaults (100 cases per property) inside the ordinary `cargo test`, with no workflow change.

## Alternatives considered

- **proptest.** Better integer shrinking, regex strategies and a file that persists failing cases. It loses on a larger dependency tree and more machinery than this suite needs; it stays the fallback if quickcheck's coarse shrinking or the missing persistence starts to hurt.
- **More example tests.** They pin the cases someone thought of, which is the gap the properties fill.

## Consequences

A rule that holds for all inputs is stated once and checked on generated ones, and a failure arrives shrunk. The suite adds `quickcheck`, `rand` and `rand_core` to the dev-dependency tree (no shipped binary carries them) and runs in about 0.2 s. A run is not reproducible from a seed: quickcheck prints the shrunk input, which goes into an example test when it finds a bug. Mutation tests rerun the suite for each mutant, which costs those 0.2 s each time and kills mutants the example tests miss.

## Evidence

- `crates/scaffold-core/tests/properties.rs`
- Issue #269
