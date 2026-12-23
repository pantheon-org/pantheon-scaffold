# ADR-0060: Review new issues and rank only issues a review marked Ready

- **Status:** Accepted (its gate and its `Readiness` field are superseded by [ADR-0072](0072-gate-the-backlog-page-on-the-native-issue-status.md))
- **Date:** 2026-12-21
- **Provenance:** Decided by the owner on 2026-12-21: the request filed as
  [#684](https://github.com/pantheon-org/pantheon-scaffold/issues/684), the
  [decisions comment](https://github.com/pantheon-org/pantheon-scaffold/issues/684#issuecomment-7900972582) and the
  [engine answer](https://github.com/pantheon-org/pantheon-scaffold/issues/684#issuecomment-7924018041) on it, and the plan the owner
  accepted in the project chat, with its decisions on the live proof, one pull request, the page lag, a model with no tools and a
  configured field id.

## Context

The backlog page ([ADR-0035](0035-publish-the-backlog-order-to-one-pinned-issue.md)) ranks every open issue that has a type and both
fields, so an issue nobody has checked against the code ranks beside one that has been. Agents pick the next work item from that page.
The owner asked for a review when an issue is filed, in the manner of the pull request review bot: check the issue's claims, comment,
and mark it ready, and asked that "none of the backlog Issues (currently) will be elegible to be worked on until they are reviewed."
GitHub reserves the field name `Status`, so the organisation field is `Readiness`, with the options `Backlog` and `Ready`. A live proof
on the pull request showed that a workflow token with `issues: write` can read and set the field over REST and GraphQL, but cannot list
the organisation's fields, and both writes need the field's id.

## Decision

An open issue that no earlier section of the page claims is ranked only when its `Readiness` field reads `Ready`, when the repository
asks for the gate; otherwise it waits under "Needs review". The gate is the `--readiness <field>` flag of `backlog render`, `publish`
and `check`, which `options.backlogReadiness` turns on; without it the page is unchanged.

`Ready` is set by an opt-in `issue-review` Builtin (`options.issueReview`, off by default) when an issue is opened or reopened, or by
hand through `workflow_dispatch`, and by a person at any time. The engine is configured per consumer and is the `opencode run` CLI
today. The job that runs the model holds no token, no checkout and no tool: a script gathers the evidence (the cited files and lines,
links, pull requests, branches, the commit) and passes it as text, and the model returns a verdict. A second job, without the provider
key, applies the verdict from fixed fields: one marked comment edited in place, `Ready` only for a passing issue whose author has write
access to the repository (admin, maintain or write, read from the API), and `Backlog` with the `needs-human` label otherwise. The
author association was the first rule, but a workflow token reports a private organisation member as an outsider, which the live
run on the pull request showed. The consumer configures the field's numeric id once.

## Alternatives considered

- Merge the change with `Refs` and prove it on `main` later: lost because the pull request would merge unproven.
- Prove it in a throwaway repository: lost because it adds a repository to keep.
- Two pull requests, the gate first: lost because the gate is only useful with the review that sets `Ready`.
- Re-render the page from the review job with a dispatch: lost because it adds `actions: write` to the job that writes to the tracker.
  The page lags until the next issue event or the nightly run instead.
- Give the model a read-only checkout: lost because a tool the model can call is a route for an injected issue body to read or leak
  more than the evidence.
- Find the field id on an issue that already has a value: lost because it fails until a person sets the field once.
- Look the field up by name with an App token: lost because every consumer would hold the App key as a secret.
- Use the pull request review bot's issue tool: it only finds similar issues, so it cannot review one.
- Use the OpenCode GitHub Action: its maintainers no longer support it.
- Trust the author association (owner, member or collaborator): it was the first rule, and lost because a workflow token reports an
  organisation member whose membership is private as an outsider, as the live run on the pull request showed.

## Consequences

- Nothing is ranked until it is `Ready`. Here every open issue waits under "Needs review" at cutover, and reaches `Ready` one at a time
  through the `work-issue` skill or a person.
- An issue from someone without write access costs a model call, and is never set `Ready` by the bot.
- A misspelt field leaves every issue waiting; every gated command warns when no issue carries a value for the field, because the
  token cannot list the fields to check the name. `backlog check` fails on a value other than `Backlog` or `Ready`.
- The page shows a review's result at the next issue event or the nightly run, not at once. Revisit if an issue reports a reviewed
  issue missing from the ranked list for more than a day.
- The review is decision support. A person owns the final call and can always set the field by hand.

## Evidence

- [#684](https://github.com/pantheon-org/pantheon-scaffold/issues/684), its comments, and the proof runs on the pull request that adds
  this file.
- [docs/workflow-layer.md](../workflow-layer.md#the-backlog-issue-builtin): the sections and the `--readiness` flag.
- `crates/scaffold-core/src/backlog/readiness.rs` and its tests in `crates/scaffold-core/src/backlog/tests/readiness.rs`.
