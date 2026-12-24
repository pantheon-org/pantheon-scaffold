# ADR-0072: Gate the backlog page on the native issue Status

- **Status:** Accepted
- **Date:** 2026-12-22
- **Provenance:** Decided by the owner on 2026-12-22: the request filed as
  [#757](https://github.com/pantheon-org/pantheon-scaffold/issues/757), and the plan the owner accepted in the project chat after a
  three-lens review, with its decisions on how the page follows a review, where a consumer is warned, the flag's shape and one pull
  request.

## Context

[ADR-0060](0060-review-new-issues-and-rank-only-issues-a-review-marked-ready.md) gated the backlog page on an organisation issue field,
`Readiness`, because GitHub reserves the field name `Status`. GitHub's issues also carry a native Status of their own, with options
such as Backlog, Todo, In progress and Done, and that is the one people see and move on the issue page. The two drifted: #742 read
`Readiness: Ready` while its Status still read Backlog, so the issue looked unplanned to a person and ranked to the page. The owner asked
for the Status to drive the page instead. A spike run on the pull request showed that a workflow token with `issues: write` can read the
repository's statuses and set an issue's Status over GraphQL, with no field id to configure. Each status belongs to one of six fixed
categories (`backlog`, `planned`, `started`, `completed`, `not_planned`, `duplicate`), while its name can be renamed by the repository.

## Decision

The backlog page ranks an open issue only when its native Status is in the `planned` or `started` category, when the repository asks for
the gate; otherwise the issue waits under "Needs review". The category decides, not the status's name. The gate is the `--gate status`
flag of `backlog render`, `publish` and `check`, which `options.backlogGate = "status"` turns on.

The `issue-review` Builtin moves a passing issue whose author has write access from a `backlog` category Status, or none, to the
repository's first `planned` status, and never moves an issue a person has already moved on. It needs no field id. When the review is
on, the backlog-issue workflow also runs when an `Issue review` run completes, because a Status set with the workflow's own token starts
no other workflow.

The field gate stays for now, deprecated: `--readiness`, `options.backlogReadiness` and `issueReview.fieldId` still work. The contract
lists the deprecated options a consumer sets, and `check` and `render` warn about each with the replacement; `--strict` does not fail on
them in this release. `backlog migrate-status --from <field>` moves the issues the field marks `Ready` to the planned Status, as a dry
run until `--apply`.

## Alternatives considered

- Keep both, and let the review set the Status as well as the field: lost because two records of one fact drift again, which is the
  failure that started this.
- Accept the nightly run as the page's lag: lost because a reviewed issue would stay off the page for up to a day, the complaint behind
  #742.
- Dispatch the page from the review job: lost for the reason ADR-0060 gives, that it adds `actions: write` to the job that writes to
  the tracker.
- Warn only at run time, in `backlog publish`: lost because a run-time warning never reaches `check` or `--strict`, so the consumer
  impact rule's enforcement point would be unmet.
- Fail `--strict` on the field gate at once: lost because it removes the warning period a consumer gets before the old shape fails.
- Reuse `--readiness Status` for the new gate: lost because one flag would carry two rules, and would be left with one value once the
  field gate is retired.
- Two pull requests, the gate first: lost because the gate is only useful with the review that sets the Status, as ADR-0060 found.

## Consequences

- A person and the page now read the same record: an issue moved to Todo by hand ranks, and one moved back to Backlog stops.
- A renamed status still works, because the gate reads the category. A repository whose issue statuses are turned off leaves every issue
  waiting, and every gated command warns when no issue carries a Status.
- A Status a person changes by hand reaches the page at the next issue event or the nightly run; one the review sets arrives when the
  review completes. Revisit if an issue reports a hand-set Todo missing from the ranked list for more than a day.
- The backlog-issue workflow gains a `workflow_run` trigger, which zizmor flags; it is ignored with the reason that the workflow runs
  from `main` and checks out no pull request code.
- The deprecated field gate is code to keep until it is retired. `--strict` fails on a deprecated option from the next minor release,
  and the field gate is removed after it.
- The review is still decision support. A person owns the final call and can set the Status at any time.

## Evidence

- [#757](https://github.com/pantheon-org/pantheon-scaffold/issues/757), and the spike run
  [51190186228](https://github.com/pantheon-org/pantheon-scaffold/actions/runs/51190186228) on the pull request that adds this file.
- [docs/workflow-layer.md](../workflow-layer.md#the-backlog-issue-builtin): the gate, the `migrate-status` command and the review.
- [docs/adopting.md](../adopting.md): the `backlogGate` option and the upgrade entry.
- `crates/scaffold-core/src/backlog/readiness.rs`, `crates/scaffold-core/src/backlog/migrate.rs` and their tests in
  `crates/scaffold-core/src/backlog/tests/`.
- `pkl/Builtins/issue-review/assets/issue-review-apply.sh` and its bats tests in `pkl/Builtins/issue-review/tests/`.
