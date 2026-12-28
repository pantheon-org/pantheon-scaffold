# ADR-0093: Install the CI tools from one mise config

- **Status:** Accepted
- **Date:** 2026-12-27
- **Provenance:** thoroc set the rule on 2026-12-27 ("we are installing tooling using mise. Ideally we have a single mise config") and answered the agent's question about doing it before 0.13.0 with "single mise config please". The shape, one config for the CI tools and not the repository's own, was the agent's recommendation in that question. On 2026-12-28 thoroc required that it keep to Builtins and Presets, and asked for `.scaffold/`. Supersedes [ADR-0090](0090-install-ctxharness-with-mise-in-a-job-that-cannot-write.md) and [ADR-0091](0091-install-aislop-with-mise-from-a-locked-config.md).

## Context

aislop and ctxharness each had a mise config, lock and graph of their own, and their jobs set Node up with `actions/setup-node` at 24 and 22. Two configs can drift apart. No release has shipped either.

## Decision

The CI gates install from one mise config, rendered to `.scaffold/mise/`: `mise.toml`, `mise.lock` and the npm dependency graphs under `.mise/locks/`. The Builtins stay the source. Each declares its own tool in a `CiTool.pkl`, with its lock blocks and graph beside it, and the `mise` Builtin composes the config from the declarations of the Builtins that are present, with no list of them. A Preset adds or replaces a tool through the same composer. Each job copies the folder outside the checkout, runs `mise install --locked` for Node and its own tool only, and uses `Tools.mise` as its mise version, as every rendered job does, the upgrade job included.

The folder is under `.scaffold/`, not `.github/`: the scaffold composes it and a repository never writes it. [ADR-0081](0081-keep-ci-tool-config-under-github-and-only-scaffold-files-under-scaffold.md) keeps a tool's own configuration, which a repository does write, under `.github/`, and that stands.

What the two superseded records decided otherwise stands:

- The jobs that install these tools hold `contents: read`. ctxharness's steps that need a write token run in a second job, `ctxharness-report`, that installs nothing.
- `expo-doctor@1.20.6` alone is excepted from mise's publisher trust policy. Checked on 2026-12-27: no 1.x release of expo-doctor has trusted-publisher evidence, the same npm account published 1.20.5 and 1.20.6, neither runs an install script, and the two packages differ only in version and commit, their development dependencies and the parsing of the `CI` variable. The upstream repository was not read.

## Alternatives considered

- **Add the tools to the repository's own `.mise.toml`.** Its lock is written by each consumer, so the package could not fix the dependency versions, and the `mise` Builtin would become required.
- **Keep one config per tool.** The owner asked for one.
- **One hand-written shared config and lock in the package, filtered at render.** Built first. The owner turned it down on 2026-12-28: it took the tools out of their Builtins.
- **`.github/mise/`.** The owner asked for `.scaffold/`, where scaffold-owned dependencies go.

## Consequences

- One place in what a consumer receives sets the Node and CI tool versions.
- A new tool touches only its Builtin. A bump is locked on the composed folder and its blocks copied back to the Builtin.
- Renovate no longer moves these tools: it cannot regenerate a lock split between Builtins.
- Each install also downloads Node from nodejs.org, checked against the hash in the lock.
- `aislop_lockfile.rs` and `ctxharness_lockfile.rs` fail if a job installs another way or a locked package has no hash.

## Evidence

- [#995](https://github.com/pantheon-org/pantheon-scaffold/issues/995)
- [`pkl/Builtins/mise/Ci.pkl`](../../pkl/Builtins/mise/Ci.pkl)
