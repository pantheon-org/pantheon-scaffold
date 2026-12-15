# ADR-0033: Require a consumer-impact answer on issues and pull requests

- **Status:** Accepted
- **Date:** 2026-12-15
- **Provenance:** Decided by thoroc in the project thread on 2026-12-15, after an audit found 16 of 45 open issues
  that would change consumers with no plan for the ones on the old shape. thoroc chose the rule, the forms and the
  CI checks together. Tracked by #399.

## Context

The package renders files into consumer repositories, and a release can move, rename or remove one, change a
default or add a failing check. The runner deletes an owned orphan but never moves a seed (#394), `check` compares
only the owned files the contract renders, and the upgrade pull request body is fixed text. A consumer on the old
shape is therefore not told, not held to the new one, and not moved. Nothing asked the question when the change was
filed or reviewed: 16 of the 45 open issues on 2026-12-15 reached consumers without saying how.

## Decision

Every change that reaches consumers ships with enforcement, a warning and a migration path
([consumer-impact.md](../../.agents/rules/consumer-impact.md)). The question is asked in two places, and each fails
when it is unanswered:

- an open `Bug`, `Feature` or `Task` issue has a `## Consumer impact` section, which `scaffold-release backlog check`
  requires, on a schedule and whenever an issue is opened, edited or reopened;
- a pull request that changes `pkl/` or the runner's source has a `Consumer-Impact:` line in its description, which
  the `Consumer impact` job requires.

The enhancement and bug forms of the `issue-forms` Builtin carry the section as a required field.

## Alternatives considered

- A rule and the issue skill only. Rejected by thoroc: an agent reads a rule, but a person or a bot filing quickly
  does not, and nothing would fail.
- Holding the 16 issues as updated and adding nothing. Rejected: the next issue would be in the same state.

## Consequences

- Every open `Bug`, `Feature` and `Task` issue needs the section, so the 29 issues that do not reach consumers were
  given a `None:` answer when this landed.
- The checks see an answer, not its truth; review judges the answer.
- The `Consumer impact` job is not a required check yet. It joins `.github/rulesets/protect-main.json` once it has
  reported cleanly on a few pull requests, as `Docs drift` does.
- Consumers' issue forms gain a required Consumer impact field on their next upgrade. Their own checks are unchanged:
  `backlog.yml` and `ci.yml` are this repository's.

## Evidence

- [consumer-impact.md](../../.agents/rules/consumer-impact.md)
- `crates/scaffold-release/src/backlog.rs` (`has_impact`, `problems`)
- `.github/scripts/check-consumer-impact.sh` and `tests/shell/check-consumer-impact.bats`
- `pkl/Builtins/issue-forms/assets/enhancement.yml.j2`, `bug_report.yml.j2`
- #394, #399
