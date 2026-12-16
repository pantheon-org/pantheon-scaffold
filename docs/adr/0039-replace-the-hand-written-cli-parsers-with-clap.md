# ADR-0039: Replace the hand-written CLI parsers with clap

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Proposed in the change that adds this file after the prototype for [issue #463](https://github.com/pantheon-org/pantheon-scaffold/issues/463). An earlier revision of this record recommended keeping the hand-written parsers; the owner disagreed on the grounds that a mature crate is less likely to mis-parse an argument, so this revision recommends adoption. The owner has not accepted it yet.

## Context

The runner (`crates/scaffold-cli`), the backlog command in `crates/scaffold-core`, and the release tool
(`crates/scaffold-release`) parse their arguments by hand in three places. Alongside the custom usage text and exact
error messages, the parsers accept malformed invocations: `render scaffold.pkl --root --dry-run` takes `--dry-run`
as the value of `--root` and performs a real render instead of a dry run; `--pins --no-write`, `--message-file
--dry-run` and `--issues --dry-run` have the same next-token-as-value behaviour; `build-rust` ignores unknown flags
and `baseline snapshot` ignores extra positionals (a test pins `out extra` as accepted); and `main` uses
`std::env::args()`, which panics on non-UTF-8 arguments. clap 4.6.7 is already in `Cargo.lock` as a dev dependency of
cucumber, and the sibling Rust repositories use clap. Issue #463 asked whether to replace the hand-written parsers
with it; issue #462 evaluates `jdx/usage` as a single CLI specification, which may wrap clap or replace it.

## Decision

The runner, `scaffold-core::backlog` and `scaffold-release` parse their arguments with clap derive. The semantic
validations that are not a single token (`--ecosystem`, `--features`, whole numbers, `validate_for`, the migrate
choice and conflict rules) stay in application code. The consumer contract stays as it is: 0 ok, 1 error, 2 usage,
3 refused, 4 drift; all existing commands and documented flags keep their syntax; a usage error still exits 2; and
`--version` still prints the bare version. clap's usage-error wording and per-command help replace the current
aggregated `USAGE` text, and the tests and feature scenarios that assert the old wording move with it.
`clap_complete` and `clap_mangen` are not adopted by this decision.

## Alternatives considered

- **Keep the hand-written parsers.** Smallest diff, no dependency, exact error wording and the flat permissive flags
  stay. Rejected because the safety risk is real: a swallowed `--dry-run` turns a dry run into a write, and the
  release parsers silently ignore unknown flags and extra arguments. The three copies also drift, and the tests
  currently pin some of the permissive behaviour rather than catching it.
- **clap builder instead of derive.** Same parser, safety and help behaviour; it avoids the proc macro and measured
  about 29 KB smaller and 10 s faster in a clean release build. Rejected as the first choice because derive gives
  typed subcommand structs for the 11 runner and 9 release command groups and removes hand-written flag-name lookup
  across them; builder remains the fallback if the proc-macro build cost becomes a problem.
- **Keep the exact error wording with a translation wrapper.** Rejected: mapping clap's error kinds back to the old
  one-line messages and usage text is version-coupled wrapper code larger than the parsers it replaces, and it
  defeats the robustness the mature parser is being adopted for. Only the bare `--version` output and the exit codes
  are a contract that includes consumers; the rest is asserted by our own tests and can change with them.
- **Add completions or man pages now.** `clap_complete` adds one package and generates scripts, but the runner is
  normally invoked through `mise x -- pantheon-scaffold` and has no shell-install step; `clap_mangen` adds its own
  dependency tree and duplicates `docs/`. Both are left out and can be revisited after adoption.

## Consequences

- Parsing becomes stricter and safer: an option followed by another option is a missing-value error, unknown flags and
  extra positionals are rejected, every command gets `--help` (exit 0), and flags that do not belong to a command are
  no longer silently ignored. The change of accepting `render --json` is deliberate and its test is updated.
- The parser is a real runtime dependency of the shipped binaries. In an isolated stripped release build on Rust
  1.96.1, clap derive added about 0.43 MB and 46.8 s of clean build time, against 0.40 MB and 37.0 s for the builder;
  clap is already in `Cargo.lock` via cucumber, so no new package is added for clap itself, and its MIT/Apache-2.0
  licence is already allowed by `deny.toml`. `clap_complete` and `clap_mangen` are not added.
- `--version` needs an explicit guard: clap's generated version flag prints `pantheon-scaffold <version>`, while the
  rendered upgrade workflow compares the bare version. The implementation disables clap's version flag or handles
  `--version` before parsing, and a unit test and feature scenario pin the bare output.
- Around 25 release-tool test functions, the runner's parser tests and the wording scenarios in
  `features/cli.feature`, `features/init.feature` and `features/migrate.feature` are rewritten; the semantic
  validation tests stay. The code in `scaffold-cli`, `scaffold-core::backlog` and `scaffold-release` is one session of
  work and is tracked in [#469](https://github.com/pantheon-org/pantheon-scaffold/issues/469).
- No Builtin, contract or rendered consumer file changes, and rendered workflows use only supported flags and the
  bare `--version`.

## Evidence

- [clap-evaluation.md](../clap-evaluation.md) (prototype, differences, safety gaps, build and size measurements)
- Issue [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463), follow-up [#469](https://github.com/pantheon-org/pantheon-scaffold/issues/469), issue [#462](https://github.com/pantheon-org/pantheon-scaffold/issues/462)
- [`crates/scaffold-cli/src/lib.rs`](../../crates/scaffold-cli/src/lib.rs), [`crates/scaffold-core/src/backlog.rs`](../../crates/scaffold-core/src/backlog.rs), [`crates/scaffold-release/src/lib.rs`](../../crates/scaffold-release/src/lib.rs)
- [`features/cli.feature`](../../features/cli.feature), [`pkl/Builtins/upgrade/Builtin.pkl`](../../pkl/Builtins/upgrade/Builtin.pkl)
