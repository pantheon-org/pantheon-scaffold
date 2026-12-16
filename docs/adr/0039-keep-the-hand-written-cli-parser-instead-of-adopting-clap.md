# ADR-0039: Keep the hand-written CLI parser instead of adopting clap

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Proposed in the change that adds this file after the prototype for [issue #463](https://github.com/pantheon-org/pantheon-scaffold/issues/463). The owner has not decided.

## Context

The runner (`crates/scaffold-cli`), the backlog command in `crates/scaffold-core`, and the release tool
(`crates/scaffold-release`) parse their arguments by hand. Each keeps a usage string and exact error messages, and
the cucumber features and unit tests assert both. clap 4.6.7 is already in `Cargo.lock` as a dev dependency of
cucumber, and the sibling Rust repositories use clap, so issue #463 asked whether to replace the hand-written
parsers with clap, in derive or builder form, with `clap_complete` and `clap_mangen`. Issue #462 evaluates
`jdx/usage` as a single CLI specification, which may wrap clap or replace it.

## Decision

The runner, `scaffold-core::backlog` and `scaffold-release` keep their hand-written argument parsers. clap is not
added as a dependency, and no `--help` or completion subcommand is added by this decision. The CLI contract stays as
it is: 0 ok, 1 error, 2 usage, 3 refused, 4 drift; a usage error prints the existing one-line message and the existing
usage text; `--version` prints the bare version.

## Alternatives considered

- **clap derive.** The prototype could keep exit code 2, but its usage errors use `error: unexpected argument ...`
  and a per-command `Usage:` block instead of the existing message and the single `USAGE` text. It also rejects flags
  that the runner's flat parser accepts and ignores (there is a test that `render --json` renders), and its
  `--version` prints `pantheon-scaffold 0.5.2`, which breaks the rendered `upgrade` workflow that compares
  `pantheon-scaffold --version` with a release tag. Preserving the current contract needs an error-translation
  wrapper, a version special case and the existing semantic validation, leaving more code than the parser it
  replaces, plus clap in the shipped binary.
- **clap builder.** Derive expands to the builder, so it has the same parsing, wording and help; it avoids the proc
  macro and measured about 29 KB smaller, but needs the same wrapper and special cases. The simpler dependency does
  not change the verdict.
- **Accept clap's wording and edit the tests.** This is the only simple adoption path, and it would touch around 25
  release-tool test functions, the runner's parser tests and `features/cli.feature`, and change the wording users see
  on every usage error; `--version` and the flat flag handling still need workarounds. The gain is generated help and
  a completion script that has no install path in the runner's mise-based workflow.
- **Wait for issue #462.** `usage-rs` can wrap or generate a clap command from one specification. Choosing clap alone
  now would either preempt that choice or leave two definitions to keep in sync. Reopen if #462 chooses `usage-rs` or
  a `usage` plus clap combination, if generated help or completions become a requirement, or if the project decides
  the exact error wording is not part of its contract.

## Consequences

- No dependency is added, `Cargo.lock` and the `cargo deny` graph are unchanged, and the release build keeps its
  current size and time; the hand-written parser tests and feature scenarios stay as they are.
- The CLI still has no per-command `--help` and no shell completion, and a new command or flag must update the parser
  and its usage text together. The release tool's hand parsers remain looser than the runner's (some ignore extra
  arguments), which stays a known inconsistency.
- The evaluation evidence and the cost of the alternative are in [clap-evaluation.md](../clap-evaluation.md), so a
  later revisit does not need to repeat the prototype.
- If the owner accepts this refusal, it can be recorded in `docs/not-doing.yaml` with those reopen conditions.

## Evidence

- [clap-evaluation.md](../clap-evaluation.md) (prototype, differences, build and size measurements)
- Issue [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463), issue [#462](https://github.com/pantheon-org/pantheon-scaffold/issues/462)
- [`crates/scaffold-cli/src/lib.rs`](../../crates/scaffold-cli/src/lib.rs), [`crates/scaffold-core/src/backlog.rs`](../../crates/scaffold-core/src/backlog.rs), [`crates/scaffold-release/src/lib.rs`](../../crates/scaffold-release/src/lib.rs)
- [`features/cli.feature`](../../features/cli.feature), [`pkl/Builtins/upgrade/Builtin.pkl`](../../pkl/Builtins/upgrade/Builtin.pkl)
