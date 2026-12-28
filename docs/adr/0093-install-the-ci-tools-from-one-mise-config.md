# ADR-0093: Install the CI tools from one mise config

- **Status:** Accepted
- **Date:** 2026-12-27
- **Provenance:** thoroc set the rule on 2026-12-27 ("we are installing tooling using mise. Ideally we have a single mise config") and answered the agent's question about doing it before 0.13.0 with "single mise config please". The shape, one config for the CI tools and not the repository's own, was the agent's recommendation in that question. Supersedes [ADR-0090](0090-install-ctxharness-with-mise-in-a-job-that-cannot-write.md) and [ADR-0091](0091-install-aislop-with-mise-from-a-locked-config.md).

## Context

aislop and ctxharness each had a mise config, lock and graph of their own, and their jobs set Node up with `actions/setup-node` at 24 and 22. Two configs can drift apart. No release has shipped either.

## Decision

The package ships one mise config for the CI gates in `.scaffold/mise/`: `mise.toml`, `mise.lock` and the npm dependency graphs under `.mise/locks/`. It holds Node, aislop and ctxharness. Each job copies it outside the checkout, runs `mise install --locked` for Node and its own tool only, and uses `Tools.mise` as its mise version, as every rendered job does, the upgrade job included. A Builtin that is left out takes its tool out of the rendered config and lock.

What the two superseded records decided otherwise stands:

- The jobs that install these tools hold `contents: read`. ctxharness's steps that need a write token run in a second job, `ctxharness-report`, that installs nothing.
- `expo-doctor@1.20.6` alone is excepted from mise's publisher trust policy. Checked on 2026-12-27: no 1.x release of expo-doctor has trusted-publisher evidence, the same npm account published 1.20.5 and 1.20.6, neither runs an install script, and the two packages differ only in version and commit, their development dependencies and the parsing of the `CI` variable. The upstream repository was not read.

## Alternatives considered

- **Add the tools to the repository's own `.mise.toml`.** Its lock is written by each consumer, so the package could not fix the dependency versions, and the `mise` Builtin would become required.
- **Keep one config per tool.** The owner asked for one.

## Consequences

- One place in what a consumer receives sets the Node and CI tool versions.
- A bump of one tool changes a lock both jobs read, and the render filters the lock by tool, so a change in mise's lock format can need a change in `pkl/CiTools.pkl`.
- Each install also downloads Node from nodejs.org, checked against the hash in the lock.
- `aislop_lockfile.rs` and `ctxharness_lockfile.rs` fail if a job installs another way or a locked package has no hash.

## Evidence

- [#995](https://github.com/pantheon-org/pantheon-scaffold/issues/995)
- [`pkl/CiTools.pkl`](../../pkl/CiTools.pkl)
