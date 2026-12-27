# ADR-0089: Give the package's own repository the consumers' manifest path and config name

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** Asked for by the owner on 2026-12-26 in the project chat: the two layouts make the repository harder to follow for
  collaborators, and the owner agreed to move the manifest ([#938](https://github.com/pantheon-org/pantheon-scaffold/issues/938)) and
  to rename the config ([#939](https://github.com/pantheon-org/pantheon-scaffold/issues/939)). The owner accepted this record on
  2026-12-27 in the project chat.

## Context

[ADR-0064](0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md) kept this repository's `scaffold.pkl`, `presets/` and
`.pkl-gen/manifest.json` where they were. A consumer keeps its manifest at `.scaffold/manifest.json` and its config at
`.scaffold/config.pkl` or `.scaffold.pkl`, so a collaborator had two layouts to learn.

## Decision

This repository keeps its manifest at `.scaffold/manifest.json` and its config at `.scaffold.pkl`. The runner writes one manifest path
for every repository. It still moves and fails nothing else in the package's own repository, as ADR-0064 says. Once accepted, this
supersedes what ADR-0064 says about the manifest and the name of the config; the rest of ADR-0064 stands.

## Alternatives considered

- **`.scaffold/config.pkl` for this repository's config.** Lost: the owner chose to keep the config at the root.
- **Keep both files where they were.** Lost: the difference from a consumer's layout is what the owner asked to remove.

## Consequences

- The manifest is under `.scaffold/*`, which the agent policy flags, so a pull request that changes it needs a person's approval, as in
  a consumer.
- This repository's `.scaffold/agent-policy.conf` names `.scaffold.pkl`, so the config stays flagged.
- `presets/` moves with [#776](https://github.com/pantheon-org/pantheon-scaffold/issues/776).
- `.pkl-gen/` holds only the runner's lock, stage and cache, none of them tracked.

## Evidence

- `crates/scaffold-cli/tests/layout.rs`: the package's own repository writes `.scaffold/manifest.json` and moves no other file.
- `crates/scaffold-package-tests/tests/own_repository.rs`.
