# ADR-0070: Sum up every check in one notice from a workflow_run workflow

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** The first form, one comment listing every check, shipped in 0.10.0 as the agent's recommendation and was still Proposed. The owner rejected it in the thread for #858 ("add very little"), agreed that the replacement speaks only when something needs action and must sit directly under the description, and chose the end of the description on 2026-12-24. The owner accepted this record in that thread on 2026-12-24.

## Context

A pull request's checks run in several workflows, each with its own comment or none. #561 asked for one place to read the verdict. The first answer added a list of every check beside the tools' comments, repeating GitHub's own checks box. GitHub cannot pin a comment on a pull request.

## Decision

A `checks-summary` workflow, on by default, runs on `workflow_run` when a followed workflow completes, reads the jobs of the commit's runs and keeps a marked block at the end of the pull request's description, only when a check failed or needs a look. The tools write their reports to their job summaries and post no comment.

## Alternatives considered

- A pinned comment: GitHub refuses it on a pull request.
- A first comment claimed when the pull request opens: every green pull request gets a comment, and another bot can take the place first.
- A comment posted on the first failure: it lands below the others.
- Each tool's job writes its own lines: concurrent jobs overwrite each other, and a job that fails early writes none.
- A job that waits for the other checks: it polls, and holds a runner while it waits.

## Consequences

A green pull request carries no bot report. The workflow edits the author's description, only between its two markers; another tool that rewrites the whole description (pr-agent's describe) drops the notice until the next followed run finishes. An edit made with the workflow token starts no other workflow. It holds `pull-requests: write` on a `workflow_run` trigger, which scanners flag: it checks out only the default branch's scripts and runs nothing from the pull request. It takes effect once on the default branch. A repository opts out with `options.checksSummary = false`, and each tool comments again.

## Evidence

- `pkl/Builtins/checks-summary/`, with its script and bats tests.
- #561 and #530.
- #858.
