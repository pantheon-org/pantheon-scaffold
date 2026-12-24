# ADR-0070: Sum up every check in one comment from a workflow_run workflow

- **Status:** Proposed
- **Date:** 2026-12-23
- **Provenance:** Decided in the change that adds this file. The owner asked for the comment in #561; the way it is built is the recommendation of the agent that wrote the change and waits for the owner.

## Context

A pull request's checks run in several workflows, each with its own comment or none, so a reader opens each to learn the verdict. #561 asks for one sticky comment listing every check. A job cannot see the jobs of other workflows finish, and the owner has ruled out polling the GitHub API.

## Decision

A `checks-summary` workflow, on by default, runs on `workflow_run` when a scaffold workflow that runs on pull requests completes, reads the jobs of the commit's runs and rewrites one comment.

## Alternatives considered

- Each tool's job adds its own line to the shared comment: concurrent jobs overwrite each other's lines, and a job that fails early adds none.
- A job that waits for the other checks: it polls, and holds a runner while it waits.

## Consequences

One comment shows every verdict and nothing polls. The workflow holds `pull-requests: write` on a `workflow_run` trigger, which scanners flag as dangerous: it checks out only the default branch's scripts and runs nothing from the pull request. It takes effect once it is on the default branch. It lists only the workflows the package renders, by name, so a workflow a Preset adds or renames is not followed. A repository opts out with `options.checksSummary = false`.

## Evidence

- `pkl/Builtins/checks-summary/`, with its script and bats tests.
- #561 and #530.
