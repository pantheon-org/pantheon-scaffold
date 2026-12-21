# ADR-0058: Accept Refs only on a Feature or with the remaining criteria listed

- **Status:** Accepted
- **Date:** 2026-12-21
- **Provenance:** Decided by the repository owner on 2026-12-21, while planning #634 and its sub-issues; recorded in #635 and in the change that adds this file.

## Context

The `Pull Request Issue` check accepted any `Refs #N` as long as the description named an issue. `Refs` closes nothing, so a Task whose
whole pull request said `Refs` stayed open after its work merged: #531, #532, #572 and #588 did, and #634 collects the problem. The rule in
`.agents/rules/pull-requests.md` already said `Refs` is for a pull request that leaves part of the issue for later, but nothing held a
pull request to it. Whether work can remain is a property of the issue (its type) and of the pull request (what it says it leaves), and the
description alone shows only the second.

## Decision

`check-pr-issue.sh` accepts `Refs #N` only when #N is a `Feature`, read through the API with `issues: read`, or when the description has a
non-empty `Remaining:` line outside a comment. `options.prIssueRefs` sets what a miss does: `enforce` (the default) fails the check, `warn`
annotates and passes, `off` looks nothing up and drops the permission. An issue with no type warns and passes, `Refs OWNER/REPO#N` is not
checked, a number that does not exist fails, and any other lookup error exits 2. The template's starter line becomes `Closes #`, with a
comment naming the rule.

## Alternatives considered

- **Default `warn` for one release, then `enforce`.** The `prTemplate` precedent, and the softer path for consumers. The owner chose to
  enforce now: a warning nobody reads leaves the same issues open, and `warn` stays available to any repository that needs time.
- **Fail an issue with no type, or treat it as a Task.** Either would fail every consumer without issue types (a personal account, an
  organisation with no `Feature` type) under the `enforce` default, for a fact the author cannot change.
- **Look up `Refs OWNER/REPO#N` in the named repository.** The job's token reads only this repository, so a private one would fail on
  access rather than on the rule.
- **Judge `Refs` from the description alone, with no lookup.** It cannot tell a Feature from a Task, which is the distinction the rule
  rests on.

## Consequences

- A Task's pull request says `Closes`, so merging closes it, and the backlog's possibly shipped list (#636) has less to find.
- The check now depends on the API: a broken token or an outage blocks the required check (exit 2) instead of passing silently. The
  job gains `issues: read` unless the mode is `off`.
- Changing an issue's type does not re-run the check; editing the description does.
- It reaches consumers with `prIssue` on: an open pull request that says `Refs` for a Task fails at its next run. The upgrade note in
  `docs/adopting.md` gives the fix and the `warn` override, and the change carries `!`.
- Guarded by `pkl/Builtins/pr-issue/tests/check-pr-issue.bats` (every path, under bash 3.2), `crates/scaffold-package-tests/tests/pr_issue.rs`
  (the environment and permission per mode, the option error, `actionlint`) and `pkl/Builtins/pr-issue/tests/pr-issue.feature`.

## Evidence

- [docs/workflow-layer.md](../workflow-layer.md#the-refs-rule-enforce-warn-off), the rule and the option.
- [.agents/rules/pull-requests.md](../../.agents/rules/pull-requests.md), the rule for authors.
- [pkl/Builtins/pr-issue/assets/check-pr-issue.sh](../../pkl/Builtins/pr-issue/assets/check-pr-issue.sh), the check.
- #634, #635 and #636.
