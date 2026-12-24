# ADR-0071: Build and test with Mitts in CI, and keep cargo mutants on cargo

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** The repository owner set the rule in [ADR-0061](0061-build-and-test-the-rust-workspace-with-mitts-locally-now-and-in-ci-after-measurement.md)
  and, before measuring, the thresholds in the validation comment of the spike #732. This file applies them to the results
  of that spike; the owner's merge of the change that adds it accepts it.

## Context

ADR-0061 adopted Mitts 0.6.3 for local builds and tests and left CI, `cargo mutants` and the features run to the
spike #732. A part is a go when the features and `cargo mutants` results are identical on Mac and Linux, the warm median CI job
time is at most 5% above cargo's, the cold and lock-change times are at most 20% above, and Mitts adds at most 2 GB of
cache.

## Decision

This repository builds and tests its Rust workspace with Mitts, pinned at 0.6.3, in agent worktrees, in the pre-push hook
and in CI, with the Mitts store and `rust-cache` both cached in CI. `cargo mutants`, release builds, `clippy` and `fmt`
stay on cargo. The `hk` and `rust-ci` Builtins offer Mitts to consumers only as options that are off by default.

## Alternatives considered

- **`cargo mutants` through Mitts.** `cargo-mutants` 27.1.0 with `CARGO` set to Mitts fails at its first step: it reads
  `cargo metadata` as one line of JSON, and `mitts metadata` prints it over several. A wrapper script that sends
  `metadata` to cargo and the rest to Mitts gives identical results, but was no faster on Linux (190 s against 198 s in
  CI, 212 s against 210 s locally), so it is not worth a script between the mutation job and cargo.
- **CI stays on cargo.** Every threshold was met, so ADR-0061 moves CI.
- **`clippy` through Mitts.** Locally on Linux it was no longer slower than cargo after a `check` (9.6 to 11.5 s against
  11.1 to 13.5 s), unlike in #520 on macOS. It was not measured in CI, so it stays on cargo.

## Consequences

- A CI job that uses Mitts keeps a second cache, about 0.5 to 0.6 GB on disk for this workspace, inside the repository's
  10 GB.
- The CI gain is small: `rust-cache` already keeps the jobs warm. The large gain is local.
- `mitts metadata` differs from cargo's in layout, so any tool that reads it line by line needs cargo.
- The CI timings are few samples from GitHub-hosted runners, and vary by tens of seconds
  between runs of the same kind.

## Evidence

Measured on 2026-12-24 at `a646391` with Mitts 0.6.3 and Rust 1.96.1. Times are in seconds, three samples unless said.

| Local, Linux x86_64, 4 CPUs | cargo | Mitts, empty store | Mitts, warm store |
|---|---|---|---|
| `check --workspace --all-targets` | 47.1, 49.0, 50.0 | 47.6, 48.2, 50.9 | 11.5, 9.4, 9.4 |
| `test --no-run` | 73.2, 69.4, 80.0 | 53.4, 56.9, 57.4 | 34.5, 34.2, 34.6 |
| Disk written per worktree | 10.3 GiB | 5.0 GiB, one sample, store included | 4.2 GiB |

| CI, `ubuntu-latest`, whole job with clippy, build and test | cargo | Mitts |
|---|---|---|
| Cold, one sample | 310 | 242 |
| Warm | 172, 174, 163 | 169, 168, 164 |
| Lock file change, four samples | 198, 256, 255, 261 | 270, 214, 268, 250 |

The medians are 172 against 168 warm and about 256 against 259 after a lock file change. The features run passed all
scenarios with both tools on `ubuntu-latest` and `macos-latest`, and `cargo mutants` on
`crates/scaffold-core/src/freshness.rs` caught the same 20 mutants and found the same 4 unviable on both, through the
wrapper described above.

- The spike #732 and the feature #733.
