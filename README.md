# Consumer adoption

Built from the reports consumers push (see `docs/adoption.md`); nothing here is polled from GitHub, and a repository that has not opted in is not listed. A record marked unverified is a claim; one marked verified came through the verifier, which checked the repository against a GitHub OIDC token.

Rendered for 2027-01-01.

## Latest report per consumer

| Repository | Last report | Age (days) | Package | Runner | Ecosystem | Drifted files | `check` |
|---|---|---|---|---|---|---|---|
| pantheon-org/claude-code-personalities | 2026-12-30 | 2 | 0.13.5 | 0.13.5 | typescript | 0 | passes |
| pantheon-org/pantheon-adr | 2026-12-29 | 3 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29 | 3 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-journal | 2026-12-29 | 3 | 0.13.3 | 0.13.3 | rust | 0 | passes |
| pantheon-org/pantheon-skill-auditor | 2027-01-01 | 0 | 0.13.6 | 0.13.6 | rust | 0 | passes |

## Package versions over time

| Date | Package versions in use that day |
|---|---|
| 2026-12-21 | 0.6.1 ×1 |
| 2026-12-23 | 0.6.1 ×1 |
| 2026-12-28 | 0.6.1 ×1 |
| 2026-12-29 | 0.13.3 ×4, 0.13.5 ×1 |
| 2026-12-30 | 0.13.3 ×4, 0.13.5 ×1 |
| 2026-12-31 | 0.13.3 ×3, 0.13.5 ×1, 0.13.6 ×1 |
| 2027-01-01 | 0.13.3 ×3, 0.13.5 ×1, 0.13.6 ×1 |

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
| agnix | 5 of 5 |
| aislop | 5 of 5 |
| audit-skill | 5 of 5 |
| branch-skew | 5 of 5 |
| checks-summary | 5 of 5 |
| claude-settings | 5 of 5 |
| commit-types | 5 of 5 |
| conventional-commits | 5 of 5 |
| ctxharness | 5 of 5 |
| hk | 5 of 5 |
| inline-scripts | 5 of 5 |
| issue-forms | 5 of 5 |
| mise | 5 of 5 |
| no-cache-files | 5 of 5 |
| plumber | 5 of 5 |
| pr-agent | 5 of 5 |
| pr-auto-rebase | 5 of 5 |
| pr-conflict-label | 5 of 5 |
| pull-request-template | 5 of 5 |
| release | 5 of 5 |
| release-automerge | 5 of 5 |
| release-please | 5 of 5 |
| renovate | 5 of 5 |
| scaffold-check | 5 of 5 |
| scorecard | 5 of 5 |
| secrets | 5 of 5 |
| security | 5 of 5 |
| sync-labels | 5 of 5 |
| telemetry | 5 of 5 |
| zizmor | 5 of 5 |
| cargo-deny | 4 of 5 |
| gitignore | 4 of 5 |
| rumdl | 4 of 5 |
| rust-ci | 4 of 5 |
| rust-toolchain | 4 of 5 |
| actionlint | 3 of 5 |
| backlog-issue | 1 of 5 |
| evaluated-projects | 1 of 5 |
| scaffold-first | 1 of 5 |
| shell-scripts | 1 of 5 |

### Builtins left out

| Value | Consumers |
|---|---|
| bdd | 5 of 5 |
| conflict-markers | 5 of 5 |
| issue-review | 5 of 5 |
| biome | 4 of 5 |
| markdownlint | 4 of 5 |
| astro-site | 1 of 5 |
| cargo-deny | 1 of 5 |
| rumdl | 1 of 5 |
| rust-ci | 1 of 5 |
| rust-toolchain | 1 of 5 |
| shell-scripts | 1 of 5 |


## Drifted files over time

| Repository | Reports (date: drifted files) |
|---|---|
| pantheon-org/claude-code-personalities | 2026-12-21: 0, 2026-12-23: 0, 2026-12-28: 0, 2026-12-29: 0, 2026-12-30: 0 |
| pantheon-org/pantheon-adr | 2026-12-29: 0 |
| pantheon-org/pantheon-agentic-harness-dev-kit | 2026-12-29: 0 |
| pantheon-org/pantheon-journal | 2026-12-29: 0 |
| pantheon-org/pantheon-skill-auditor | 2026-12-29: 0, 2026-12-31: 0, 2027-01-01: 0 |
