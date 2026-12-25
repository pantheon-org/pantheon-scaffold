# ADR-0081: Keep CI tool config under .github/ and only the scaffold's own files under .scaffold/

- **Status:** Accepted
- **Date:** 2026-12-25
- **Provenance:** Decided by the owner on 2026-12-25, in the project chat, while reviewing
  [#884](https://github.com/pantheon-org/pantheon-scaffold/pull/884), which had moved these files under `.scaffold/`.

## Context

[#388](https://github.com/pantheon-org/pantheon-scaffold/issues/388) and
[#389](https://github.com/pantheon-org/pantheon-scaffold/issues/389) take tool configuration out of a consumer's repository
root. The files configure cargo-deny, hk, release-please, plumber, betterleaks and ctxharness, which run in CI and git
hooks. None of them is read by the scaffold itself.

## Decision

`.scaffold/` holds only the files that are the scaffold's own, such as its config, manifest and Presets. `deny.toml`,
`hk.shared.pkl`, the release-please config and manifest, and the plumber, betterleaks and ctxharness files are CI
configuration and live under `.github/`.

## Alternatives considered

- **Under `.scaffold/`.** Lost: none of these files is specific to the scaffold.
- **Under `.config/`.** Lost: the owner had already turned it down for consumer configuration.

## Consequences

- The plumber, betterleaks and ctxharness files drop their leading dot under `.github/`, as does the release-please
  manifest.
- Every tool is given the new path by a flag, an action input or an import, so a run typed by hand without it uses the
  tool's defaults.
- `hk.pkl`, `.rumdl.toml`, the mise files and `rust-toolchain.toml` stay at the root.
- A consumer's files move with the declared moves of
  [ADR-0074](0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md).

## Evidence

- [Moves.pkl](../../pkl/Moves.pkl), the declared moves.
- [adopting.md](../adopting.md), the Upgrading entries.
