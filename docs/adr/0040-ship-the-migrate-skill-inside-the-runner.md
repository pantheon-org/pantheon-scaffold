# ADR-0040: Ship the migrate skill inside the runner

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Chosen by the owner on 2026-12-16 in the thread for [issue #467](https://github.com/pantheon-org/pantheon-scaffold/issues/467) ("Option A, but see if we can leverage" the agentic harness dev kit). Proposed rather than Accepted because the pull request that builds it has not been reviewed.

## Context

`migrate` reports what differs in each drifted file, but a list of two-hundred-character step arrays cannot tell an owner whether a difference matters. #467 asks for a skill that walks an agent through the sort: dry run, classify each difference, recommend keep or overwrite, ask about behaviour changes only, then write, check and open one pull request. A migration starts in a repository that has no scaffold files, so a skill that a Builtin renders into `.agents/skills/` does not exist yet when the first migration happens.

## Decision

The runner carries the skill. It lives once, under `.agents/skills/migrate-repository/`, and `crates/scaffold-cli/build.rs` embeds that folder. `pantheon-scaffold skill` prints it, lists it, prints one file, writes it to a folder, or installs it into the skills folder of each agent found on the machine. Agent detection and the copy come from `pahdk-install` in the [agentic harness dev kit](https://github.com/pantheon-org/pantheon-agentic-harness-dev-kit), pinned to a git tag as pantheon-journal and pantheon-adr pin it.

## Alternatives considered

- **A rendered Builtin.** `render` would copy the skill into each repository's `.agents/skills/`. It only exists after the first migration, so it cannot guide that one. It remains possible later, for repositories that want the skill to stay.
- **Both.** Embed it and render it. A second copy to keep in step, for a need nobody has yet.
- **Write the agent detection here.** The dev kit already knows 42 agents' skills folders; a copy would drift from it.

## Consequences

- The skill is audited by the existing `Audit skills` job, because it sits under `.agents/skills/`.
- `scaffold-cli` gains one git dependency, so `deny.toml` allows that one git source. The crate's own dependencies are `serde`, `serde_json` and the two `pahdk` crates.
- Changing the skill changes the runner binary. A skill change ships with the release that carries it.
- Consumer impact: none. The command is new and nothing renders differently.

## Evidence

- [docs/migrate.md](../migrate.md#the-migrate-repository-skill), `features/skill.feature`, `crates/scaffold-cli/src/skill.rs`, `crates/scaffold-cli/build.rs`.
- Issue #467.
