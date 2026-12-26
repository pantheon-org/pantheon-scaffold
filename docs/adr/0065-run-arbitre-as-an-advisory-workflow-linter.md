# ADR-0065: Run arbitre as an advisory workflow linter

- **Status:** Accepted
- **Date:** 2026-12-23
- **Provenance:** Decided by the owner on the Spike #425, choosing this over not adopting it.

## Context

Spike #425 compared jactionlint, renamed arbitre and rewritten in Rust in its 3.0.0 release (17-12-2026), with actionlint, zizmor
and Plumber. On `main` at `208a6fd`, actionlint reported nothing and Plumber scored 100 of 100, while arbitre's `default` profile
reported 10 findings, among them two shell pipelines that can hide a failure. The tool was under three months old.

## Decision

This repository runs a pinned arbitre over its workflows in a report-only workflow. Findings never fail it and it is not a required
check. actionlint, zizmor and Plumber stay as they are.

## Alternatives considered

- Do not adopt it, record a not-doing entry and fix the findings once: nothing would stop the same mistakes coming back.
- Do not adopt it and only record that: the findings would stay unfixed.

Both were recommended or offered in the Spike; the owner chose the advisory run.

## Consequences

New workflow mistakes of these classes show on the pull request that makes them. Nothing blocks on them, so they can be ignored.
There is one more pin to move and a second config file for accepted findings. The package and its consumers are unchanged: making
arbitre a Builtin or a required check is a new decision. The risk that a young tool changes again is accepted, and its failure
costs a red advisory job only.

## Evidence

- #425, the Spike, and #788, the Task.
- [`.github/workflows/arbitre.yml`](../../.github/workflows/scan-arbitre.yml) and [`.github/arbitre.yaml`](../../.github/arbitre.yaml).
- [arbitre](https://github.com/jdx/arbitre).
