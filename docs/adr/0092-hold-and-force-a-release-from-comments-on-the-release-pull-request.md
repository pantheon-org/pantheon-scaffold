# ADR-0092: Hold and force a release from comments on the release pull request

- **Status:** Accepted
- **Date:** 2026-12-27
- **Provenance:** Decided in the change that adds this file. The owner asked for `/pause`, `/resume` and `/release` comment commands (#986); the hold label and the check are the implementation chosen in the change.

## Context

With `releaseAutomerge = "always"` the Monday run merges the release pull request once its checks pass. The only ways to stop it were to turn the pull request into a draft or to disable the workflow, and releasing early meant finding the workflow and running it. The owner wants to do both from a comment, often from a phone.

## Decision

A `release-paused` label on the release pull request holds the release, and `/pause`, `/resume` and `/release` comments from a person with write access add the label, remove it, and run `release-automerge.sh` at once. The script skips a held pull request, and a `Release hold` check fails while it is held, so a ruleset that requires the check blocks the merge button. All three come with the `release-automerge` Builtin.

## Alternatives considered

- Turning the release pull request into a draft as the hold: it stops both the script and the button without a ruleset, but this repository's rule is that no pull request is left in draft, the change needs GraphQL, and a draft says nothing about why.
- An opt-in option: not chosen, so that a repository whose Monday merge is on by default gets a way to hold it.

## Consequences

The hold covers the open release pull request only: publishing and promotion of a merged release go on, and the next release pull request starts unheld. The merge button is blocked only where the ruleset requires `Release hold`; `check-rulesets.sh` warns when the ruleset files do not. The commands are read only from a team member with write access, so a person whose organisation membership GitHub does not report as such is ignored. `release-automerge.sh` also no longer picks a release branch that lives in a fork.

## Evidence

- `pkl/Builtins/release-automerge/Builtin.pkl`
- `pkl/Builtins/release-automerge/tests/release-command.bats` and `release-automerge.bats`
- [docs/release-process.md](../release-process.md)
- #986, #987, #988, #989, #990
