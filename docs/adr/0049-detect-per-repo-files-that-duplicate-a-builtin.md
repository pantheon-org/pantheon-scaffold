# ADR-0049: Detect per-repo files that duplicate a Builtin

- **Status:** Accepted
- **Date:** 2026-12-18
- **Provenance:** Recommended in the change that addresses spike [#569](https://github.com/pantheon-org/pantheon-scaffold/issues/569). thoroc chose, in the thread for that issue on 2026-12-18, detection in both `migrate` and `check`, with a scaffold config option to ignore it. thoroc accepted it as written on 2026-12-21, before the change that carries it out ([#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577)).

## Context

`claude-code-personalities` kept its own `ai-hygiene.yml`, which runs ctxharness and aislop through `mise run ctx` and `mise run slop:*`, next to the rendered `aislop.yml` and `agent-docs.yml`. `migrate` listed it as `per-repo` and said nothing about the Builtins. `migrate` classifies a file `per-repo` only because the contract does not list its path, and the contract names no tool, so it cannot say what a file duplicates. In that file, both tools are behind `mise run`, so a scan of the workflow text finds neither. Issue [#561](https://github.com/pantheon-org/pantheon-scaffold/issues/561) needs the same detection for its opt-out.

## Decision

`migrate` and `check` warn when a per-repo file runs a tool a Builtin also runs, name the Builtin and the tool, and say what to do. They never edit or delete the file.

- Each Builtin carries the tools its jobs run (action prefixes and command names), as an optional list in the contract, next to `security_builtins`. The contract schema is regenerated and `requiresRunner` is raised for the release that carries it.
- The runner reads a per-repo workflow's `uses:` and `run:` text and follows `mise run <task>` into `mise.toml` and `.mise/`, and `npm run` or `bun run` into `package.json`, one step.
- A finding offers two outcomes: keep the Builtin and move what is special into a Preset, or keep the file and ignore the finding. A file that runs only some of a Builtin's tools is reported as a partial overlap.
- A scaffold option lists the per-repo paths to ignore. `check` fails on a finding under `--strict`, as it does for other warnings.
- The change is tracked in issue [#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577) with its acceptance criteria and the `docs/adopting.md` entry.

## Alternatives considered

- **A table of tools inside the runner, with no contract change.** Rejected: it drifts from the pins and tools the package holds, and it would need its own drift test.
- **Scan the workflow text only.** Rejected: it misses the personalities case.
- **Name the duplicate only in `migrate`.** Rejected by the owner: a duplicate can appear after onboarding, so `check` reports it too.
- **Remove the duplicate automatically.** Rejected: the personalities file also composes a combined report that no Builtin renders, so removal can lose behaviour.

## Consequences

- A repository with a hand-kept copy of a Builtin's checks sees a warning on its next `migrate` or `check`, and a failure under `--strict`; the ignore option is the way out.
- The contract grows, so an older runner refuses the new contract; the scheme and the runner-and-package guards of [contract-drift.md](../contract-drift.md) apply.
- False positives are possible where a job runs several tools in one gate; the partial-overlap wording and the ignore option are the mitigation.
- Carried out in [#577](https://github.com/pantheon-org/pantheon-scaffold/issues/577). The table of tools is `pkl/BuiltinTools.pkl`, which `Config.pkl` renders as `builtinTools` for the Builtins a config renders; `options.duplicateIgnore` reaches the contract as `duplicateIgnore`. Each Builtin in the table runs one tool (its entries are spellings of that tool), so a partial overlap cannot occur yet; the wording applies once a Builtin lists two tools. `requiresRunner` is not raised in that change: an older runner refuses the new contract at parse time, before the gate that reads `requiresRunner`, and docs/runner-lifecycle.md keeps the requirement at a version the pre-release builds of the next release can meet. The release that carries the change raises it by hand if the owner wants the clearer message.

## Evidence

- [workflow-domains-evaluation.md](../workflow-domains-evaluation.md)
- `crates/scaffold-core/src/migrate.rs` (`classify`), `crates/scaffold-core/src/contract.rs`, [migrate.md](../migrate.md)
