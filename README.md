# Consumer adoption

Built from the reports consumers push (see `docs/adoption.md`); nothing here is polled from GitHub, and a repository that has not opted in is not listed. A record marked unverified is a claim; one marked verified came through the verifier, which checked the repository against a GitHub OIDC token.

Rendered for 2026-12-29.

## Latest report per consumer

| Repository | Last report | Age (days) | Package | Runner | Ecosystem | Drifted files | `check` |
|---|---|---|---|---|---|---|---|
| pantheon-org/claude-code-personalities | 2026-12-28 | 1 | 0.6.1 | 0.6.1 | typescript | 0 | passes |
| pantheon-org/pantheon-adr | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-journal | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-skill-auditor | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |

## Package versions over time

| Date | Package versions in use that day |
|---|---|
| 2026-12-21 | 0.6.1 ×1 |
| 2026-12-23 | 0.6.1 ×1 |
| 2026-12-28 | 0.6.1 ×1 |
| 2026-12-29 | 0.13.3 ×4, 0.6.1 ×1 |

## Options and Builtins in use

From each consumer's latest report. A difference several consumers share is demand; one that a single consumer has is a choice.

### Options set

| Value | Consumers |
|---|---|
| ecosystem = rust | 4 of 5 |
| features = default | 4 of 5 |
| reviewBot = pr-agent | 4 of 5 |
| toolchain = 1.96.1 | 4 of 5 |
| binary = true | 3 of 5 |
| releaseShape = cargo-dist | 3 of 5 |
| skills = true | 3 of 5 |
| binary = false | 2 of 5 |
| releaseShape = published | 2 of 5 |
| skills = false | 2 of 5 |
| crateName = adr | 1 of 5 |
| crateName = journal | 1 of 5 |
| crateName = skill-auditor | 1 of 5 |
| ecosystem = typescript | 1 of 5 |
| features = all | 1 of 5 |
| reviewBot = auto | 1 of 5 |
| skillName = adr-creator | 1 of 5 |
| skillName = journal-entry-creator | 1 of 5 |
| skillName = skill-quality-auditor | 1 of 5 |

Builtins counted below are the ones that render at least one file (`builtins_rendered`), not every one a configuration loads (`builtins_present`). A consumer whose report predates the field is left out of the count.

### Builtins that render files

| Value | Consumers |
|---|---|
| agnix | 4 of 4 |
| aislop | 4 of 4 |
| audit-skill | 4 of 4 |
| branch-skew | 4 of 4 |
| cargo-deny | 4 of 4 |
| checks-summary | 4 of 4 |
| claude-settings | 4 of 4 |
| commit-types | 4 of 4 |
| conventional-commits | 4 of 4 |
| ctxharness | 4 of 4 |
| gitignore | 4 of 4 |
| hk | 4 of 4 |
| inline-scripts | 4 of 4 |
| issue-forms | 4 of 4 |
| mise | 4 of 4 |
| no-cache-files | 4 of 4 |
| plumber | 4 of 4 |
| pr-agent | 4 of 4 |
| pr-auto-rebase | 4 of 4 |
| pr-conflict-label | 4 of 4 |
| pull-request-template | 4 of 4 |
| release | 4 of 4 |
| release-automerge | 4 of 4 |
| release-please | 4 of 4 |
| renovate | 4 of 4 |
| rumdl | 4 of 4 |
| rust-ci | 4 of 4 |
| rust-toolchain | 4 of 4 |
| scaffold-check | 4 of 4 |
| scorecard | 4 of 4 |
| secrets | 4 of 4 |
| security | 4 of 4 |
| sync-labels | 4 of 4 |
| telemetry | 4 of 4 |
| zizmor | 4 of 4 |
| actionlint | 3 of 4 |
| backlog-issue | 1 of 4 |

### Builtins left out

| Value | Consumers |
|---|---|
| bdd | 4 of 5 |
| biome | 4 of 5 |
| conflict-markers | 4 of 5 |
| issue-review | 4 of 5 |
| markdownlint | 4 of 5 |
| cargo-deny | 1 of 5 |
| rumdl | 1 of 5 |
| rust-ci | 1 of 5 |
| rust-toolchain | 1 of 5 |


## Drifted files over time

| Repository | Reports (date: drifted files) |
|---|---|
| pantheon-org/claude-code-personalities | 2026-12-21: 0, 2026-12-23: 0, 2026-12-28: 0 |
| pantheon-org/pantheon-adr | 2026-12-29: 0 |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29: 0 |
| pantheon-org/pantheon-journal | 2026-12-29: 0 |
| pantheon-org/pantheon-skill-auditor | 2026-12-29: 0 |
