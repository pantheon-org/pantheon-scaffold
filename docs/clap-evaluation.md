# clap as the argument parser for the runner and the release tools

> Superseded: the parser choice recorded here was replaced by [ADR-0040](adr/0040-define-the-clis-with-usage-rs-and-export-a-usage-spec.md), which records why usage-rs is adopted instead of clap. The measurements and prototype evidence below remain the #463 record.

Issue [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463). Investigation only: nothing in the
repository changed, and no dependency was added. Checked on 16-12-2026 against clap 4.6.7 (the version already in
`Cargo.lock` through cucumber) and `clap_complete` 4.6.9, with a throwaway crate outside the repository on the pinned
Rust 1.96.1 toolchain.

## Recommendation: adopt clap derive

Replace the hand-written argument parsers in `scaffold-cli`, `scaffold-core::backlog` and `scaffold-release` with clap
derive. Keep the semantic validations that are not a single token (`--ecosystem`, `--features`, whole numbers,
`validate_for`, the migrate choice and conflict rules) in application code. Keep the consumer contract: exit codes 0
ok, 1 error, 2 usage, 3 refused, 4 drift; all existing commands and documented flags; and `--version` printing the
bare version. Accept clap's usage-error wording and per-command help, and update the tests, feature scenarios and docs
that assert the old wording. Do not add `clap_complete` or `clap_mangen` now.

Keeping the hand-written parsers would reproduce the exact error text and aggregated usage with a smaller diff.
They also accept malformed invocations and can do the wrong thing, as the cases below show; a mature parser refuses
them instead, and that safety gain outweighs the cost. The cost of adoption is measured in the last section, and the
implementation is tracked in [issue #469](https://github.com/pantheon-org/pantheon-scaffold/issues/469); the decision
is [ADR-0039](adr/0039-replace-the-hand-written-cli-parsers-with-clap.md).

## The hand-written parsers' safety gaps

These are cases where the current parser accepts input instead of refusing it; the clap prototype rejects them.

- `crates/scaffold-cli/src/lib.rs:193-198` reads the next token as an option value whenever it is non-empty, without
  checking whether it is another option. `pantheon-scaffold render scaffold.pkl --root --dry-run` therefore sets
  `root` to `<cwd>/--dry-run` and leaves `dry_run` false: the command performs a real render rather than a dry run.
- The same shape is in `crates/scaffold-release/src/update_pins.rs:369-386` (`--pins --no-write`), `notify.rs:132-166`
  (`--message-file --dry-run`), `crates/scaffold-core/src/backlog.rs:671-676` and
  `crates/scaffold-release/src/backlog.rs:135-139` (`--issues --dry-run`).
- `crates/scaffold-release/src/build_rust.rs:169-185` ignores unknown flags and keeps the first occurrence of a flag.
  `crates/scaffold-release/src/baseline/snapshot.rs:57`, `compare.rs:19` and `packaged.rs:21` ignore extra positionals;
  `crates/scaffold-release/src/baseline/tests.rs:452` pins `out extra` as accepted.
- `crates/scaffold-cli/src/lib.rs:123-226` is one flat parser for every command, so irrelevant flags are accepted and
  ignored; `contract_json_prints_the_contract_and_the_flag_means_nothing_to_other_commands` pins `render --json`.
- `crates/scaffold-cli/src/main.rs:2` and `crates/scaffold-release/src/main.rs:2` call `std::env::args()`, which
  panics on a non-UTF-8 argument instead of reporting a usage error; clap parses OS arguments and reports the error.

Correcting these is the main gain of the switch. Exact-wording compatibility is asserted by our own tests, not by the
consumer contract beyond the `--version` line, which is kept explicitly.

## What the prototype covered

One throwaway crate, outside the checkout, with two binaries:

- `pantheon-scaffold` with clap derive covering every command of `crates/scaffold-cli/src/lib.rs`: `contract`,
  `render`, `check`, `doctor`, `detach`, `latest`, `freshness`, `upgrade`, `init`, `migrate` and `backlog` (`render`
  and `publish`), plus a `completion <shell>` command. Value parsers carried the current `--ecosystem`, `--features`
  and whole-number rules. `args_override_self(true)` was set so a repeated scalar option keeps the last value.
- `scaffold-release` with clap derive covering `release-assets` (`version`, `check-tag`, `checksums`), `notify`,
  `build-rust`, `baseline` (`snapshot`, `check`) and `promote` (`check`, `promote`).

The builder form was measured separately for size and compile time. Derive and builder produce the same parser
behaviour because clap derive expands to the builder; the difference is code shape, not what clap accepts or prints.

## 1. The current CLI contract against clap

The exit-code contract survives: `try_parse_from` returns an error whose use of stderr maps to 2, and help or version
to 0. One difference matters for the repository's own style: `run(args, cwd, out, err)` passes separate writers, while
`clap::Error::print` writes to the process's stderr. The error has to be rendered and written to `err` instead. That is
small, but it is already a wrapper rather than a direct clap entry point.

The wording and shape of a usage error do not survive without translation:

| Case | Today | clap 4.6.7 prototype |
|---|---|---|
| Unknown option | `unknown option --nope` followed by the 12-line `USAGE` | `error: unexpected argument '--nope' found` followed by a per-command `Usage:` line and `For more information, try '--help'.` (and sometimes a `tip:`) |
| Unknown command | The 12-line `USAGE` only | `error: unrecognized subcommand 'nope'` plus clap's usage |
| Missing option value | `--root needs a value` plus `USAGE` | `error: a value is required for '--root <ROOT>' but none was supplied` |
| Bad number | `--attempts needs a whole number of at least 1` plus `USAGE` | `error: invalid value '0' for '--attempts <ATTEMPTS>': --attempts needs a whole number of at least 1` |
| Bad `--ecosystem` | `--ecosystem must be rust, typescript, python or go, not "elixir"` plus `USAGE` | `error: invalid value 'elixir' for '--ecosystem <ECOSYSTEM>': --ecosystem must be ...` |
| Bad `--features` | `--features must be default or all (the package's features option, not a list of cargo features), not "foo,bar"` plus `USAGE` | `error: invalid value 'foo,bar' for '--features <FEATURES>': --features must be default or all ...` |
| Missing config | The 12-line `USAGE` only | `error: the following required arguments were not provided:` plus the command's usage |
| `--help` / `-h` | Not a command: prints `USAGE` and exits 2 | Prints generated help on stdout and exits 0; a bare `help` subcommand also exists |
| `--version` | `0.5.2` | `pantheon-scaffold 0.5.2`, and `-V` is added |

The clap errors keep the old sentence only as a suffix, and the aggregated usage text is replaced by one per-command
layout. Preserving the old output would require discarding clap's rendering and rebuilding the message from
`ErrorKind` and `ContextKind`, a translation coupled to clap's error internals; the recommendation instead accepts
clap's wording and moves the assertions with it. The alternative is not chosen: it buys exact wording at the cost of
more wrapper code and less safety gain.

Other accepted forms differ in both directions:

- clap accepts `--root=foo`, options before positionals (`render --dry-run config.pkl`, `upgrade --config c.pkl
  0.2.0`, `doctor --root x config.pkl`), and `--` as an end-of-options marker. The current parser rejects all three
  or treats the first token after the command as the config. These are expansions, not breakages, but they change
  what "usage error" means.
- clap rejects an option repeated where the current parser takes the last value, unless `args_override_self(true)` is
  set. With it, repeated scalar flags keep the last value as today; repeated multi-value flags (`--keep`,
  `--overwrite`, `--allow-local-package`, `--git-dependency-ignore`) work naturally.
- clap scopes flags to subcommands, while `parse_flags` in `crates/scaffold-cli/src/lib.rs` is one flat parser shared
  by every command and silently ignores flags that do not apply. There is an explicit test that `render --json` still
  renders, and flags such as `--write` or `--ecosystem` are accepted on other commands too. Matching this with clap
  means flattening every flag onto every subcommand, which makes each help page list all 30 options, or changing the
  behaviour and the test.
- In `scaffold-release`, several hand parsers are more permissive than clap: `baseline snapshot` and `packaged` accept
  and ignore a fourth positional (a test pins `out extra`), `compare` accepts extras, `build-rust` keeps the first
  `--target` and ignores unknown flags, and `snapshot` treats any unknown token as positional. Clap rejects all of
  these. That tightening is probably good, but it is a behaviour change in tools whose tests pin the old behaviour.

## 2. Validation and conflicts

clap can express type and enum parsing and conflicts (`conflicts_with`), but its wording is still its own. The
prototype put the current `--ecosystem`, `--features` and whole-number rules into custom `value_parser` functions and
the old sentence survived only inside clap's `invalid value` wrapper. It also did not know which flag was being
parsed: `--max-age-days 0` would have printed `--attempts needs ...` unless each option got its own parser or a
custom `TypedValueParser`.

Everything that is not a single value stays in the application either way:

- `--accept-builtins` with `--as-presets` is refused with a sentence explaining the choice.
- `--as-presets`, `--accept-builtins`, `--keep` and `--overwrite` belong to `migrate`, and `init` names the flag that
  belongs elsewhere.
- `init` and `migrate` reject more than one `--allow-local-package`.
- `migrate` validates `--keep` and `--overwrite` against the files that actually drifted, after evaluation.
- the `ecosystem`/`toolchain`/`binary`/`skills` rules in `validate_for` print their own messages.

Moving the flag-exclusion rules into clap would replace those sentences with `unexpected argument ... found` and
break the feature scenarios that assert them (`features/init.feature`, `features/migrate.feature`). Keeping them in
code keeps the existing validation, so clap replaces only the tokenisation and value plumbing, not the rules.

## 3. `--help`, `--version`, completions and man pages

- **Help.** clap prints per-command help (`render --help` lists its arguments and options; `init --help` lists all
  init options). It is clear and standard and is a gain of adoption; the current aggregate `USAGE` has the exit-code
  legend at the top, which clap's format can carry through `about`/`after_help` text if wanted. `--help` and `-h`
  become valid (exit 0) where they are currently a usage error (exit 2).
- **Version.** clap prints `<name> <version>` and adds `-V`. This is not cosmetic: the `upgrade` Builtin renders
  `current="$(mise x -- pantheon-scaffold --version)"` into every consumer repository
  (`pkl/Builtins/upgrade/Builtin.pkl:67`), and the release workflow checks the same equality. A bare version is part
  of the consumer contract. It can be preserved by disabling clap's version flag and handling `--version` by hand
  (or with a custom argument), which gives back a small wrapper and a custom help line.
- **Completions.** `clap_complete` 4.6.9 adds one crate to `Cargo.lock` (it depends on the clap already in the lock),
  and generates scripts for bash, zsh, fish and others. For the prototype's subset it produced 836 lines for bash, 560
  for zsh and 163 for fish. Delivering them needs a new `completion <shell>` subcommand or a release-time artifact
  plus a step in `docs/runner-install.md` telling a person where to put the script. The runner is normally invoked as
  `mise x -- pantheon-scaffold` or from CI workflows, and there is no shell hook in the current install path. The
  sibling repositories added a `completion` subcommand for shells they use directly; that is not evidence this
  repository's workflow needs one yet. `scaffold-release` is an internal tool, so completions there are lower value
  still.
- **Man pages.** `clap_mangen` is not in the lock and would add its own dependency tree. The reference is the
  Markdown in `docs/` and `--help`; no consumer has asked for man pages. Not worth a build step.

## 4. Migration cost

Three parsers are involved, and they can move separately, but not cleanly:

1. `crates/scaffold-cli/src/lib.rs` (`USAGE`, `parse_flags`, the dispatch and `prepare` validations).
2. `crates/scaffold-core/src/backlog.rs` (`backlog <render | publish>`).
3. `crates/scaffold-release/src/` (`lib.rs` `ALL_USAGE` and `release-assets`, plus `notify`, `promote`, `backlog`,
   `not_doing`, `update_pins`, `smoke`, `build_rust` and the five `baseline` commands).

`scaffold-release::backlog` is a second copy of a similar parser with different actions (`check` instead of `publish`).
A single shared parser would need a home in `scaffold-core` or a new crate; that makes clap a runtime dependency of
the core library and both binaries, and still leaves the per-command option sets to describe. The implementation in
[#469](https://github.com/pantheon-org/pantheon-scaffold/issues/469) can do `scaffold-cli` first behind its existing
`run` and `parse_flags` boundary and make sure the shape works before converting `scaffold-release` and the core
backlog command.

Tests and documents that move under the adopted path:

- `crates/scaffold-cli/src/lib.rs` tests that assert exact parser messages or the full `USAGE` text, including
  `a_bad_option_prints_the_message_and_the_usage`, `a_number_option_needs_a_whole_number_of_at_least_one`,
  `a_value_option_needs_a_value`, `an_unknown_option_is_named`, `features_refuses_anything_else_and_says_it_is_not_cargos_list`,
  `the_ecosystem_is_rust_typescript_python_or_go_and_nothing_else`, `no_command_or_an_unknown_one_or_a_missing_config_is_a_usage_error`,
  `keep_and_overwrite_repeat_and_each_needs_a_path`, `init_reads_its_options`, and the `render --json` expectation in
  `contract_json_prints_the_contract_and_the_flag_means_nothing_to_other_commands`.
- `features/cli.feature` (the unknown option scenario asserts `unknown option --nope`), and the error-text scenarios
  in `features/init.feature` and `features/migrate.feature` that name the parser's messages. The exit-code-only
  scenarios stay.
- `crates/scaffold-core/src/backlog/tests.rs` (`usage_names_the_actions_and_the_flags`).
- `crates/scaffold-release/src/lib.rs` (exact `USAGE` / `ALL_USAGE` assertions for `release-assets`, `promote`,
  `baseline`, `smoke` and no-command dispatch), `smoke.rs`, `notify.rs`, `backlog.rs`, `update_pins/tests.rs`,
  `build_rust/tests.rs`, `baseline/tests.rs` and the parse helpers' own unit tests. That is around 25 test functions
  across the release tool, many with loops over several argument lists.
- If `--help` or completions are added: `README.md` and `docs/runner-install.md` for the command and where the
  completion script goes, and `features/cli.feature` for help.

If exact wording were preserved instead, the existing message tests would stay only if `parse_flags`/`parse_args` kept
their `Result<_, String>` signatures and translated clap errors back into the old strings. That wrapper plus the clap
definitions plus the retained semantic validation is more code than the current parsers: `parse_flags` and its
dispatch are about 150 lines today, and the release parsers about 300. The prototype's definitions for the whole
runner were already roughly 200 lines of structs and attributes before mapping to `Flags` or translating errors. The
adopted path drops the translation and accepts clap's output.

The lockfile and supply chain are mild in themselves: clap 4.6.7 is already in `Cargo.lock` as a dev dependency of
`cucumber`, and its MIT/Apache-2.0 licence is already allowed in `deny.toml`. Adding it to a shipped crate changes the
graph of the binaries and adds the package to the release build; `clap_complete` adds a new package
(`clap_complete` 4.6.9 depends only on the clap already present), and `clap_mangen` adds more. None of them changes
`cargo deny`'s policy, only its inventory and lockfile entries.

Mutation testing would gain the mapping functions and the `--version` guard as mutants. The current parser tests
cover the hand-written branches; the mapping from clap matches to `Flags`/`Options` and the bare-version guard need
their own tests, otherwise the mutation baseline in `.cargo/mutants.toml` grows. No `.cargo/mutants.toml` exception
was needed in the prototype, because the prototype is not in the tree.

## 5. Derive against builder for this repository's tests

Both forms keep parsing injectable. The binary's `main` passes the arguments to the library; to stop panicking on a
non-UTF-8 argument it has to read `std::env::args_os()` (or convert with a usage error) rather than `args()`, and
clap parses OS arguments. Inside the library:

```rust
// derive
Cli::try_parse_from(std::iter::once("pantheon-scaffold").to_owned().chain(args.iter().cloned()))
// builder
command().try_get_matches_from(std::iter::once("pantheon-scaffold").to_owned().chain(args.iter().cloned()))
```

Neither reads the real process arguments unless `parse()`/`get_matches()` is called, so the `run(args, cwd, out,
err)` test style survives. Mapping the parse result into the existing `Flags` or per-command `Options` is still
needed in both forms; the current tests call `parse_flags(args, cwd)` and assert `Flags` or a `String` error, so a
thin function with the same signature is the natural seam either way. Derive shortens the declaration and gives
typed structs per command, at the cost of `clap_derive` and its proc-macro build. Builder avoids the proc macro and
keeps one function to inspect in a test, at the cost of more verbose `Arg` definitions and manual extraction. Neither
form changes clap's parsing, error text or help format, so both have the same safety gain. Derive is chosen for the
typed subcommand structs across the 11 runner and 9 release command groups; builder is the fallback if the
proc-macro build cost becomes a problem, and would give back about 29 KB and 10 s in the measured clean build.

## Cost measured on the throwaway crate

Isolated minimal binaries built in release with `strip = true` on Rust 1.96.1, clean target directory each time:

| Binary | Stripped size | Clean release build |
|---|---|---|
| hand-written parser, same tiny interface | 335,840 bytes | 3.47 s |
| clap builder, default features | 740,040 bytes (+404,200, ~+0.40 MB) | 37.04 s |
| clap derive, default features | 769,416 bytes (+433,576, ~+0.43 MB) | 46.84 s |

The workspace already builds serde, regex and other crates, so the real workspace delta is smaller than these
numbers, but clap, its CLI formatting crates and (with derive) the proc-macro chain are new to the release graph
except where shared with existing dependencies. The measurements are order-of-magnitude evidence for the cost of the
dependency, not a promise about the release binary's exact size.

## 6. Gains, losses and the relation to `jdx/usage`

Adopting clap gains the rejection of malformed inputs (option-as-value, unknown flags, extra positionals, non-UTF-8
arguments), generated per-command help, standard option syntax (`--flag=value`, options before positionals, `--`), one
place to declare flags for new subcommands, and `clap_complete` for free if a completion command is added. It also
makes the parser and help agree by construction, which the current `USAGE` string and `parse_flags` do not guarantee.

It costs the exact error wording and aggregated `USAGE` text that some tests and features assert; the flat permissive
flag handling (rejecting an irrelevant flag is safer but is a change); a runtime dependency and the measured build and
binary cost; and a decision that overlaps [issue #462](https://github.com/pantheon-org/pantheon-scaffold/issues/462).
`usage-rs` has a clap migration path and can wrap or generate a clap command, so if #462 chooses `usage` later it can
sit on top of clap or replace it; adopting clap now still leaves that path open, with the caveat that the definition
would move from clap derive to the `usage` spec at that point. The bare `--version` output used by the rendered upgrade
workflow is kept explicitly and guarded by a test; clap's generated version flag must not replace it.

Implementation plan for [#469](https://github.com/pantheon-org/pantheon-scaffold/issues/469): start with
`scaffold-cli` behind its existing `run` and `parse_flags` boundary and accept clap's usage-error wording, updating
that crate's tests and `features/cli.feature` (the exit code stays 2); keep `--version` printing the bare version by
disabling clap's flag and handling it explicitly, with a unit test and feature scenario; keep the semantic
validations in `validate_for` and the migrate checks; then convert `scaffold-core::backlog` and `scaffold-release`.
Add `clap_complete` only when a completion command and its install instructions are wanted, and do not add
`clap_mangen`.
