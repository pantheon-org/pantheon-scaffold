# ADR-0012: Verify release provenance before `upgrade` writes anything

- **Status:** Accepted
- **Date:** 2026-11-07
- **Provenance:** Inferred on 2026-12-06 from [runner-upgrade.md](../runner-upgrade.md). `upgrade` landed in #10 and was ported to Rust in #84.
- **Legacy refs:** decisions 45, 78

## Context

`upgrade` moves a repository's pins to a new package and runner version, so whatever it downloads decides what code the repository will run.

## Decision

`upgrade` downloads the release's `checksums.txt` and runs `gh attestation verify` on that exact file before it changes anything. It reads the package metadata checksum from it, then rewrites in one step the `amends` line, every import of the package in `scaffold.pkl` and in Presets, and the runner pin in `.mise.toml`. It evaluates the config as it will read, with its Presets, before `mise` runs. It then runs `mise install` and `mise lock`, checks the runner's lock entries, and renders with the new runner. Any failure before the final render puts every file back. It never passes `--force` on to the render, because that would also overwrite hand edits. Pin locations live in `crates/scaffold-core/src/pins.rs` only.

## Alternatives considered

None recorded.

## Consequences

- It needs `mise` and the `gh` CLI. Whether consumer CI images have `gh` was meant for a Security review that did not happen; that is a recorded accepted risk (decision 78).
- `PANTHEON_SCAFFOLD_RELEASE_BASE` redirects the download for tests and mirrors, and the attestation is still checked against the repository.
- `init` and `migrate` pin a release the same way.

## Evidence

- [runner-upgrade.md](../runner-upgrade.md), [runner-install.md](../runner-install.md), [release-process.md](../release-process.md)
- #10, #84, #98
