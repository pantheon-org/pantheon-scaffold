# ADR-0104: Serve several projects from one verifier, chosen by the token's audience

- **Status:** Proposed
- **Date:** 2027-01-01
- **Provenance:** Written in the change that adds this file, for [#1125](https://github.com/pantheon-org/pantheon-scaffold/issues/1125). thoroc decided on 2026-12-29 that any repository that opts in may report its use of the skill auditor, whoever owns it. The rest is recommended here and not yet decided.

## Context

[ADR-0045](0045-verify-adoption-reports-with-github-oidc-in-a-worker.md) built a verifier for one project: one audience, one issue and a list of two owners. `pantheon-skill-auditor` now wants the same kind of report from the users of its public GitHub Action, most of whom belong to other owners. An open endpoint needs limits that a list of owners gave for free: each accepted report becomes a comment, and each comment starts a workflow run. The adoption page is public, so a private repository must not be named on it by accident.

## Decision

One verifier serves every project. `crates/scaffold-reporter-verify/src/project.rs` lists them, each with its audience, the repository and issue its reports go to, and who may report. The audience of the signed token selects the project, and a token that names more than one is refused.

A project accepts reports either from listed owners or from anyone. The scaffold keeps its list, and its reports are accepted and refused as before. For a project open to anyone:

1. a repository that GitHub's token does not call public is refused, unless its report holds `"name_private_repository": true`;
2. one repository posts one report per UTC day. A Durable Object per repository holds the last day, keyed by GitHub's repository id, so a rename does not reset it. A report that could not be posted gives the day back.

Each project keeps its own receiver, report schema and page. The verifier passes on one JSON object that names the proven repository and knows nothing else about a report.

## Alternatives considered

- **A second verifier for the second project.** It would copy the code that decides who is trusted, and put the App's key in a second place.
- **One shared receiver and page.** [#1125](https://github.com/pantheon-org/pantheon-scaffold/issues/1125) preferred this. The two reports have only the schema version and the repository name in common, and the scaffold's page is mostly about options, Builtins and drift. Sharing would also mean publishing `scaffold-release`, which is this repository's own tool. A third project would be the reason to look again.
- **The projects as Worker variables in `wrangler.toml`.** A wrong value would show only after a deploy. As code, the tests check them.
- **Workers KV for the daily limit.** KV is eventually consistent, so reports that arrive together could all pass. It also needs a namespace made by hand.
- **Cloudflare's rate limiting binding.** Its longest period is a minute, which still allows more than a thousand comments a day.
- **Refusing private repositories outright.** Simpler, but #1125 asks that one which agrees can report.

## Consequences

A second project costs one entry in the table, one deploy and the reporter App installed on its repository. The App's key can now comment on issues in two repositories instead of one; each token the Worker asks for still covers only the project being served.

Accepted risk: someone with many repositories can post one comment a day from each. The limit is per repository because an organisation may have many that report honestly. The remedy is to remove the project from the table, or list its owners, and deploy again.

The Worker now keeps state: one day number for each repository that reported to an open project.

## Evidence

`crates/scaffold-reporter-verify/src/project.rs` and its tests in `crates/scaffold-reporter-verify/tests/verify.rs`; `crates/scaffold-reporter-worker/src/gate.rs`; [how to add a project](../guides/deploy-the-adoption-verifier.md#adding-a-project); [the claims of GitHub's token](https://docs.github.com/en/actions/reference/security/oidc).
