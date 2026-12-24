# ADR-0069: Keep installing the secret scanners by pinned download

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Recommended by the Spike [#515](https://github.com/pantheon-org/pantheon-scaffold/issues/515) in the change that adds this file. thoroc accepted it on 2026-12-24 in the project thread.

## Context

`secret-scan.yml` downloads betterleaks and kingfisher from their GitHub releases and checks each archive against a SHA-256 in `pkl/Tools.pkl`. A 504 from GitHub failed one such download, and a consumer's owned `.mise.toml` already pins betterleaks for the pre-commit step, so #515 asked whether mise should install the scanners in CI too.

## Decision

The `secrets` Builtin keeps installing both scanners in the workflow, from the pinned URL and digest, with its own retries. Workflow tool installation does not move to `.mise.toml` or to a CI-only mise config.

## Alternatives considered

Measured with mise 2026.10.25 on linux-x64, in scratch folders with betterleaks 1.10.1 and kingfisher 2.20.0.

- **The scanners in `.mise.toml`, installed by `jdx/mise-action`.** It works: `mise lock` resolves both tools for `linux-x64`, `linux-arm64` and `macos-arm64` under `minimum_release_age = "7d"`, records cosign provenance for betterleaks and GitHub attestations for kingfisher, and its linux-x64 checksums equal the digests in `Tools.pkl`. A cold `mise install --locked` took 3 seconds. It lost for these reasons:
  - It does not remove the failure. The archives are the same GitHub release assets; a forced 504 was tried 4 times over about 3 seconds and then failed, as the curl step does. A cold install also asks `mise-versions.jdx.dev` for release and attestation data and downloads betterleaks' checksum and signature files.
  - The digest that the gate trusts would move from an owned workflow, which `check` holds to the render, into `mise.lock`, which belongs to the repository and which `check` does not compare.
  - `mise install` runs the `postinstall` hook of the checked-out `.mise.toml`, and with `CI=true` it does so for a config nobody trusted. The job already runs scripts from the checkout, so this adds no permission, but it adds a second way in, plus a third-party action.
  - kingfisher would become a new entry in every consumer's `.mise.toml` and `mise.lock`. In a test with a stale lock, `mise install --locked` failed with `betterleaks@1.10.1 is not in the lockfile`.
- **A CI-only `mise.ci.toml`, read with `MISE_ENV=ci`.** It keeps the scanners out of developer installs and locks into its own `mise.ci.lock`, but that is a second config and lockfile for every consumer, with the objections above.
- **`lazy = true` in `.mise.toml`.** A plain `mise install` skips the tools and a stale lock only warns, but the lock still has to carry them for the job that installs them, with the objections above.

## Consequences

The version of each scanner stays in `pkl/Tools.pkl` and its digest is bumped with it by hand. A download can still fail when GitHub is down for longer than the retries. What mise would have added is left out: provenance checks at lock time and `mise-action`'s cache, which skips the download on a cache hit. `agnix.yml`, `cargo-deny` (`cargo install`), `aislop` and `ctxharness` (`npx`) stay as they are; this Spike did not measure them. If downloads keep failing with the retries in place, caching the verified archive is the next thing to weigh, and it needs no mise.

## Evidence

[#515](https://github.com/pantheon-org/pantheon-scaffold/issues/515) holds the commands and output. The install steps are in [the secrets Builtin](../../pkl/Builtins/secrets/Builtin.pkl), tested by [tool-download.bats](../../tests/shell/tool-download.bats); the retries came with #514.
