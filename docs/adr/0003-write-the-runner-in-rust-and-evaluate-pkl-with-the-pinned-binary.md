# ADR-0003: Write the runner in Rust and evaluate pkl through the pinned pkl binary

- **Status:** Accepted
- **Date:** 2026-11-10
- **Provenance:** Inferred on 2026-12-06 from [refocus-2026-11-10.md](../refocus-2026-11-10.md), [runner-file-sort.md](../runner-file-sort.md), [runner-binary.md](../runner-binary.md) and [features/README.md](../../features/README.md).
- **Legacy refs:** N1, N2

## Context

The first runner was TypeScript on bun. Its compiled binary was about 60 MB. The plan of 2026-11-09 allowed a Rust rewrite only after dog-food and `init`, behind a go or no-go gate of four weeks of focused work (N1), and made pklr, a pkl evaluator in Rust, a gated goal (N2).

## Decision

The runner is a Rust program: `crates/scaffold-cli` is the binary and `crates/scaffold-core` the shared library. It reads pkl by running the pinned `pkl` binary; pklr stays out of scope. The four-week gate is dropped. A checkpoint after the pkl, schema, `render` and `check` slice has pass criteria and no time box. The TypeScript rendering runner was removed once releases carried the Rust one (#118, 2026-11-14).

## Alternatives considered

- **Keep the TypeScript runner.** Replaced: the Rust binaries are 5 to 6 MB against about 60 MB.
- **Rewrite behind the four-week gate (N1).** Reversed on 2026-11-10.
- **pklr instead of the pkl binary (N2).** Out of scope; no effect on the runner's design.

## Consequences

- The runner needs `pkl` and `git` on the PATH.
- It compares bytes. A checkout whose owned files became CRLF is refused as a hand edit by `render` (exit 3) and reported as drift by `check` (exit 4). The owner chose on 2026-11-10 to reproduce this in the Rust build, and to revisit it if a consumer hits it; the scenarios in `features/encoding.feature` record it.
- The language of new code is Rust ([AGENTS.md](../../AGENTS.md)). What remained in TypeScript is the subject of [ADR-0004](0004-port-the-remaining-typescript-tooling-to-rust.md).

## Evidence

- [refocus-2026-11-10.md](../refocus-2026-11-10.md), [runner-file-sort.md](../runner-file-sort.md), [features/README.md](../../features/README.md)
- #72 to #85 (the Rust core and commands), #118 (TypeScript runner retired)
