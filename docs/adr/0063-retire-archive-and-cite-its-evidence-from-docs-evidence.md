# ADR-0063: Retire archive/ and cite its evidence from docs/evidence.md

- **Status:** Accepted
- **Date:** 2026-12-22
- **Provenance:** Decided by the owner on 22-12-2026, answering the questions of #416 and #419 in a working session on #418; recorded on #416 and #419.

## Context

The refocus of 10-11-2026 moved the release proof, the spikes and the governance code into `archive/` (#64, commit `f19b133`), 227 files that nothing runs. Living docs still link into the folder, and three tools carry an exemption for it: the links check, aislop and the package tests. #418 removes the folder from `main`. Two things had to be decided first: where the evidence is cited from once the folder is gone (#416), and whether the rumdl Builtin, which renders `archive/**` into every consumer's `.rumdl.toml`, keeps that exclusion (#419). The tag `pre-refocus` was expected to hold the files, but it predates the move: it has none of the `archive/` paths, and `archive/README.md` was written in the move itself.

## Decision

`archive/` is deleted from `main`. Git history keeps every file, and [docs/evidence.md](../evidence.md) is the one page living docs cite for it. Each row of that page links the file at its `archive/` path on the last `main` commit that still has the folder, and, where one exists, the path it was moved from at the tag `pre-refocus`.

The rumdl and renovate Builtins stop rendering `archive/**` for consumers. That change reaches every consumer, so it ships on its own in #754, after the folder is deleted here.

These records keep their wording, as [docs.md](../../.agents/rules/docs.md) asks of dated records: [refocus-2026-11-10.md](../refocus-2026-11-10.md), [ts-tooling-rust-port.md](../ts-tooling-rust-port.md), [ts-tooling-test-mapping.md](../ts-tooling-test-mapping.md), [runner-file-sort.md](../runner-file-sort.md) and [ADR-0002](0002-define-pantheon-ci-cd-as-pkl-builtins.md). A link in them that the deletion breaks points at the kept commit instead.

## Alternatives considered

The reasons below are the ones given when the questions were put to the owner.

- **Each living doc links straight to the file on GitHub.** Lost: the long URLs would be spread over a dozen pages, with no one place that says what the archive held.
- **Link the files at their `pre-refocus` paths only.** Lost: the tag has none of the `archive/` paths, `archive/README.md` has no copy there, and files edited after the move would show their older text.
- **Push a new tag, `archive-final`, on the last commit with the folder.** Lost: a `main` commit already never moves, so a tag would be one more ref to keep with nothing gained.
- **Keep `archive/**` in the rumdl Builtin as a generic default.** This was the recommendation put to the owner: it reaches no consumer. The owner chose to drop it; no further reason is recorded.

## Consequences

- Living docs and the agent instructions no longer describe a folder that is not there, and the links check, aislop and the package tests lose their exemption for it.
- An archived script cannot be run from the kept commit, because the move broke its relative paths; [docs/evidence.md](../evidence.md) says to check out `pre-refocus` instead.
- Until #754 lands, this repository's rendered `.rumdl.toml` and `.github/renovate.json5` still name `archive/**`, which matches nothing.
- Dropping the exclusion is breaking for a consumer with its own `archive/`: rumdl lints the Markdown there and Renovate updates the manifests there. #754 carries the Upgrading entry and the Preset that restores it.

## Evidence

- #416, #417, #419 and #426, sub-issues of #418; #754 carries the Builtin change.
- [docs/evidence.md](../evidence.md), built from the renames of `f19b133`.
- The move into `archive/`: #64.
