# ADR-0061: Build and test the Rust workspace with Mitts, locally now and in CI after measurement

- **Status:** Superseded by [ADR-0071](0071-build-and-test-with-mitts-in-ci-and-keep-cargo-mutants-on-cargo.md)
- **Date:** 2026-12-22
- **Provenance:** Decided by the repository owner on 2026-12-22 after the measurements of the spike #520, which widened
  that spike's local scope to CI; recorded in the change that adds this file.

## Context

Every agent session works in its own worktree with its own `target/`, so the same dependencies are compiled again in each
one and each worktree writes about 3.3 GiB. The spike #520 measured three routes on one Apple M3 Pro, one sample per run:
no cache, sccache 0.21.0 and Mitts 0.6.3, a build tool that replaces cargo's executor and restores dependency artifacts
from one machine-wide store. With a warm store, Mitts brought `check` to 10.3 s against 29.7 s with no cache and
`test --no-run` to 25.5 s against 42.5 s, and a worktree wrote about 1.5 GiB; it was the only route that cut both `check`
time and disk. `clippy` was slower through Mitts (9.9 s against 6.1 s), and an empty store gained nothing (`check` 47.2 s
against 46.5 s). Nothing was measured in CI, where a runner starts with an empty store unless the store is cached and
`rust-cache` already keeps the Rust jobs warm ([ci-time-analysis.md](../ci-time-analysis.md)).

## Decision

This repository builds and tests its Rust workspace with Mitts, pinned at 0.6.3, in agent worktrees and in the pre-push
hook. CI builds and tests with Mitts once the spike #732 shows that Mitts with its store cached is no slower than cargo
with `rust-cache`. Release builds, `clippy` and `fmt` stay on cargo. The `hk` and `rust-ci` Builtins offer Mitts to
consumers only as options that are off by default. If #732 finds a part slower than cargo, or incompatible (for example
`cargo mutants`), that part stays on cargo and a superseding ADR records it. The work is tracked in the feature #733.

## Alternatives considered

- **sccache as `RUSTC_WRAPPER`.** A warm cache cut `test --no-run` about as much as Mitts but made no measurable
  difference to `check` or `clippy` and saved no disk; recorded as not doing in
  [not-doing.yaml](../not-doing.yaml) (`no-sccache-for-local-worktree-builds`).
- **One shared `target/` for every worktree.** Excluded by #520: Cargo takes an exclusive lock on it, and different
  feature sets invalidate each other's build state.
- **Doing nothing.** Every worktree keeps rebuilding its dependencies and writing about 3.3 GiB.
- **Release builds, `clippy` and CI through Mitts at once.** Not chosen: a release builds once per version and a tool bug
  there reaches users, `clippy` measured slower, and CI has no measurement yet.

## Consequences

- Building gets faster and smaller where the store is warm, which is the multi-worktree case this repository runs.
- The repository depends on a pre-release tool with one maintainer, licensed Apache-2.0 or MIT, that releases several
  times a day. Its checksums come from the same release page as its binary, so they prove the download is intact, not who
  made it. The pin is exact; a machine that delays new tool releases has to exempt Mitts to install the measured version.
- The store is shared by every worktree on a machine, so concurrent builds read and write one store.
- Mitts has no Intel macOS build: the pin is lazy, and the hook falls back to cargo where Mitts is not installed.
- The evidence is one machine and one sample per run; #732 repeats it with more samples and measures CI before CI moves.
- Reverting a part means setting its option back to cargo and recording the change in a superseding ADR.

## Evidence

- The measurements and the questions of #520, in its comments of 2026-12-22.
- The spike #732 and the feature #733 with its sub-issues #734 to #738.
- [not-doing.yaml](../not-doing.yaml), entry `no-sccache-for-local-worktree-builds`.
- [ci-time-analysis.md](../ci-time-analysis.md), for CI's current `rust-cache` timings.
