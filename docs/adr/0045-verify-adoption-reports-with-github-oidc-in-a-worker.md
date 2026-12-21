# ADR-0045: Verify adoption reports with GitHub OIDC in a Cloudflare Worker

- **Status:** Accepted
- **Date:** 2026-12-18
- **Provenance:** Decided by thoroc on 2026-12-17 in the thread for [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533): after objecting to a private key in every consumer repository, they chose "Switch to OIDC verifier" and then "Cloudflare Worker in Rust" for its host. Supersedes [ADR-0044](0044-report-consumer-adoption-through-a-dedicated-github-app.md), which named OIDC as the alternative to take if the key became a problem.

## Context

[ADR-0044](0044-report-consumer-adoption-through-a-dedicated-github-app.md) put the reporter App's private key in every opted-in consumer, so each could mint a token that comments on one issue here. The owner refused that: one key in many repositories is a secret that every consumer's maintainers, workflows and forks must keep, and a leak lets anyone post a report under any repository's name. A report also had to be marked unverified, because nothing proved which repository sent it.

## Decision

A consumer holds no secret. The `telemetry` Builtin's job has `id-token: write` and `contents: read` and nothing else. It asks GitHub for the run's OIDC token with a fixed audience, `pantheon-scaffold-adoption`, and sends the report with that token as the bearer to a verifier.

The verifier is a Cloudflare Worker written in Rust (`crates/scaffold-reporter-worker`), kept outside the cargo workspace because it builds for wasm32 only. It holds the reporter App's private key and is the only place that does. For each request it:

1. fetches GitHub's signing keys and checks the token: RS256 only, the key chosen by `kid`, issuer `https://token.actions.githubusercontent.com`, the fixed audience, and `exp`, `nbf` and `iat` within a minute of skew;
2. checks the report: at most 4096 bytes, a JSON object whose `repository` equals the token's `repository` claim, an owner on the allow list (`pantheon-org`, `thoroc`), and no code fence that could break out of the comment;
3. signs an App token with the platform's WebCrypto, asks GitHub for an installation token limited to `pantheon-scaffold` and Issues write, and posts the report as a comment on the "Adoption reports" issue.

The checks are plain Rust in `crates/scaffold-reporter-verify`, tested natively; the Worker is glue. The receiver workflow here is unchanged except that it keeps the records as `verified: true`, because only the verifier can write as the App. The consumer-side wiring in `adoption-receiver.yml` still runs only for the App's bot account on that issue and deletes every comment.

## Alternatives considered

- **The key in every consumer (ADR-0044).** Rejected by the owner. Narrowing the token the job asks for does not narrow the key it holds.
- **`repository_dispatch`, or the `pantheon-ai-bot` App.** Both need Contents write here or a key with far more power, as ADR-0044 recorded.
- **A hosted service other than a Worker (a container, a function on another cloud).** Heavier to run and to pay for; the owner chose a Worker, written in Rust to follow the repository's language rule.
- **Signing the App token with a Rust RSA crate.** `rsa` 0.9 has a timing side channel in private-key operations (RUSTSEC-2023-0071) and no fixed release. The crate verifies public-key signatures only; the App key is imported into WebCrypto and never enters Rust code.
- **Polling the GitHub API.** Rejected by the owner, as before.

## Consequences

The new trust boundary is the Worker. Its secrets are the App's id and key; a leak of the key lets someone post as the App, bounded by Issues write on one repository, and the receiver's schema, size cap and one-report-per-repository-per-day rule. A forged name no longer works: a report is only accepted from the repository whose run proved itself. The owner must create a Cloudflare account and deploy the Worker, which is documented step by step in [the deploy guide](../guides/deploy-the-adoption-verifier.md); until that is done, an opted-in consumer's report fails with a visible job error and nothing is lost. A consumer's own OIDC claims are what GitHub issues for the run, so a fork's pull request cannot report: the job runs on a push to the default branch and on a schedule only.

`rsa` stays in the lock file for verification. Since rsa 0.10 (#669), RUSTSEC-2023-0071 no longer matches it, so `deny.toml` carries no advisory ignore for it (corrected 21-12-2026; it said an ignore expiring on 17-03-2027). The Worker has its own `Cargo.lock` and a build-and-clippy job (`reporter-worker.yml`). Nothing here runs the Worker against Cloudflare in CI: the first deploy is the first live test.

## Evidence

[#531](https://github.com/pantheon-org/pantheon-scaffold/issues/531), [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532), [#533](https://github.com/pantheon-org/pantheon-scaffold/issues/533), [#553](https://github.com/pantheon-org/pantheon-scaffold/issues/553); [adoption.md](../adoption.md); [the deploy guide](../guides/deploy-the-adoption-verifier.md); [the App guide](../guides/create-reporter-github-app.md); `pkl/Builtins/telemetry/`; `crates/scaffold-reporter-verify/`; `crates/scaffold-reporter-worker/`; `presets/adoption-receiver.pkl`; `presets/reporter-worker.pkl`.
