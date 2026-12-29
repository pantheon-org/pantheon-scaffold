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

## Package versions over time

| Date | Package versions in use that day |
|---|---|
| 2026-12-21 | 0.6.1 ×1 |
| 2026-12-23 | 0.6.1 ×1 |
| 2026-12-28 | 0.6.1 ×1 |
| 2026-12-29 | 0.13.3 ×3, 0.6.1 ×1 |

## Options and Builtins in use

From each consumer's latest report. A difference several consumers share is demand; one that a single consumer has is a choice.

### Options set

| Value | Consumers |
|---|---|
| ecosystem = rust | 3 of 4 |
| features = default | 3 of 4 |
| reviewBot = pr-agent | 3 of 4 |
| toolchain = 1.96.1 | 3 of 4 |
| binary = false | 2 of 4 |
| binary = true | 2 of 4 |
| releaseShape = cargo-dist | 2 of 4 |
| releaseShape = published | 2 of 4 |
| skills = false | 2 of 4 |
| skills = true | 2 of 4 |
| crateName = adr | 1 of 4 |
| crateName = journal | 1 of 4 |
| ecosystem = typescript | 1 of 4 |
| features = all | 1 of 4 |
| reviewBot = auto | 1 of 4 |
| skillName = adr-creator | 1 of 4 |
| skillName = journal-entry-creator | 1 of 4 |

Builtins counted below are the ones that render at least one file (`builtins_rendered`), not every one a configuration loads (`builtins_present`). A consumer whose report predates the field is left out of the count.

### Builtins that render files

| Value | Consumers |
|---|---|
| agnix | 3 of 3 |
| aislop | 3 of 3 |
| audit-skill | 3 of 3 |
| branch-skew | 3 of 3 |
| cargo-deny | 3 of 3 |
| checks-summary | 3 of 3 |
| claude-settings | 3 of 3 |
| commit-types | 3 of 3 |
| conventional-commits | 3 of 3 |
| ctxharness | 3 of 3 |
| gitignore | 3 of 3 |
| hk | 3 of 3 |
| inline-scripts | 3 of 3 |
| issue-forms | 3 of 3 |
| mise | 3 of 3 |
| no-cache-files | 3 of 3 |
| plumber | 3 of 3 |
| pr-agent | 3 of 3 |
| pr-auto-rebase | 3 of 3 |
| pr-conflict-label | 3 of 3 |
| pull-request-template | 3 of 3 |
| release | 3 of 3 |
| release-automerge | 3 of 3 |
| release-please | 3 of 3 |
| renovate | 3 of 3 |
| rumdl | 3 of 3 |
| rust-ci | 3 of 3 |
| rust-toolchain | 3 of 3 |
| scaffold-check | 3 of 3 |
| scorecard | 3 of 3 |
| secrets | 3 of 3 |
| security | 3 of 3 |
| sync-labels | 3 of 3 |
| telemetry | 3 of 3 |
| zizmor | 3 of 3 |
| actionlint | 2 of 3 |

### Builtins left out

| Value | Consumers |
|---|---|
| bdd | 3 of 4 |
| biome | 3 of 4 |
| conflict-markers | 3 of 4 |
| issue-review | 3 of 4 |
| markdownlint | 3 of 4 |
| cargo-deny | 1 of 4 |
| rumdl | 1 of 4 |
| rust-ci | 1 of 4 |
| rust-toolchain | 1 of 4 |


## Drifted files over time

| Repository | Reports (date: drifted files) |
|---|---|
| pantheon-org/claude-code-personalities | 2026-12-21: 0, 2026-12-23: 0, 2026-12-28: 0 |
| pantheon-org/pantheon-adr | 2026-12-29: 0 |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29: 0 |
| pantheon-org/pantheon-journal | 2026-12-29: 0 |
