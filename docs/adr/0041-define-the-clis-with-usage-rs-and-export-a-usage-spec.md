# ADR-0041: Define the CLIs with usage-rs and export a usage spec

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Proposed in the change that adds this file from the prototype for [issue #462](https://github.com/pantheon-org/pantheon-scaffold/issues/462). The owner has not accepted it yet.

## Context

The runner (`crates/scaffold-cli`), the backlog command in `crates/scaffold-core` and the release tool
(`crates/scaffold-release`) parse arguments by hand in three places, each with its own usage text and validation. The
parsers accept malformed invocations: `render scaffold.pkl --root --dry-run` performs a real render, the release
parsers swallow unknown flags or extra positionals, and there is no generated help, completion, reference or man
page. Issue #463 evaluated clap for the parser and proposed it in [ADR-0039](0039-replace-the-hand-written-cli-parsers-with-clap.md);
issue #462 evaluates `jdx/usage`, which also promises one KDL definition behind parsing, help, completions, Markdown,
man pages and typed clients, and overlaps the clap choice.

## Decision

Define the commands of `scaffold-cli`, `scaffold-core::backlog` and `scaffold-release` with `usage-rs` derive as the
single source of truth for parsing, help and native completions. Export the declaration as a usage KDL spec through
the binary's `__usage_spec__` endpoint, and use the `usage` CLI (pinned in `mise.toml`, 7.6.0 at the time of the
decision) to generate Markdown reference, man pages and shell completions and to run `lint` and `diff` checks from
that export. Keep the semantic validations that are not one token (`--ecosystem`, `--features`, whole numbers,
`validate_for`, the migrate choice and conflict rules) in application code, keep exit codes 0/1/2/3/4, and keep
`--version` printing the bare version. The KDL is an exported artifact, not a hand-edited source or a runtime input.
Do not adopt clap, `clap_complete`, `clap_mangen` or `clap_usage`. This supersedes ADR-0039.

## Alternatives considered

- **Keep the hand-written parsers.** Smallest diff, no dependency, exact error wording and the flat permissive flags
  stay. Rejected for the reasons in ADR-0039: the swallowed option values turn a dry run into a write, the release
  parsers ignore unknown inputs, and the three copies drift. No generated help, completions or reference come with
  them.
- **clap derive (ADR-0039, issue #469).** Mature and familiar, with the same safety gain and per-command help, but in
  the same isolated measurements clap derive added about 0.43 MB and 46.8 s of clean release build time against
  about 0.27 MB and 25.4 s for usage-rs. It also needs `clap_complete`, `clap_mangen` or `clap_usage` before one
  declaration produces docs and man pages; `clap_usage` brings `usage-lib` into the export path. With usage-rs the
  derive and the spec come from the same declaration.
- **clap derive plus `clap_usage` export and the usage CLI for docs.** Keeps clap as parser and gets generated
  reference from the export, but carries both the clap runtime and the bridge's usage-lib dependency for no gain over
  usage-rs's own spec emission. Rejected as a second parser/exporter layer to maintain.
- **KDL only, parsed at run time with `usage-lib` or `usage-dynamic`.** Makes one KDL file literal for both binaries,
  but discards typed Rust structs and compile-time flag names, needs hand-written mapping and validation anyway, and
  puts a larger parser/generator dependency tree in the shipped binary. `usage-rs` deliberately does not read KDL at
  run time. Rejected; the KDL stays the export and interchange format.
- **usage CLI only (shebang or comment specs).** Fits scripts, not the Rust binaries; the runner and release tool
  would need the external `usage` binary at run time or a rewrite as a script. Rejected.

## Consequences

- Parsing becomes stricter and safer: an option followed by another option is a missing-value error (`--root
  --dry-run` no longer renders for real), unknown flags and extra positionals are rejected when `unknown_flags =
  "error"`, every command gets `--help` (exit 0), and flags that do not belong to a command are no longer ignored.
  The `render --json` test and the `snapshot` `out extra` acceptance change deliberately.
- Error wording becomes clap-shaped and the aggregated `USAGE` text is replaced by per-command help. Around 18 runner
  parser tests, the backlog parser test, about 25 release-tool test functions and the wording scenarios in
  `features/cli.feature`, `features/init.feature` and `features/migrate.feature` move; the semantic validation tests
  stay. Keeping the exact migrate-on-init sentences needs a hidden field or pre-parse check because `init` no longer
  parses `migrate`'s flags.
- The shipped binaries link `usage-rs`, `usage-argv` and `usage-derive` (MIT, allowed by `deny.toml`); the proc-macro
  chain `proc-macro2`, `quote`, `syn` and `unicode-ident` is build-time and already in the lockfile. The measured
  cost in an isolated stripped release binary is about +0.27 MB and +25 s clean build against the hand parser
  (0.16 MB/21 s less than clap derive), and the real workspace delta is smaller because shared crates are already
  built. Usage-argv carries one reviewed `unsafe` FFI module for terminal width; the facade and derive forbid unsafe.
- `--version` needs an explicit intercept: the built-in version action prints `pantheon-scaffold <version>`, while
  the rendered upgrade workflow compares the bare version. The wrapper handles `Error::Version` itself and prints
  the bare version, guarded by a unit test and feature scenario; the built-in `-V` spelling becomes available as an
  additive help entry.
- The `usage` CLI is pinned in `mise.toml` and used only for generation and checks in this repository, not shipped
  to consumers. It is MIT; installing it through mise follows the existing lock-provenance pattern and needs no
  workflow action for `zizmor`. A repo-local check regenerates the committed Markdown reference and compares it,
  complementing `Docs drift`. Generated shell completions from the CLI call `usage` at Tab time; if the runner ships
  a `completion` subcommand, it uses usage-rs's native scripts and calls the binary instead.
- Maturity risk is accepted with pins: one maintainer, rapid v7 releases (15 releases from v7.0.0 on 14-10-2026 to
  v7.6.0 on 08-12-2026), and a growing KDL vocabulary where specs can declare `min_usage_version`. Pin `usage-rs` in
  `Cargo.lock` and the `usage` CLI in `mise.toml` together and regenerate the reference on upgrade; `usage diff`
  reports interface changes, not generator changes. If the churn becomes unacceptable, ADR-0039's clap path is the
  fallback.
- No Builtin, contract or rendered consumer file changes, and the rendered workflows use only supported flags and the
  bare `--version`. The implementation is tracked in [#474](https://github.com/pantheon-org/pantheon-scaffold/issues/474);
  the clap implementation issue #469 is closed as superseded.

## Evidence

- [usage-evaluation.md](../usage-evaluation.md) (prototype scope, behaviour differences, the six questions, generated
  artifact sizes, build/size measurements and cost).
- Issue [#462](https://github.com/pantheon-org/pantheon-scaffold/issues/462), the clap spike
  [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463), [clap-evaluation.md](../clap-evaluation.md),
  [ADR-0039](0039-replace-the-hand-written-cli-parsers-with-clap.md) (superseded) and the implementation issue
  [#474](https://github.com/pantheon-org/pantheon-scaffold/issues/474).
- [`crates/scaffold-cli/src/lib.rs`](../../crates/scaffold-cli/src/lib.rs),
  [`crates/scaffold-core/src/backlog.rs`](../../crates/scaffold-core/src/backlog.rs),
  [`crates/scaffold-release/src/lib.rs`](../../crates/scaffold-release/src/lib.rs),
  [`pkl/Builtins/upgrade/Builtin.pkl`](../../pkl/Builtins/upgrade/Builtin.pkl).
