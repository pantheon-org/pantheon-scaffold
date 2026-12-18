# ADR-0044: Report consumer adoption through a dedicated GitHub App

- **Status:** Superseded by [ADR-0045](0045-verify-adoption-reports-with-github-oidc-in-a-worker.md)
- **Date:** 2026-12-17
- **Provenance:** Decided by thoroc on 2026-12-17 in the thread for [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533): a scaffold-specific App with minimal permissions, not `pantheon-ai-bot`, and no polling of the GitHub API.

## Context

The scaffold had no way to learn that a repository had onboarded, or what it used, except a hand-written census (`docs/consumer-census.md`) that went stale and cost a session each time. Polling GitHub for consumers is slow, rate-limited, sees only public repositories and needs a secret that can read private ones. The reports therefore have to be pushed by the consumers, into this repository, which makes the channel a new trust boundary: a key held in every opted-in consumer.

## Decision

A dedicated GitHub App, `pantheon-scaffold-reporter`, owned by `pantheon-org`, installed only on `pantheon-org/pantheon-scaffold`, with Repository Issues read and write and Metadata read, no other permission, webhooks off. An opted-in consumer (`options.telemetry`, off by default) posts one comment, a fenced JSON block, on the pinned "Adoption reports" issue, under a token it asks for with `permission-issues: write` for that one repository. A workflow here runs only for that App's bot account on that issue, validates the body as data against `docs/adoption-report.schema.json`, keeps the record as one file per consumer per day on the `adoption-data` branch, and deletes the comment. Every record is marked unverified.

## Alternatives considered

- **`repository_dispatch` into this repository.** It needs Contents write here, so a leaked key could push code or workflow files, held back only by the ruleset. A comment needs Issues write, which cannot touch code.
- **The existing `pantheon-ai-bot` App.** Its key would sit in every opted-in consumer with contents, pull requests and workflows write. Narrowing the token does not narrow the key.
- **OIDC.** A token that proves which repository reports would end the forged-name risk and need no secret in the consumer, but it needs a hosted endpoint to validate it, which this project does not run. It stays the alternative if forged names ever matter.
- **Polling the GitHub API.** Rejected by the owner: slow, rate-limited, public repositories only.

## Consequences

One key serves every consumer, so a repository name in a report is a claim, not a proof: a leaked key allows a forged or spammed report, bounded by the size cap, the schema and one accepted report per repository per day. The history drives no gate, only reading. A repository that has not opted in is invisible, and the page says so. The owner rotates the key in one place. A test pins the report's fields to the schema and the Builtin's token to Issues write alone, and fails if another permission appears. Rotating the key makes consumers still on the old one go silent, which the weekly staleness check names.

## Evidence

[#531](https://github.com/pantheon-org/pantheon-scaffold/issues/531), [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532), [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533); [adoption.md](../adoption.md); [the App guide](../guides/create-reporter-github-app.md); `pkl/Builtins/telemetry/`; `presets/adoption-receiver.pkl`; `crates/scaffold-release/src/adoption.rs`.
