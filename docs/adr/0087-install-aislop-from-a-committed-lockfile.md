# ADR-0087: Install aislop from a committed lockfile, not the official action

- **Status:** Superseded by [ADR-0091](0091-install-aislop-with-mise-from-a-locked-config.md)
- **Date:** 2026-12-26
- **Provenance:** Decided by thoroc on 2026-12-26 on a decision card about [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949): "Locked install", and "Locked even if that means we are reverting a decision".

## Context

Since [#817](https://github.com/pantheon-org/pantheon-scaffold/issues/817) (2026-12-24) the aislop job ran the project's own action, pinned by commit. The action runs `npm exec --package aislop@<version>` with no lockfile, so every dependency resolved to the newest version its range allowed, at run time. The commit pin did not cover that code. On 2026-12-26 a job picked a package published about a minute earlier. thoroc treats this as a security issue: a compromised release would run in every repository that renders the job.

## Decision

The aislop job installs aislop and its dependencies with `npm ci --ignore-scripts` from a lockfile the package renders into `.github/aislop/`, and runs that copy. It does not use the `scanaislop/aislop` action. This reverses #817.

Do not go back to the action, or to `npx`, unless what it installs is fixed by a committed hash.

## Alternatives considered

- **A minimum release age on the action step** (`NPM_CONFIG_MIN_RELEASE_AGE`). It keeps the action and is a smaller change, but the versions are still chosen at run time. thoroc chose the lockfile over it.
- **The earlier pinned `npx aislop@<version>`.** It resolves dependencies the same way as the action.

## Consequences

- A run installs the same bytes until the lockfile changes, and no dependency's install script runs.
- The package now carries a lockfile and must keep it fresh. An advisory in a dependency is fixed by a release of this package, not by the consumer.
- Renovate updates the version in the package's assets, and someone has to render its pull request ([workflow-layer.md](../workflow-layer.md#the-aislop-lockfile)).
- ctxharness still runs through `npx` and has the same weakness; it is not covered here.
- `crates/scaffold-package-tests/tests/aislop_lockfile.rs` fails if the job installs another way, a locked package has no hash, or one has an install script.

## Evidence

- [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949), [#845](https://github.com/pantheon-org/pantheon-scaffold/pull/845)
- [`pkl/Builtins/aislop/Builtin.pkl`](../../pkl/Builtins/aislop/Builtin.pkl)
