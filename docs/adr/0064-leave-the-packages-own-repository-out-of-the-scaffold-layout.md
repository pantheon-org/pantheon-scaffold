# ADR-0064: Leave the package's own repository out of the .scaffold layout

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Decided by the owner on 2026-12-23, in the project chat, after #770 had moved this repository's own config and
  Presets under `.scaffold/`: the layout of [ADR-0062](0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)
  is for consumer repositories. The owner then chose how the runner tells the two apart. #742 was closed as not planned in favour of
  [#776](https://github.com/pantheon-org/pantheon-scaffold/issues/776).

## Context

ADR-0062 retires a consumer's root `scaffold.pkl`, root `presets/` and `.pkl-gen/manifest.json`, moves them on `render` and fails
`check` on them, and said this repository would move its own files first. This repository is not a consumer: it holds the package and
renders itself from it, and its own folders are to be reworked on their own terms (#776). The runner needs a rule that leaves it alone
and still treats the temporary repositories of the feature tests and fixtures as consumers, because those copy a config into an empty
repository and amend this checkout's package from outside their own root.

## Decision

The `.scaffold` layout is not enforced on the package's own repository: a repository whose config amends a `Config.pkl` that lies inside
the same repository root, in a folder that holds the package's `PklProject`. For it, `render` moves nothing, no run warns about a retired
path, and `check` does not fail on one. Every other repository is a consumer and gets the layout of ADR-0062. This supersedes the
paragraph of ADR-0062 that said this repository moves its own files first; the rest of ADR-0062 stands.

## Alternatives considered

- **An explicit option in this repository's config that turns the layout off.** Lost: the owner chose a rule the runner can see without
  a new option.
- **Any config whose `amends` line is not a `package://` URI.** Lost: every feature test and fixture amends a local copy of the package,
  so the move and the check could only be tested against a published release.
- **Move this repository under `.scaffold/` as well (#742).** Lost: the layout is for consumers, and this repository's folders are
  reworked by #776.

## Consequences

- This repository keeps `scaffold.pkl`, `presets/` and `.pkl-gen/manifest.json` where they are until #776 decides otherwise.
- The rule follows the package's `PklProject`, not the folder name, so it still holds when #776 renames `pkl/` to `packages/`.
- Another repository that develops the package locally, with the package inside its own root, is left alone too. Accepted: that is the
  package's own working copy, not a consumer.
- The feature tests and fixtures still count as consumers, so the move, the warning and the check are tested black-box.

## Evidence

- [ADR-0062](0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md).
- [#620](https://github.com/pantheon-org/pantheon-scaffold/issues/620), [#742](https://github.com/pantheon-org/pantheon-scaffold/issues/742)
  and [#776](https://github.com/pantheon-org/pantheon-scaffold/issues/776).
