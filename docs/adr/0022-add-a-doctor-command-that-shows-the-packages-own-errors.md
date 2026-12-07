# ADR-0022: Add a read-only `doctor` command that shows the package's own errors

- **Status:** Proposed
- **Date:** 2026-12-06
- **Provenance:** Inferred on 2026-12-06 from [doctor.md](../doctor.md), `pkl/Config.pkl`, `crates/scaffold-core/src/doctor.rs` and `features/doctor.feature`. The commit message of #231 has no body, so no motivation was recorded beyond the question the page says the command answers. The owner should confirm it.

## Context

`check` is the gate: it compares the rendered files with the disk and reports drift. It says nothing useful when the config does not evaluate at all, and a config that has drifted is still a valid config.

## Decision

`pantheon-scaffold doctor [<scaffold.pkl>]` answers one question: is this config valid and consistent? It reads the config and reports the package, the runner and the oldest runner the package needs, the options with their defaults made explicit, which Builtins are left out and why (`without` or `ecosystem`), and how many files, pins and Presets it would render. `--json` prints the same as one document. It writes no file, changes no manifest and needs no git state.

It has **no validation rules of its own**. The package already refuses an inconsistent config with a message that names the problem and the way out (`Presence.pkl`, `Config.pkl`), and `doctor` shows that message. It makes three separate reads, so one failing does not hide the others: `doctor.options`, `doctor.builtins` (which is `Presence.forOptions`, so it throws what the render would) and the contract. The first two are hidden members of `pkl/Config.pkl`, are not in the contract and change no rendered file. The runner reads them with `pkl eval -x`, using its own expressions and never the consumer's.

Exit codes are 0 for valid, 1 for not valid or no config, 2 for usage, and never 4.

## Alternatives considered

- **Rules in the runner.** Rejected in [doctor.md](../doctor.md): two places would say different things, and a rule added to the package would need a runner change to be reported.
- **A `--fix` that writes the missing option.** Left out: writing a config is `init` and `migrate`'s job.
- **Reporting every problem at once.** Not possible: pkl stops at the first error it throws, and each read depends on the one before. Only the first failing read is reported.

## Consequences

- A rule added to the package is reported by `doctor` with no change to the runner, and the two cannot disagree.
- `doctor` does not replace `check`: it never compares with the disk.
- It needs `pkl`, like `render`, because it evaluates the config.

## Evidence

- [doctor.md](../doctor.md), [check-in-ci.md](../check-in-ci.md)
- #231; `crates/scaffold-core/src/doctor.rs`, `crates/scaffold-cli/tests/doctor.rs`, `features/doctor.feature`
