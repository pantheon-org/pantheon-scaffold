# ADR-0091: Install aislop with mise from a locked config

- **Status:** Superseded by [ADR-0093](0093-install-the-ci-tools-from-one-mise-config.md)
- **Date:** 2026-12-27
- **Provenance:** thoroc decided on 2026-12-27, asking why mise was not used: "Switch both aislop and ctxharness to mise before 0.13". The exception for `expo-doctor@1.20.6` was added by the agent after the check below, not by thoroc, who sees it at review.

## Context

[ADR-0087](0087-install-aislop-from-a-committed-lockfile.md) installs aislop with `npm ci` from a lockfile the package renders. No release has shipped it. The rendered jobs already install other tools with mise, which can lock an npm tool's whole dependency graph, and [ADR-0090](0090-install-ctxharness-with-mise-in-a-job-that-cannot-write.md) installs ctxharness that way.

## Decision

The package ships a mise config for the aislop job alone in `.github/aislop/`: `mise.toml`, `mise.lock` and the npm dependency graph under `.mise/locks/`. The job copies it outside the checkout, runs `mise install --locked` there and runs that copy. It replaces `package.json` and `package-lock.json`, and supersedes ADR-0087. The job keeps `contents: read` only.

mise refuses a release with weaker publisher evidence than an earlier published one. aislop depends on `expo-doctor@~1.20.6`, so the config excepts `expo-doctor@1.20.6` and nothing else. Checked on 2026-12-27: no 1.x release of expo-doctor has trusted-publisher evidence, the evidence the refusal compares with is on 1.21.3 (the newer line), the same npm account published 1.20.5 and 1.20.6, neither runs an install script, and the two packages differ only in their version and commit, the order and patch versions of their development dependencies, and the parsing of the `CI` environment variable in the built file. The check did not read the upstream repository.

## Alternatives considered

- **Keep the npm lockfile** of ADR-0087. The owner chose mise.
- **Turn the trust policy off** for the tool. It would accept any later downgrade among 247 packages.

## Consequences

- mise records a sha512 for every package and a digest of the graph, refuses an edited or missing graph, and runs no dependency's install script.
- A move of aislop may need the exception changed or dropped, and the graph's folder name, which carries a hash of the tool's options, changes with it.
- The package must keep the lock and graph fresh. `Tools.aislop` must name the locked version.
- A render still has to be committed to a Renovate pull request, and no Renovate update of this graph has been run.
- `crates/scaffold-package-tests/tests/aislop_lockfile.rs` fails if the job installs another way, a locked package has no hash, or the exception widens.

## Evidence

- [#976](https://github.com/pantheon-org/pantheon-scaffold/issues/976), [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949)
- [`pkl/Builtins/aislop/Builtin.pkl`](../../pkl/Builtins/aislop/Builtin.pkl)
