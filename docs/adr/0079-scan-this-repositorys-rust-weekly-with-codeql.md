# ADR-0079: Scan this repository's Rust weekly with CodeQL

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** Decided by the owner on the Spike #865, choosing this over the Spike's recommendation not to adopt it.

## Context

`docs/not-doing.yaml` ruled CodeQL out because it had no Rust support. It has had that support since CLI 2.23.3 (October 2025), so
Spike #865 measured it with CodeQL 2.27.7 on 2026-12-24. It read 225 of 225 Rust files. The default settings reported nothing. Also
treating command arguments, environment variables and files as untrusted gave 70 findings, all traced and none real. One run took
9 min 38 s on a push and 6 min 37 s on a pull request.

## Decision

This repository scans its own Rust code with CodeQL once a week, with the default suite and the default threat model, and never on a
pull request. The scan is not a required check. Nothing is scanned until #889 adds the workflow.

## Alternatives considered

- Do not adopt it. The Spike recommended this: the bar set before the trial was one real finding of medium severity or higher that no
  other check reports, and there was none.
- Scan every pull request: it adds 6 to 10 minutes to each one for a scan that found nothing.
- Treat local input as untrusted too: 70 false alarms to dismiss.
- Scan the workflows as well: it reported nothing, and actionlint also catches the script injection that was planted.

## Consequences

A flaw that CodeQL can see is reported within a week of reaching `main`, and pull requests are not slowed. Somebody has to read the
Security tab, because nothing blocks on it.

The scan is a weak net, and that is accepted. With the default settings it caught one of the three flaws planted in the Rust code. It
does not model the `worker` library, so it misses a flaw fed by a request to `scaffold-reporter-worker`. A clean run is not proof that
the code is safe.

The package and its consumers are unchanged: `options.codeql` keeps refusing Rust (`no-codeql-opt-in-for-rust`,
[not-doing.md](../not-doing.md)).

## Evidence

- #865, the Spike, with the measurements, and #889, the Task that adds the workflow.
- [CodeQL CLI 2.23.3](https://codeql.github.com/docs/codeql-overview/codeql-changelog/codeql-cli-2.23.3/), the release with Rust support.
