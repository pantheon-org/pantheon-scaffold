# ADR-0056: Dry-run the release build on the release pull request in every repository with a binary

- **Status:** Proposed
- **Date:** 2026-12-20
- **Provenance:** Asked for by thoroc on 2026-12-18 and 2026-12-20 in the thread for [#583](https://github.com/pantheon-org/pantheon-scaffold/issues/583) and [#584](https://github.com/pantheon-org/pantheon-scaffold/issues/584) ("expose how this is working as a built-in for consumer repositories", "let's address 584"). The design is the recommendation of the session that wrote it; the owner has not yet accepted it.

## Context

[ADR-0050](0050-build-release-binaries-on-the-release-pull-request-not-on-every-pull-request.md) moved this repository's release binary builds off ordinary pull requests and onto the release pull request, so a build that breaks is found before the tag. A consumer with a binary has the other half only: the `release` Builtin renders cargo-dist with `pr-run-mode = "skip"`, so its pull requests build nothing, and nothing builds the binaries before the tag either. A target that does not build shows up after the tag is pushed, and the version is burned.

## Decision

A repository with a binary gets `.github/workflows/release-dry-run.yml` from the `release` Builtin, on by default and switched by `options.releaseDryRun` (which follows `binary`). On the release-please pull request, and on no other pull request, a `plan` job runs `dist plan` and a build job runs `dist build --artifacts=local` for every artifact of the matrix it returns (`ci.github.artifacts_matrix`, the one the generated `release.yml` builds from). The matrix carries the runner, the extra packages and the arguments of each artifact, so every target builds the same way whatever its operating system, and a target added to `dist-workspace.toml` is built with no change to the workflow. The workflow holds `contents: read`, no secret, uploads and attests nothing, and creates no tag or release.

## Alternatives considered

- **`pr-run-mode = "upload"` in `dist-workspace.toml`.** cargo-dist's own switch builds every pull request, which is the cost ADR-0050 removed, and cannot be limited to the release pull request.
- **A hand-written target list in the workflow.** It duplicates `dist-workspace.toml`, builds a cross target on a runner without its tools (`dist build` stops on a missing `cargo-zigbuild`), and needs a change for every new target.
- **Dispatch the release workflow by hand on the release branch (the step in `docs/release-process.md`).** Nothing makes anyone do it; the pull request goes green without it.
- **An opt-in option.** A repository that does not know the option would keep burning versions; on by default it matches how `dist-check` was added.

## Consequences

A consumer's release pull request now runs a build that never ran on a pull request, so it can go red on the first release after the upgrade, which is the point. `upgrade` writes the workflow and `check` exits 4 until it is committed; `releaseDryRun = false` removes it. The workflow needs the `dist` profile in `Cargo.toml` and a `dist-workspace.toml` in step with `release.yml`. The matrix comes from `dist plan` at the pinned cargo-dist version, so a cargo-dist bump can change what it builds, which is what the release would build too. It is not a required check: a skipped job is neutral.

## Evidence

[#584](https://github.com/pantheon-org/pantheon-scaffold/issues/584); [workflow-layer.md](../workflow-layer.md#the-release-dry-run); [adopting.md](../adopting.md#upgrading); `pkl/Builtins/release/Builtin.pkl`; `pkl/Builtins/release/tests/release-dry-run.feature`; `crates/scaffold-package-tests/tests/presence.rs`.
