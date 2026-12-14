# ADR-0030: Offer Renovate as the dependency updater beside Dependabot

- **Status:** Accepted
- **Date:** 2026-12-14
- **Provenance:** Decided by thoroc in the project thread on 2026-12-14: "I still want a built in for renovate. I think I like that one better than dependabot". They chose the opt-in, auto-detected shape over making Renovate the default for every consumer, and asked for this repository to use Renovate itself. Issue #187.

## Context

The only updater the package knew was Dependabot. Its rendered `dependabot.yml` lists every owned workflow under `exclude-paths`, so it never edits a file the runner would report as drift. A repository that uses Renovate had no such list: Renovate bumps the pins in owned workflows and `.mise.toml`, and `check` then fails (#187, with thoroc/all-lights-green and pantheon-org/claude-code-personalities as examples). Renovate also reads more than Dependabot does, through custom managers, which is part of why the owner prefers it.

## Decision

`options.updater` (`auto`, `dependabot` or `renovate`) chooses the updater, as `options.reviewBot` chooses the review bot. `auto`, the default, is Renovate when the runner finds a Renovate configuration file in the repository and Dependabot otherwise; the runner passes the file it found as the property `scaffold.renovateConfig`. With Renovate the package renders `.github/renovate.json5`, owned like `dependabot.yml` and changed through a Preset, with the same schedule, cooldown, grouping and ignores, and with Renovate turned off by package rules for every owned file that carries a pin. A Renovate file at another path is refused, because Renovate would read it first. A new `renovate` Builtin holds the file, and `without` leaves either Builtin out. This repository sets `updater = "renovate"`.

## Alternatives considered

- **Renovate as the default for every repository.** Every consumer would change updater on its next upgrade and need the Renovate GitHub App installed first, a breaking change for a preference. Rejected by the owner in favour of the opt-in.
- **A seeded `renovate.json` that extends an owned preset file (`local>owner/repo//path`).** It would let a repository edit its configuration by hand, but the package does not know the repository's slug to write the `local>` reference, and a preset is only read from the default branch. Every other owned file is changed through a Preset, so this one is too.
- **Keeping Renovate off the owned files with `ignorePaths`.** Renovate does not merge `ignorePaths`, so a list a Preset added would replace the package's one in silence. Package rules with `matchFileNames` and `enabled: false` are merged.

## Consequences

A repository chooses its updater with one option, and one that already uses Renovate gets the scaffold's rules without setting anything. The runner gains a second property, read through `read?`, so a runner that does not pass it renders Dependabot as before. Renovate needs its GitHub App installed on each repository that uses it, which only an owner of the organisation can do. The hosted app cannot run `render`, so a Renovate pull request that moves a value the package renders from (`pkl/Tools.pkl`, `pkl/Pins.pkl`) would fail `check`: those stay with the pin update workflow (#367). Renovate's branches (`renovate/*`) are exempt from the branch issue check, and its pull requests from the docs drift check, as Dependabot's are. Guarded by `crates/scaffold-package-tests/tests/updater.rs`, the runner test in `crates/scaffold-core/src/pkl.rs` and the shell tests of the two scripts.

## Evidence

- [feature-toggles.md, the dependency updater](../feature-toggles.md#the-dependency-updater)
- `pkl/Builtins/renovate/Builtin.pkl`, `pkl/Config.pkl` (`updater`, `resolvedUpdater`), `crates/scaffold-core/src/pkl.rs` (`RENOVATE_CONFIG_FILES`)
- Issue #187
