# clap as the argument parser for the runner and the release tools

Issue [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463). Investigation only: nothing in the
repository changed, and no dependency was added. Checked on 16-12-2026 against clap 4.6.7 (the version already in
`Cargo.lock` through cucumber) and `clap_complete` 4.6.9, with a throwaway crate outside the repository on the pinned
Rust 1.96.1 toolchain.

## Recommendation: no-go for now

Keep the hand-written argument parsers in `scaffold-cli`, `scaffold-core::backlog` and `scaffold-release`. Do not add
clap, `clap_complete` or `clap_mangen`.

The prototype could preserve the exit-code contract (0 ok, 1 error, 2 usage, 3 refused, 4 drift), but not the wording
of a usage error, the single aggregated `USAGE` text, the permissive shared flags of the runner, or the bare version
output of `--version` without a wrapper layer and special cases. Preserving the current contract would leave more code
than the parsers it replaces, and accepting clap's wording would change tests, feature scenarios and a rendered
consumer workflow for a feature (help and shell completion) that nobody has asked for yet. The decision is
[ADR-0039](adr/0039-keep-the-hand-written-cli-parser-instead-of-adopting-clap.md).

Look at clap again if [issue #462](https://github.com/pantheon-org/pantheon-scaffold/issues/462) chooses `usage-rs` or
a `usage` plus clap combination, if generated help or completions become a requirement, or if the project decides the
current error wording is not part of its contract.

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
layout. To keep the old output the application must discard clap's rendering and rebuild the message from
`ErrorKind` and `ContextKind`. That translation is version-coupled to clap's error internals, and the per-argument
detail (`--root` versus `--url`, and `--attempts` versus `--max-age-days` inside a custom value parser) has to be
passed back in by hand. The current `USAGE` constant and its exact tests would stay either way.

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
  init options). It is clear and standard, but it is a second description beside the `USAGE` constant, and the
  current aggregate `USAGE` has the exit-code legend at the top which clap's format does not carry unless the
  command's about/after-help text is written by hand.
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
the core library and both binaries, and still leaves the per-command option sets to describe. If clap were ever
adopted, doing `scaffold-cli` first behind its existing `run` and `parse_flags` boundary is smaller than touching all
three at once, and the release tool can stay on its hand parsers until the runner proves the shape.

Tests and documents that would move under the "accept clap wording" path, before any code changes:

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

Under the "preserve wording" path, the existing message tests can stay only if `parse_flags`/`parse_args` keep their
`Result<_, String>` signatures and translate clap errors back into the old strings. That wrapper plus the clap
definitions plus the retained semantic validation is more code than the current parsers: `parse_flags` and its
dispatch are about 150 lines today, and the release parsers about 300. The prototype's definitions for the whole
runner were already roughly 200 lines of structs and attributes before mapping to `Flags` or translating errors.

The lockfile and supply chain are mild in themselves: clap 4.6.7 is already in `Cargo.lock` as a dev dependency of
`cucumber`, and its MIT/Apache-2.0 licence is already allowed in `deny.toml`. Adding it to a shipped crate changes the
graph of the binaries and adds the package to the release build; `clap_complete` adds a new package
(`clap_complete` 4.6.9 depends only on the clap already present), and `clap_mangen` adds more. None of them changes
`cargo deny`'s policy, only its inventory and lockfile entries.

Mutation testing would gain the mapping and wrapper functions as mutants. The current parser tests already cover the
branches; if exact-message assertions are replaced by clap's own tests, the wrapper's branch coverage needs new tests,
otherwise the mutation baseline in `.cargo/mutants.toml` grows. No `.cargo/mutants.toml` exception was needed in the
prototype, because the prototype is not in the tree.

## 5. Derive against builder for this repository's tests

Both forms keep parsing injectable. In the binary, `main` still reads `std::env::args().skip(1)` and passes a
`&[String]`; inside the library:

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
form changes clap's parsing, error text or help format, so the recommendation is the same for both. If the project
ever accepts clap's wording, the builder is the smaller dependency and produces a slightly smaller binary; derive is
the more idiomatic clap style for many subcommands.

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

What adopting clap would gain: generated per-command help, standard option syntax (`--flag=value`, options before
positionals, `--`), one place to declare flags for new subcommands, and `clap_complete` for free if a completion
command is added. It would also make the parser and help agree by construction, which the current `USAGE` string and
`parse_flags` do not guarantee.

What it would lose: the exact wording and aggregated usage text that the tests and features assert; the flat
permissive flag handling across commands; the bare `--version` contract that rendered consumers use; the tiny release
build and no runtime dependency; and a direct path to a single CLI specification before
[issue #462](https://github.com/pantheon-org/pantheon-scaffold/issues/462) decides whether `jdx/usage` should own the
definition. `usage-rs` has a clap migration path and can wrap or generate a clap command, so if the project chooses
`usage` it could bring clap in under one spec for parsing, help, completions and docs together; choosing clap now
would either preempt that or create a second definition to keep in sync. The hand-written parsers are small enough
that the maintenance cost is low today, and the issue's own stop condition is met: preserving the wording and exit
codes costs more wrapper code than the parser it replaces.

If it is revisited, the smallest adoption is: one crate (`scaffold-cli`) first; accept clap's usage-error wording and
update that crate's tests and `features/cli.feature` (the exit code stays 2); keep `--version` printing the bare
version by disabling clap's flag and handling it explicitly, with a test that catches the regression; keep the
semantic validations in `validate_for` and the migrate checks; and leave `scaffold-release` and
`scaffold-core::backlog` hand-parsed until the runner proves it. Add `clap_complete` only when a completion command
and its install instructions are wanted, and do not add `clap_mangen`.
