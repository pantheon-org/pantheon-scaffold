# ADR-0020: Leave Builtins out with `options.without`, and fail when one that is needed is left out

- **Status:** Proposed
- **Date:** 2026-11-13
- **Provenance:** Inferred on 2026-12-06 from the commit messages of #117, [adopting.md](../adopting.md) and [workflow-layer.md](../workflow-layer.md). The owner merged the change; the reasoning below is the commit's.

## Context

The aggregators rendered every Builtin. A repository that does not want one (the four `pantheon-*` repositories differ in which they use) had no way to say so, and a [Preset](0006-customise-builtins-with-presets.md) can amend a Builtin but not remove one.

## Decision

`options.without` lists Builtins to leave out, by their folder name under `pkl/Builtins/`. The registry of names, the table of hard requirements and the `Present` class live in `pkl/Presence.pkl`.

- The aggregators skip a left-out Builtin and keep the order of the rest. With `without` empty the render is unchanged: the 55 baseline configurations of the time compared identical.
- `options.ecosystem` leaves Builtins out the same way (`rust-ci`, `rust-toolchain` and `cargo-deny` for a repository that is not Rust).
- It affects only the aggregators. A single Builtin function renders whatever it is given, and a toggle (`skills`, `binary`, `compositeAction`) stays inside its Builtins.
- An unknown, empty or repeated name is an error that lists the Builtins.
- A hard requirement is an error that names both Builtins and the way out: `commit-types` needs `conventional-commits`, and `rust-ci` needs `rust-toolchain` and `cargo-deny`, each confirmed in code. `mise` and `hk` are deliberately not on the list, because a repository can supply `.mise.toml` and `hk.pkl` itself.
- Files that stay read what is left out, so text that names another Builtin appears only when it is true (templates, [ADR-0007](0007-render-builtin-templates-with-minijinja.md); #121).
- `amendWorkflow` and `amendFile` say, when a Preset names a Builtin that `without` left out, that `without` may be the reason.

## Alternatives considered

None recorded. The commit notes that a Preset cannot remove a Builtin, which is why `without` exists.

## Consequences

- Breaking (`feat!`): `toolingFiles` and `workflowFiles` take `options`, because skipping needs it. `init` writes the new call, and this repository, the fixtures and the docs followed.
- In an adopted repository, leaving a Builtin out is a render like any other: its owned files are deleted when tracked, unedited and the tree is clean ([ADR-0008](0008-classify-files-and-guard-writes-and-deletes.md)); a seeded file is never deleted, so a seeded `hk.pkl` can be left importing a file that is gone; `mise.lock` is not touched, so `mise lock` is run afterwards.
- A list of Builtin names is now part of the public surface: renaming a folder under `pkl/Builtins/` is a breaking change.

## Evidence

- [adopting.md](../adopting.md#leaving-builtins-out-optionswithout), [workflow-layer.md](../workflow-layer.md), [feature-toggles.md](../feature-toggles.md)
- #117, #121; `crates/scaffold-package-tests/tests/presence.rs`, `features/without.feature`
