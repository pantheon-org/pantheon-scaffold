# ADR-0026: Require a pull request to name an issue, in the description and in the branch

- **Status:** Proposed
- **Date:** 2026-12-14
- **Provenance:** The repository owner asked for the rule, to hold locally and on GitHub, and chose to build it as an opt-in Builtin rather
  than a one-repository gate. The mechanism, the exemptions and the branch convention are the proposal in the change that adds this file.

## Context

The repository's own rule was the opposite: a pull request that has no issue ends without the `Refs #N` line
([pull-requests.md](../../.agents/rules/pull-requests.md)). Nothing checked it, so a change's reason could exist only in the description of
a pull request, nowhere an issue tracker searches.

GitHub has no branch ruleset rule for a linked issue: the available rules are `pull_request`, `required_status_checks`, `required_signatures`,
`deletion`, `non_fast_forward`, `creation` and `update`, and none reads the issue tracker. The only gate is a job that fails, made a required
status check. GitHub also does not record `Refs #N` as a link: `closingIssuesReferences`, and the linked-issue sidebar it feeds, hold only the
closing keywords `Closes`, `Fixes` and `Resolves`, so a gate built on GitHub's own linked issues would forbid the `Refs #N` line the rule
requires for a pull request that is one part of an issue.

A git hook cannot see a pull request: it runs before one exists. A required check must always report, so it cannot sit in a workflow with a
`paths` filter, which is why `ci.yml`'s jobs cannot be required and why amending `ci.yml` with a Preset was not an option.

## Decision

A pull request names the issue it serves, and `options.prIssue` (off by default) renders the two halves of that one rule: a `Pull Request
Issue` job that fails when the description names no issue, which a repository requires in its ruleset, and an `hk` pre-push step that fails a
push from a branch whose name carries no issue. The check reads the description rather than GitHub's linked issues, accepts `Closes #N` and
`Refs #N`, ignores HTML comments and the pull request's own number, and exempts a pull request an app opened and one carrying the
`no-issue-needed` label.

## Alternatives considered

- **GitHub's linked issues (`closingIssuesReferences`, GraphQL or `gh pr view --json`).** Rejected: only closing keywords count, so it would
  require `Closes` on every pull request and close the issue on a partial one, and it hides a reference from a commit message that the rule
  cannot see anyway.
- **An existing action or bot (OctoGuide's `pr-linked-issue`, `github-action-check-linked-issues`).** Rejected: a third-party trust surface
  and often a token on every pull request, where the repository's pattern for a payload-only gate (`conventional-commits.yml`) is an inline
  check that reads nothing else.
- **Enforcement in CI only, with no local half.** Rejected: the issue would be named after the code was written, which is the order the rule
  exists to reverse.
- **A Preset that amends `ci.yml`.** Rejected: `ci.yml` is skipped on a Markdown-only pull request, so a required check there blocks a
  documentation pull request forever.
- **A rule and template change only.** Rejected: it is not enforcement; this repository's convention was already written down and unguarded.

## Consequences

The check reads the repository's own data, so a change that needs no issue needs the `no-issue-needed` label, which is created by hand: the
label file is `pantheon-adr`'s byte for byte, and the docs check's `docs-not-needed` label is created the same way. A link made by hand from
the pull request's sidebar fires no `pull_request` event, so the check stays red until the description is edited or the job is re-run; the
rule says the reference goes in the description, which is the form the gate can see.

The branch convention is a new obligation on the person, and a branch named before the issue existed is rejected at the first push and renamed
with `git branch --move`. The pre-push step only runs where `hk install` has run, so a clone without hooks has the CI half only.

Applying it to a repository that already requires `protect-main.json` means editing the applied ruleset, because an import is create-only. The
required check is the check's context: renaming the job means renaming it in `protect-main.json` too, which
`crates/scaffold-package-tests/tests/rulesets.rs` fails on. This repository's own render is the only baseline configuration that changes, because
the option is off by default.

## Evidence

- [workflow-layer.md](../workflow-layer.md#the-pr-issue-builtin): what the gate and the hook do, and what is not covered.
- [feature-toggles.md](../feature-toggles.md): the option, beside `rulesets` and `pages`.
- [pull-requests.md](../../.agents/rules/pull-requests.md): the rule the gate enforces.
- `pkl/Builtins/pr-issue/`, `.github/workflows/pr-issue.yml`, `.github/scripts/check-pr-issue.sh` and
  `.github/scripts/check-branch-issue.sh`.
- `crates/scaffold-package-tests/tests/pr_issue.rs`, `pkl/Builtins/pr-issue/tests/check-pr-issue.bats`, `pkl/Builtins/pr-issue/tests/check-branch-issue.bats` and
  `pkl/Builtins/pr-issue/tests/pr-issue.feature`.
- [.github/rulesets/README.md](../../.github/rulesets/README.md): `Pull Request Issue` among the required checks, and how to add it to an
  applied ruleset.
