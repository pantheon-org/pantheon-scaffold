# Consumer adoption

Built from the reports consumers push (see `docs/adoption.md`); nothing here is polled from GitHub, and a repository that has not opted in is not listed. A record marked unverified is a claim; one marked verified came through the verifier, which checked the repository against a GitHub OIDC token.

Rendered for 2026-12-29.

## Latest report per consumer

| Repository | Last report | Age (days) | Package | Runner | Ecosystem | Drifted files | `check` |
|---|---|---|---|---|---|---|---|
| pantheon-org/claude-code-personalities | 2026-12-28 | 1 | 0.6.1 | 0.6.1 | typescript | 0 | passes |
| pantheon-org/pantheon-adr | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |

## Package versions over time

| Date | Package versions in use that day |
|---|---|
| 2026-12-21 | 0.6.1 ×1 |
| 2026-12-23 | 0.6.1 ×1 |
| 2026-12-28 | 0.6.1 ×1 |
| 2026-12-29 | 0.13.3 ×2, 0.6.1 ×1 |

## Options and Builtins in use

From each consumer's latest report. A difference several consumers share is demand; one that a single consumer has is a choice.

### Options set

| Value | Consumers |
|---|---|
| binary = false | 2 of 3 |
| ecosystem = rust | 2 of 3 |
| features = default | 2 of 3 |
| releaseShape = published | 2 of 3 |
| reviewBot = pr-agent | 2 of 3 |
| skills = false | 2 of 3 |
| toolchain = 1.96.1 | 2 of 3 |
| binary = true | 1 of 3 |
| crateName = adr | 1 of 3 |
| ecosystem = typescript | 1 of 3 |
| features = all | 1 of 3 |
| releaseShape = cargo-dist | 1 of 3 |
| reviewBot = auto | 1 of 3 |
| skillName = adr-creator | 1 of 3 |
| skills = true | 1 of 3 |

Builtins counted below are the ones that render at least one file (`builtins_rendered`), not every one a configuration loads (`builtins_present`). A consumer whose report predates the field is left out of the count.

### Builtins that render files

| Value | Consumers |
|---|---|
| agnix | 2 of 2 |
| aislop | 2 of 2 |
| audit-skill | 2 of 2 |
| branch-skew | 2 of 2 |
| cargo-deny | 2 of 2 |
| checks-summary | 2 of 2 |
| claude-settings | 2 of 2 |
| commit-types | 2 of 2 |
| conventional-commits | 2 of 2 |
| ctxharness | 2 of 2 |
| gitignore | 2 of 2 |
| hk | 2 of 2 |
| inline-scripts | 2 of 2 |
| issue-forms | 2 of 2 |
| mise | 2 of 2 |
| no-cache-files | 2 of 2 |
| plumber | 2 of 2 |
| pr-agent | 2 of 2 |
| pr-auto-rebase | 2 of 2 |
| pr-conflict-label | 2 of 2 |
| pull-request-template | 2 of 2 |
| release | 2 of 2 |
| release-automerge | 2 of 2 |
| release-please | 2 of 2 |
| renovate | 2 of 2 |
| rumdl | 2 of 2 |
| rust-ci | 2 of 2 |
| rust-toolchain | 2 of 2 |
| scaffold-check | 2 of 2 |
| scorecard | 2 of 2 |
| secrets | 2 of 2 |
| security | 2 of 2 |
| sync-labels | 2 of 2 |
| telemetry | 2 of 2 |
| zizmor | 2 of 2 |
| actionlint | 1 of 2 |

### Builtins left out

| Value | Consumers |
|---|---|
| bdd | 2 of 3 |
| biome | 2 of 3 |
| conflict-markers | 2 of 3 |
| issue-review | 2 of 3 |
| markdownlint | 2 of 3 |
| cargo-deny | 1 of 3 |
| rumdl | 1 of 3 |
| rust-ci | 1 of 3 |
| rust-toolchain | 1 of 3 |


## Drifted files over time

| Repository | Reports (date: drifted files) |
|---|---|
| pantheon-org/claude-code-personalities | 2026-12-21: 0, 2026-12-23: 0, 2026-12-28: 0 |
| pantheon-org/pantheon-adr | 2026-12-29: 0 |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29: 0 |
