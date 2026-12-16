# ADR-0042: Colocate each Builtin's tests with the Builtin

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Inferred on 2026-12-16 from issues [#445](https://github.com/pantheon-org/pantheon-scaffold/issues/445) and [#449](https://github.com/pantheon-org/pantheon-scaffold/issues/449) and the changes that moved the tests (#471, #482, #483). The owner has not yet confirmed the decision.

## Context

A Builtin's template and Shell script were in `pkl/Builtins/<name>/`, its bats test in `tests/shell/`, its single-Builtin
Cucumber feature in `features/`, and its Rust package test in `crates/scaffold-package-tests/tests/`. Adding, changing
or removing a Builtin touched several trees. Each shipped script also existed twice, under `.github/scripts/` and in the
Builtin's `assets/`, and `tests/shell/assets.bats` existed only to police the duplicate. `pkl project package pkl` zips
the whole `pkl/` tree, so tests placed inside it would have shipped in the package unless excluded.

## Decision

A Builtin's own tests live beside it in `pkl/Builtins/<name>/tests/`: the bats test of each Shell script it ships,
loading the shared `tests/shell/test_helper.bash`, and the Cucumber feature for a Builtin that has one to itself. A
script that belongs to no Builtin keeps its bats test in `tests/shell/`, and a feature shared by several Builtins or
covering the runner stays in `features/`. The Rust package tests stay under `crates/scaffold-package-tests/tests/`.
`mise run test:shell` runs `tests/shell` and `pkl/Builtins/*/tests`, and `crates/scaffold-features` discovers
`features/` and every `pkl/Builtins/<name>/tests/` folder that holds a feature file.

The Builtin asset is the only copy of a shipped script. This repository's `.github/scripts/` copy is rendered from it,
owned by `scaffold.pkl` and guarded by `check`; templated scripts are tested through that rendered copy, and
`assets.bats` is gone. Builtin tests never render into a consumer repository, and `pkl/PklProject` excludes `tests/**`
and `**/tests/**` from the package zip; the packaged baseline check and a package test fail if a test leaks into it.

This supersedes the location part of [ADR-0023](0023-test-the-ci-shell-scripts-with-bats.md), including its
`assets.bats` check. Its decision that the scripts are tested with bats, the shared helper, `mise run test:shell` and
the `Shell tests` check stands.

## Alternatives considered

- **Keep the tests in `tests/shell/` and `features/`.** Rejected in issue #445: a Builtin's template, script and tests
  sat trees apart, and `assets.bats` existed only to police the duplicate copy.
- **Symlink `.github/scripts/` to the Builtin assets.** Rejected in the answer on issue #446: render was chosen, keeping
  the owned rendered copies and `check` as the drift guard, with templated scripts tested through the rendered copy.
- **Exclude tests with `exclude = new Listing { ... }` in `pkl/PklProject`.** Rejected when issue #448 was validated: it
  replaces the default excludes and includes `PklProject` in the zip, while `exclude { ... }` appends to them.

## Consequences

- A Builtin's assets, bats tests and single-Builtin feature live in one folder, and a script has one source.
- Cross-Builtin features and Rust package tests stay where they were; the colocation stops at a Builtin's own tests.
- Consumers receive the same files as before: no rendered file changes and the frozen baseline reports no differences.
- The package zip omits every `tests/` folder, asserted by the packaged baseline check and `package_uri`.
- Editing or moving a moved test uses its path under `pkl/Builtins/<name>/tests/` in the docs that name it.

## Evidence

- Issues #445 (the parent), #446, #447, #448 and #449; pull requests #471, #482 and #483.
- [tests/shell/README.md](../../tests/shell/README.md), [features/README.md](../../features/README.md),
  [docs/workflow-layer.md](../workflow-layer.md#where-the-builtins-live).
- [`pkl/PklProject`](../../pkl/PklProject), [`mise.toml`](../../mise.toml),
  [`crates/scaffold-features/tests/features.rs`](../../crates/scaffold-features/tests/features.rs),
  [`crates/scaffold-package-tests/tests/package_uri.rs`](../../crates/scaffold-package-tests/tests/package_uri.rs),
  [`crates/scaffold-release/src/baseline/packaged.rs`](../../crates/scaffold-release/src/baseline/packaged.rs).
- [ADR-0023](0023-test-the-ci-shell-scripts-with-bats.md) (location superseded).
