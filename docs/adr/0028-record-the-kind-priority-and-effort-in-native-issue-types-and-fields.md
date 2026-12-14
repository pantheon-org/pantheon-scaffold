# ADR-0028: Record the kind, priority and effort in native issue types and fields

- **Status:** Accepted
- **Date:** 2026-12-14
- **Provenance:** Decided by the owner in the session that adds this file, for issue #340: "retire the existing overlapping label and create custom Types where possible". Supersedes [ADR-0025](0025-rate-open-issues-with-priority-and-effort-labels.md).

## Context

The tracker records three facts about an issue — what kind of work it is, how urgent it is and how
large it is — and the organisation's GitHub account already has a native place for each: issue types
(`Bug`, `Feature`, `Task`) and the issue fields `Priority` (`Urgent`, `High`, `Medium`, `Low`) and
`Effort` (`High`, `Medium`, `Low`).

Instead, the repository copied all three into labels: `bug`, `enhancement`, `documentation`,
`question`, `priority: now|next|later` and `effort: small|half-day|days`, declared in the
`sync-labels` Builtin so every consumer got them too. On 2026-12-14 the tracker held 86 issues: 12
carried a type, 1 carried a `Priority` value, and none carried an `Effort` value, while the labels
carried 58 `enhancement`, 25 `priority: later` and 21 `effort: days`.

A label and a field holding the same fact have two owners, and nothing fails when they disagree. The
native fields also reach every project, search and chart the account has, which the labels never do.

## Decision

The type is the kind, and the two fields are the axes. The ten overlapping labels are retired:
`sync-labels` deletes them from every repository it runs in, and `backlog check` reports one that
comes back.

The account defines six issue types: `Bug`, `Feature` and `Task` from GitHub's defaults, and
`Spike`, `Documentation` and `Question` created for the five forms. Each form sets its type with the
`type:` key. `Bug`, `Feature` and `Task` exist in every account; the other three are account
settings, declared in [`.github/issue-types/types.json`](../../.github/issue-types/types.json) and
applied by hand or by `.github/scripts/apply-issue-types.sh`, because GitHub has no importer for
them.

`Priority` carries `now`→`Urgent`, `next`→`High`, `later`→`Low`; `Effort` carries
`small`→`Low`, `half-day`→`Medium`, `days`→`High`. `Medium` priority has no label it came from and is
available to a later reader. The order stays derived: priority, then effort, then age.

`scaffold-release backlog` reads the type and both fields over GraphQL, because `gh issue list`
cannot read an issue field, and fails when an open issue has no type or is missing either field.

## Alternatives considered

- **Keep the labels, and write the fields from them.** It was not chosen because it keeps two owners
  for one fact and needs a job to reconcile them; the drift it produces is the problem being fixed.
- **Map the five forms onto the three default types**, sending `Spike`, `Documentation` and
  `Question` to `Task`. It was not chosen because the owner asked for custom types where the account
  allows them, and losing three of five kinds to one type costs the filter its meaning.
- **A GitHub Project with the fields.** It was not chosen for the reason [ADR-0025](0025-rate-open-issues-with-priority-and-effort-labels.md)
  gives: a Project is state no file in this repository can create, diff or check.

## Consequences

- The type list and the two fields are account settings, so a file cannot apply them everywhere: the
  repository keeps the declaration, the script and the drift it reports, and a fresh account needs
  the steps in [`.github/issue-types/README.md`](../../.github/issue-types/README.md).
- Creating a type needs `admin:org` on an organisation owner's token. The token this work started
  with had `repo`, `gist` and `read:org`, so the three custom types are created by the owner, not by
  CI.
- A repository in another account keeps `Task` for `Spike`, `Documentation` and `Question` unless it
  creates them. The forms still open; the type is simply not set.
- `gh` has no flag for an issue field, so every path that sets one — the skill, the docs, the
  migration — carries a GraphQL call. Reading them back is the only way to know the call landed.
- `backlog check` now fails an open issue with no type and one that still carries a retired label, so
  a migration that leaves either behind is visible.
- The labels stay in `labels.retired.txt` so a repository that upgrades deletes them once; the file
  is small, permanent and harmless after that.

## Evidence

- [issue-types/types.json](../../.github/issue-types/types.json), the six types and the two fields.
- [`.github/scripts/apply-issue-types.sh`](../../.github/scripts/apply-issue-types.sh) and its bats test.
- `pkl/Builtins/issue-forms/assets/`, each form's `type:`.
- `pkl/Builtins/sync-labels/assets/labels.retired.txt`, the ten retired labels.
- [triage.md](../../.agents/rules/triage.md), [issues.md](../issues.md), and the `issue` skill.
- `crates/scaffold-release/src/backlog.rs` and its tests.
- #340.
