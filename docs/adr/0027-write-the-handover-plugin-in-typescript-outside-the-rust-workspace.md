# ADR-0027: Write the handover plugin in TypeScript outside the Rust workspace

- **Status:** Accepted
- **Date:** 2026-12-14
- **Provenance:** Decided by the owner when asking for an OpenCode plugin that writes session handovers, and choosing a repo-local, portable package over a global install or a new repository (14-12-2026).

## Context

An OpenCode plugin can only be written in TypeScript or JavaScript: the API is a TypeScript module, loaded by the Bun runtime inside the OpenCode server, with no Rust binding and no subprocess protocol that would let a Rust binary register tools, hooks or commands. This repository removed TypeScript on purpose: [the language rule](../../AGENTS.md) says the code is Rust and that `runner/` keeps one `package.json` only until its last phase deletes it.

The plugin is also not scaffold CI/CD. It is a session tool that the owner wants in this repository for now, to exercise the scaffold and the agentic harness dev-kit, and expects to move to its own repository once the dev-kit can bundle a plugin and its skill for several harnesses.

## Decision

`plugins/handover/` is a self-contained TypeScript package, outside the cargo workspace, with no runtime dependency and no build step. It is split into a harness-neutral `src/core/` (the document, the store, the redaction) and a replaceable `src/opencode/` adapter, so a harness bundler can reuse the core and swap the adapter. It is tested with `bun test` and nothing else.

The Rust rule still holds for everything else in the repository. This package is the one recorded exception, and it is expected to leave.

## Alternatives considered

- **Write the plugin in Rust.** No plugin API exists, and a shell-out wrapper would lose the tool, hook and command registrations that make the plugin useful.
- **Revive the `runner/` TypeScript tooling.** The runner was ported to Rust deliberately; adding a second TypeScript tool beside its last file would reverse that decision as well as this one.
- **Create the separate repository now.** The owner chose to keep it here for the moment, so the scaffold and the dev-kit can be exercised against a real plugin. Deferred, not refused.
- **Install it only in `~/.config/opencode/`.** Nothing would be versioned, reviewed or tested.

## Consequences

- The repository has a second language again, in one directory, with its own test command (`bun --cwd .opencode/plugins/handover test --coverage`, also `mise run test:handover`). The cargo workspace, `hk` and the Rust gates do not see it.
- Bun is already pinned in `mise.toml`; no new tool is added.
- Every consumer of the plugin gets the note format and the `session-handover` skill, so the two must move together when the package moves.
- The move to its own repository is a follow-up change, not part of this one.

## Evidence

- [docs/handovers.md](../../docs/handovers.md) — what the plugin does and the boundary it keeps.
- [.opencode/plugins/handover/README.md](../../.opencode/plugins/handover/README.md) — the package, its options and its module layout.
- [.agents/skills/session-handover/SKILL.md](../../.agents/skills/session-handover/SKILL.md) — the harness-neutral half.
- [mise.toml](../../mise.toml) — the `test:handover` task.
