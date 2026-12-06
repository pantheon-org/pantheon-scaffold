# ADR-0010: Let release-please own versions and changelog, and do not adopt git-cliff

- **Status:** Accepted
- **Date:** 2026-11-15
- **Provenance:** Inferred on 2026-12-06 from [release-process.md](../release-process.md) and [git-cliff-evaluation.md](../git-cliff-evaluation.md) (checked on 2026-11-25, issue #158). release-please was adopted in #125.

## Context

Releases were cut by pushing a tag by hand. The version, changelog, tag and draft release needed an owner. git-cliff was evaluated as an alternative.

## Decision

release-please owns the version, the changelog, the tag and the draft release. `release.yml` still builds, attests, verifies and publishes ([ADR-0009](0009-release-as-a-pre-release-and-promote-separately.md)). The shape is `draft`: release-please creates the draft and `release.yml` publishes it. Below 1.0.0 a breaking change bumps the minor. After a verified release `release-bump.yml` opens and merges `chore(pkl): start <next patch>`, because `pkl project package` refuses to build while `PklProject` holds a published version. The Monday auto-merge of the release pull request is off unless `RELEASE_AUTOMERGE_SCHEDULE` is `true`. These files are Builtins, rendered here by this repository's own `scaffold.pkl`.

git-cliff is **no-go for now**.

## Alternatives considered

- **git-cliff.** It covers 2 of release-please's 5 jobs (changelog and next version). The release pull request, the tag, the draft and the version-file edits would become scripts this package writes and tests. Three Builtins (`release-automerge`, `release-bump`, `pr-auto-rebase`) are built around release-please's branch and pull request. No repository has asked for another layout (YAGNI).
- **Reopen if** a repository needs a changelog layout release-please cannot produce, or no manifest file. The evaluation sketches the smallest shape: a `releaseTool` option, and a `content` file for `cliff.toml` ([ADR-0007](0007-render-builtin-templates-with-minijinja.md)).

## Consequences

- The release workflow contract in [adopting.md](../adopting.md) depends on release-please's branch name.
- `release.yml` and `release-please-config.json` stay hand-written here.

## Evidence

- [release-process.md](../release-process.md), [git-cliff-evaluation.md](../git-cliff-evaluation.md)
- #125, #133
