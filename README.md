# Consumer adoption

Built from the reports consumers push (see `docs/adoption.md`); nothing here is polled from GitHub, and a repository that has not opted in is not listed. A record marked unverified is a claim; one marked verified came through the verifier, which checked the repository against a GitHub OIDC token.

Rendered for 2026-12-29.

## Latest report per consumer

| Repository | Last report | Age (days) | Package | Runner | Ecosystem | Drifted files | `check` |
|---|---|---|---|---|---|---|---|
| pantheon-org/claude-code-personalities | 2026-12-28 | 1 | 0.6.1 | 0.6.1 | typescript | 0 | passes |
| pantheon-org/pantheon-adr | 2026-12-29 | 0 | 0.13.3 | 0.13.3 | rust | 0 | passes |

## Package versions over time

| Date | Package versions in use that day |
|---|---|
| 2026-12-21 | 0.6.1 ×1 |
| 2026-12-23 | 0.6.1 ×1 |
| 2026-12-28 | 0.6.1 ×1 |
| 2026-12-29 | 0.13.3 ×1, 0.6.1 ×1 |

## Options and Builtins in use

From each consumer's latest report. A difference several consumers share is demand; one that a single consumer has is a choice.

### Options set

| Value | Consumers |
|---|---|
| features = default | 2 of 2 |
| binary = false | 1 of 2 |
| binary = true | 1 of 2 |
| crateName = adr | 1 of 2 |
| ecosystem = rust | 1 of 2 |
| ecosystem = typescript | 1 of 2 |
| releaseShape = cargo-dist | 1 of 2 |
| releaseShape = published | 1 of 2 |
| reviewBot = auto | 1 of 2 |
| reviewBot = pr-agent | 1 of 2 |
| skillName = adr-creator | 1 of 2 |
| skills = false | 1 of 2 |
| skills = true | 1 of 2 |
| toolchain = 1.96.1 | 1 of 2 |

Builtins counted below are the ones that render at least one file (`builtins_rendered`), not every one a configuration loads (`builtins_present`). A consumer whose report predates the field is left out of the count.

### Builtins that render files

| Value | Consumers |
|---|---|
| actionlint | 1 of 1 |
| agnix | 1 of 1 |
| aislop | 1 of 1 |
| audit-skill | 1 of 1 |
| branch-skew | 1 of 1 |
| cargo-deny | 1 of 1 |
| checks-summary | 1 of 1 |
| claude-settings | 1 of 1 |
| commit-types | 1 of 1 |
| conventional-commits | 1 of 1 |
| ctxharness | 1 of 1 |
| gitignore | 1 of 1 |
| hk | 1 of 1 |
| inline-scripts | 1 of 1 |
| issue-forms | 1 of 1 |
| mise | 1 of 1 |
| no-cache-files | 1 of 1 |
| plumber | 1 of 1 |
| pr-agent | 1 of 1 |
| pr-auto-rebase | 1 of 1 |
| pr-conflict-label | 1 of 1 |
| pull-request-template | 1 of 1 |
| release | 1 of 1 |
| release-automerge | 1 of 1 |
| release-please | 1 of 1 |
| renovate | 1 of 1 |
| rumdl | 1 of 1 |
| rust-ci | 1 of 1 |
| rust-toolchain | 1 of 1 |
| scaffold-check | 1 of 1 |
| scorecard | 1 of 1 |
| secrets | 1 of 1 |
| security | 1 of 1 |
| sync-labels | 1 of 1 |
| telemetry | 1 of 1 |
| zizmor | 1 of 1 |

### Builtins left out

| Value | Consumers |
|---|---|
| bdd | 1 of 2 |
| biome | 1 of 2 |
| cargo-deny | 1 of 2 |
| conflict-markers | 1 of 2 |
| issue-review | 1 of 2 |
| markdownlint | 1 of 2 |
| rumdl | 1 of 2 |
| rust-ci | 1 of 2 |
| rust-toolchain | 1 of 2 |


## Drifted files over time

| Repository | Reports (date: drifted files) |
|---|---|
| pantheon-org/claude-code-personalities | 2026-12-21: 0, 2026-12-23: 0, 2026-12-28: 0 |
| pantheon-org/pantheon-adr | 2026-12-29: 0 |
