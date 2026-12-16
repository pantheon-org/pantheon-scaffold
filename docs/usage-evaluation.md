# usage-rs as the CLI definition for the runner and release tools

Issue [#462](https://github.com/pantheon-org/pantheon-scaffold/issues/462). Investigation only: nothing in the
repository changed, and no dependency was added. Checked on 16-12-2026 against `usage-rs` 7.6.0 and the `usage` CLI
7.6.0 (released 08-12-2026) on the pinned Rust 1.96.1 toolchain, in a throwaway crate outside the checkout.

## Recommendation: adopt usage-rs, and use the usage CLI for generated reference

Define the commands of `scaffold-cli`, `scaffold-core::backlog` and `scaffold-release` with `usage-rs` derive. The
Rust declaration is the single source of truth for parsing, help and completions at run time; `__usage_spec__` exports
the same declaration as a KDL usage spec, and the pinned `usage` CLI generates Markdown reference, man pages, shell
completions and `lint`/`diff` checks from that exported spec. Keep the semantic validations that are not one token
(`--ecosystem`, `--features`, whole numbers, `validate_for`, the migrate choice and conflict rules) in application
code. Keep the consumer contract: exit codes 0 ok, 1 error, 2 usage, 3 refused, 4 drift; all existing commands and
documented flags; and `--version` printing the bare version.

This supersedes the clap proposal in [ADR-0039](adr/0039-replace-the-hand-written-cli-parsers-with-clap.md): usage-rs
owns parsing, help and native completions, and the KDL spec is an export rather than a second hand-written input.
clap, `clap_complete`, `clap_mangen` and `clap_usage` are not adopted. [Issue #474](https://github.com/pantheon-org/pantheon-scaffold/issues/474)
tracks the implementation; #469 (adopt clap) is closed as superseded, and [the clap evaluation](clap-evaluation.md) remains
the record of the #463 prototype.

The decision is [ADR-0041](adr/0041-define-the-clis-with-usage-rs-and-export-a-usage-spec.md). The cost is one new
runtime dependency tree (three MIT crates plus proc-macro build time, measured below), a pinned `usage` CLI for
generated files, and the usual wording changes in parser tests and feature scenarios. The follow-up issue is
[#474](https://github.com/pantheon-org/pantheon-scaffold/issues/474).

## What the prototype covered

One throwaway crate outside the checkout, with two derived roots:

- `pantheon-scaffold` covering every command of `crates/scaffold-cli/src/lib.rs`: `contract`, `render`, `check`,
  `doctor`, `detach`, `latest`, `freshness`, `upgrade`, `init`, `migrate` and `backlog` (`render` and `publish`).
  The repository's `Ecosystem`, `--features` and whole-number rules were custom `FromStr` types; `root` defaults
  were resolved against the process directory in application code, as they must be.
- `scaffold-release` covering `release-assets` (`check-tag`, `version`, `checksums`), `promote` (`check`, `promote`),
  `update-pins`, `smoke`, `baseline` (`snapshot`, `compare`, `freeze`, `packaged`, `check`), `build-rust`,
  `not-doing` (`render`, `check`, `due`), `backlog` (`render`, `check`) and `notify`.

The prototype held 1,183 lines of Rust including 8 behaviour tests, all passing. `usage lint` reported no issues on
either exported spec, `usage diff` on the runner spec against itself reported no breaking changes, and the runner
spec round-tripped through `usage-lib`'s `Spec` parser. All 18 representative release invocations parsed, and the
malformed cases below were refused with exit code 2.

## 1. The current CLI contract against usage-rs

Usage-rs expresses every current command, subcommand, positional, repeatable flag (`--allow-local-package`,
`--git-dependency-ignore`, `--keep`, `--overwrite`), default (`--attempts 3`, `--max-age-days 30`) and choice
(`--ecosystem`, `--features`, `--api`, `--target`). It also expresses `init` and `migrate` sharing one `InitArgs`
through `flatten`, which becomes a KDL `flagset` and `use` in the exported spec. Its flags default to the current
`--flag value` grammar and last-one-wins for repeated scalar options; `args_override_self = true` makes that explicit.

The differences that matter are these:

- **Unknown flags are accepted as values by default.** Usage-rs deliberately treats an unrecognised flag-like word as
  a positional unless the root says `unknown_flags = "error"`. The adoption must set `unknown_flags = "error"`; with
  it, `detach --nope` is refused just as clap refused the same cases in #463.
- **Flags are scoped to a command.** The current `parse_flags` is one flat parser shared by every command, so
  `render scaffold.pkl --json` renders and `init --as-presets` reaches a semantic message. A derived command tree
  refuses an irrelevant flag at parse time. That is the same deliberate tightening as ADR-0039; either accept the new
  wording and update the two `features/migrate.feature` scenarios, or keep the specific migrate-on-init message with a
  hidden field or pre-parse check. Keeping the current message for `--as-presets` and `--accept-builtins` on `init`
  needs one of those, because a derived `init` no longer parses `migrate`'s flags.
- **Runtime defaults stay in code.** `--root` defaults to the process directory and `--cache-dir` to
  `<root>/.pkl-gen/cache`; neither is a static literal in a portable spec. `Option<PathBuf>` plus resolution in
  `invocation` keeps them, and the exported spec correctly shows no misleading default. The `init`/`migrate`
  ecosystem default (`rust` when `--toolchain` is given, else `typescript`) and every `validate_for` rule stay in
  Rust.
- **Custom `FromStr` types keep value rules.** `Ecosystem`, `Features` and `WholeNumber` reproduce the current
  accepted values and messages inside usage-rs's `invalid value` wrapper. Adding `allow_negative_numbers` lets `-2`
  reach the number parser and keep the whole-number sentence; without it, a detached `-2` is refused earlier as a
  missing value (still exit 2).
- **Empty values differ.** `--root ""` and `--root=` bind an empty path, which resolves to the process directory,
  where the hand parser refused an empty value; `--features ""` reaches `FromStr` and reports the value error where
  the hand parser said it needed a value. Both still exit 2; preserving the old refusal needs a non-empty newtype.
- **`--version` needs an explicit intercept.** Declaring `version = VERSION` gives usage-rs the built-in `--version`
  and `-V`, and `parse_from` returns `Error::Version`. Our wrapper prints the bare `VERSION` for it, satisfying the
  rendered upgrade workflow (`pkl/Builtins/upgrade/Builtin.pkl`), while the generated help adds the `-V` spelling.
- **`init` and `migrate` duplicate `--allow-local-package` handling.** The current runner refuses two occurrences
  with its own sentence. A `Vec<PathBuf>` field plus the existing check preserves that; an `Option<PathBuf>` would
  instead let the last value win.
- **Extra positionals and undocumented spellings tighten.** `baseline snapshot tree bin out extra` is accepted today
  (a test pins it), and `smoke` accepts an undocumented `--binary` fallback when the first positional is missing;
  derived commands refuse both. These are safety gains in the same class as #463.
- **What the derive cannot do at run time.** `usage-rs` does not read a KDL spec at run time: the derive compiles
  static tables, and KDL is the export format. If the KDL file itself must be the source parsed by the binary, that
  needs `usage-lib` or `usage-dynamic` instead of `usage-rs`. That is weighed below and not recommended.

The malformed invocations the hand parser swallowed are refused:

| Command line | Current behaviour | usage-rs prototype |
|---|---|---|
| `render scaffold.pkl --root --dry-run` | `--root` becomes `<cwd>/--dry-run`, a real render runs | `error: a value is required for '--root <DIR>' but none was supplied`, exit 2 |
| `detach --nope` | `unknown option --nope` and the 12-line `USAGE` | `error: unexpected argument '--nope' found`, per-command usage, exit 2 |
| `render scaffold.pkl --json` | accepted and ignored | `unexpected argument '--json' found`, exit 2 |
| `backlog render --dry-run` | rejected as an unknown argument | `unexpected argument '--dry-run' found`, exit 2 |
| `--attempts 0` | hand-written message plus `USAGE` | `invalid value '0' for '--attempts': needs a whole number of at least 1`, exit 2 |
| `notify --message-file --dry-run` | `--message-file` takes `--dry-run` as its file | missing value for `--message-file`, exit 2 |

## 2. Runtime comparison with the hand-written parser and clap

`usage-rs`'s default features give the derive, spec emission, help rendering and clap-shaped diagnostics, and depend
only on `usage-argv` (no dependencies) and `usage-derive` (proc macro, using `proc-macro2`, `quote`, `syn` and
`unicode-ident`). No third-party crate reaches a successful parse; `completions` is an optional feature with no new
third-party dependency. The crates are edition 2024 and Rust 1.91 MSRV, satisfied by this repository's 1.96.1 pin.

Compared with the hand parser:

- **Exit codes survive.** `parse_from` returns a value or `Error`; our wrapper renders help to the injected `out`
  writer with exit 0, renders failures to `err` with exit 2, prints the bare version for `Error::Version`, and leaves
  0/1/3/4 to the application. The existing `run(args, cwd, out, err)` test seam survives because parsing stays
  injectable (`parse_from` takes borrowed words and never reads process arguments). `parse()` itself would print to
  process stdio and exit 2 on a usage error, so the wrapper uses `parse_from`, `render_help_styled` and
  `render_failure_plain` instead.
- **Error wording changes** to clap-shaped `error: …` messages with `For more information, try '--help'.`; the
  aggregated `USAGE` text is replaced by per-command usage. Only the bare `--version` output and the exit codes are
  consumer contracts; the rest is asserted by this repository's tests and moves with them, as in ADR-0039.
- **Help is generated per command**, `-h`/`--help` and a `help` subcommand become valid (exit 0), and the built-in
  `-V` is additive.
- **`__usage_spec__`** is answered before parsing, and the optional `completion` surface answers hidden
  `__complete_word__` requests from the compiled tables without a `usage` binary.

Measured on Rust 1.96.1 in isolated stripped release binaries with the same tiny interface (two subcommands, one
value flag, one positional):

| Binary | Stripped size | Clean release build |
|---|---|---|
| hand-written parser | 335,600 bytes | 0.84 s |
| usage-rs derive, default features | 610,464 bytes | 25.4 s |
| clap derive, default features (from #463) | 769,416 bytes | 46.8 s |

Usage-rs adds about 0.27 MB and 25 s in that isolated test, roughly 0.16 MB and 21 s less than the clap derive
prototype. The workspace already has `syn`, `quote`, `proc-macro2` and `unicode-ident` in `Cargo.lock`, so the real
delta is smaller; the shipped graph gains `usage-rs`, `usage-argv` and `usage-derive`. Usage-argv contains one
reviewed `unsafe` FFI module for terminal width (`argv/src/tty.rs`, `ioctl`/Windows console APIs) under
`deny(unsafe_code)`; the facade and derive forbid unsafe.

## 3. What the usage CLI generates, and how to keep it in sync

Against the exported runner spec (183 lines of KDL, 6.6 KB), `usage` 7.6.0 generated:

| Artifact | Size | Command |
|---|---|---|
| Markdown reference | 236 lines, 7.6 KB | `usage generate markdown -f spec --out-file reference.md` |
| Man page | 459 lines, 9.0 KB | `usage generate manpage -f spec --out-file pantheon-scaffold.1` |
| Bash completion | 288 lines, 11.5 KB | `usage generate completion bash pantheon-scaffold --file spec` |
| Zsh completion | 301 lines, 11.0 KB | `usage generate completion zsh pantheon-scaffold --file spec` |
| Fish completion | 252 lines, 9.7 KB | `usage generate completion fish pantheon-scaffold --file spec` |

The CLI also has `generate json`, `generate json-schema`, `generate sdk` (TypeScript and Python subprocess clients),
`mcp`, `lint` and `diff`. `usage lint` checks duplicate flags/subcommands, argument ordering, missing help, examples
that do not parse and a spec that is otherwise invalid; `usage diff --breaking` compares two specs and exits 1 on a
breaking interface change; `usage explain` reports how a command line bound, including when it failed. It has no
`generate --check` mode, so keeping committed generated files in sync needs a small check that regenerates to a
temporary file (or stdout) and compares it with the committed page, for example in a repo-local `hk` step or CI job.
That check is complementary to `Docs drift`: `Docs drift` says a changed source touched its page; a generated
reference check says the page matches the CLI. It need not run in every CI job — one job on the runner's PR job is
enough, and it does not reach consumers because the reference is this repository's own documentation.

The `usage` CLI must be pinned, e.g. `usage = "7.6.0"` in `mise.toml` with its lockfile, for the same reason as
`rumdl`/`lychee`; different versions can change generated output. It is an MIT tool, 19.3 MB as the universal
macOS binary, with a larger Cargo graph (Tera, regex, tokio/rmcp) if built from source; installing it through mise
uses its published binary and lock provenance, and adds no GitHub Action for `zizmor` to audit. If a workflow instead
downloads it directly or uses an action, that install should follow the existing pinned-download-and-digest pattern
and be covered by `zizmor`. The generated shell scripts themselves call the `usage` CLI at Tab completion time; the
native `usage-rs` completion scripts are much smaller (10.6 KB bash, 5.9 KB zsh, 3.5 KB fish) and call the binary
directly, so if the runner ships a `completion` subcommand, prefer that over the external-CLI scripts. Whether to ship
that subcommand now is a separate, additive decision; the current install path uses `mise x -- pantheon-scaffold`.

## 4. One definition across crates, and the alternatives

The KDL export has one `bin` and one command tree, so each binary naturally exports its own spec:
`pantheon-scaffold` and `scaffold-release` are separate tools with separate roots. With `usage-rs`:
`scaffold-cli` defines the runner root and its commands; `scaffold-core::backlog`'s parser is replaced by `Args`
structs declared in the CLI or a small shared CLI-spec module and called with parsed action/options; `scaffold-release`
defines its own root. Shared argument groups (`InitialiseArgs`, `BacklogIssues`, etc.) can be declared once in a
small workspace crate or module and `flatten`ed into both roots. That was verified with a second crate exporting a
`SharedArgs` type: the importing crate's spec emitted a `flagset` and `use`, and the flag parsed. A single combined
spec would require putting the release commands into the runner and using `view` or multicall to expose a second
name, which would ship release-only code in every consumer's runner; not worth it for one exported document.

| Option | Parser and source | Generation | Cost and verdict |
|---|---|---|---|
| Keep hand parsers | `parse_flags` and per-module parsers; `USAGE` text | none | Smallest diff, exact wording, but retains the swallowed-flag bugs and has no help/completions/docs; not chosen, as ADR-0039 concluded. |
| **usage-rs derive + usage CLI** | Rust types are the source; static tables parse, help, complete | KDL export feeds `usage` CLI for Markdown/manpages/completions/lint/diff | Chosen. Zero third-party runtime deps beyond `usage-*`; smaller/simpler than clap; Rust source, KDL export. |
| clap derive (`#469` / ADR-0039) | clap command is the source | `clap_complete`/`clap_mangen` or `clap_usage` export | Superseded. A stronger established ecosystem, but adds clap's proc-macro/runtime graph (measured +0.43 MB/+47 s) and needs a second exporter for docs/completions/manpages. |
| clap derive + `clap_usage` + usage CLI | clap source, exported to KDL | usage CLI from the export | Same runtime and dependency cost as clap plus `usage-lib` in the bridge for export; no benefit over usage-rs's native spec emission. |
| KDL-only with `usage-lib`/`usage-dynamic` at run time | KDL is the source; dynamic command specs parse into maps | same usage CLI generators | One portable file could be shared verbatim, but loses typed structs and compile-time flag names, adds a larger parsing/generation dependency tree to the shipped binary (`usage-lib` brings tera/regex/winnow/serde/etc. for its default docs features) and still needs hand conversion and validation; not chosen. |
| usage CLI only (scripts/shebang) | KDL or comment headers, `usage` validates scripts | same | Not applicable to the Rust binaries: would require shipping the external `usage` binary or rewriting the runner as a script; rejected. |

## 5. Maturity and maintenance risk

At the check date, `jdx/usage` had 1,101 GitHub stars, MIT licence, a single maintainer, 0 open issues, 1 open pull
request and 132 closed issues; the last commit was 14-12-2026. Release cadence is high: 15 releases from v7.0.0
(14-10-2026) to v7.6.0 (08-12-2026), and recent major versions arrived quickly (v4 25-07-2026, v5 04-08-2026, v6
22-08-2026, v7 14-10-2026). v7.0.0 removed `usage generate fig` and stopped derive reading `Cargo.toml`; the changelog
shows continuous features and fixes and CI covers Linux, Windows, MSRV, feature-shape builds and roundtrip/snapshot
gates, with 2,897 test annotations at v7.6.0. The spec format can grow; unknown vocabulary is refused and specs can
declare `min_usage_version`, so an older `usage` CLI may reject a newer exported spec. Keep `usage-rs` and the pinned
`usage` CLI on the same version, pin `usage-rs` in `Cargo.toml`/`Cargo.lock` and `usage` in `mise.toml`/its lockfile,
and regenerate the reference when upgrading; `usage diff` reports interface changes, not generator changes. The bus
factor and rapid v7 churn are the accepted risk. If that risk becomes unacceptable, ADR-0039's clap path is the
fallback; do not run both parsers.

Supply-chain check: the crates are MIT, which `deny.toml` allows, and the runtime graph adds only `usage-rs`,
`usage-argv` and `usage-derive`; `proc-macro2`, `quote`, `syn` and `unicode-ident` are already in the lockfile.
`usage-rs` and `usage-argv` declare `#![forbid(unsafe_code)]`/`#![deny(unsafe_code)]` topology, with the one
documented `tty.rs` exception noted above. `cargo-deny` was not available in the spike environment, so the licence
and source policy was checked from `cargo metadata`; the implementation should run `cargo deny check` as usual. The
`usage` CLI is not added to the shipped binary; only the three Rust crates are linked into consumers.

## 6. Cost of migration

The prototype replaced roughly the runner's 150 lines of `USAGE`/tokenising/dispatch parser with the derive structs
and a small normalisation wrapper (717 prototype lines including the `Invocation` mapping and argument types; the
real migration can map directly to the existing `Flags`/`Options` and avoid much of that), and the release tool's
per-module `USAGE`/`parse_args`/`parse_options` code with 335 prototype lines across all its command groups. The
semantic checks in `validate_for`, `migrate` and the release commands stay where they are. The crate changes are one
session of work, matching ADR-0039's estimate, and can move `scaffold-cli` first behind its existing `run` seam.

Tests and docs that move:

- `crates/scaffold-cli/src/lib.rs`: the parser tests that assert `parse_flags`, exact error strings or the aggregated
  `USAGE` (the 18 tests named in #463, including `a_bad_option_prints_the_message_and_the_usage`,
  `an_unknown_option_is_named`, `a_number_option_needs_a_whole_number_of_at_least_one`,
  `a_value_option_needs_a_value`, `the_ecosystem_is_rust_typescript_python_or_go_and_nothing_else`,
  `features_refuses_anything_else_and_says_it_is_not_cargos_list`, `init_reads_its_options`,
  `paths_are_made_absolute_from_the_working_directory`, `no_command_or_an_unknown_one_or_a_missing_config_is_a_usage_error`,
  `version_prints_the_build_version` and the `parse_flags` defaults/switch tests), plus the `render --json` expectation
  in `contract_json_prints_the_contract_and_the_flag_means_nothing_to_other_commands`. The semantic validation tests
  stay.
- `crates/scaffold-core/src/backlog.rs` (`usage_names_the_actions_and_the_flags` and its parse error wording) and
  `crates/scaffold-release` (around 25 test functions across `lib.rs`, `notify.rs`, `promote.rs`, `backlog.rs`,
  `not_doing.rs`, `update_pins/tests.rs`, `build_rust/tests.rs`, `smoke.rs`, `baseline/tests.rs` and the scaffold's
  own parse helpers; the `snapshot` `out extra` acceptance is deliberately tightened).
- `features/cli.feature` changes its unknown-option assertion from `unknown option --nope` to the new wording;
  `features/init.feature` and `features/migrate.feature` keep the exit-code and semantic-message scenarios (the
  `--features must be default or all` substring survives) but the two migrate-on-init scenarios need the wording
  updated or a pre-parse check if the old sentence is kept. The bare `--version` scenario stays.
- Docs: `README.md` and the existing prose docs keep their commands and flags; add a generated CLI reference page
  and a short note saying where it comes from. The generated page is 236 lines for the full runner prototype, and
  man pages are optional. No Builtin, contract, package or consumer-rendered file changes; the release workflow only
  calls `--version`, `release-assets`, `promote`, `build-rust` and `smoke`, all of whose flags and exit codes stay.

Prototype measurements: 8 behaviour tests passed; `usage lint` exited 0 with no issues; round-trip through
`usage-lib` passed; a minimal stripped release build is 610,464 bytes / 25.4 s against 335,600 bytes / 0.84 s for the
hand parser and 769,416 bytes / 46.8 s for clap derive. The full runner prototype's release build was 935,984 bytes
with `completions` and the complete command set, and its generated artifacts are the sizes in section 3. The follow-up
issue plans `scaffold-cli` first, then `scaffold-core::backlog` and `scaffold-release`, and adds the pinned `usage` CLI
and a generated-reference drift check in the same change.

## Evidence

- What the prototype exercised, the behaviour table, and the measurements above (throwaway crate outside the
  checkout; not committed).
- `crates/scaffold-cli/src/lib.rs` (`USAGE` at line 25, `parse_flags` at line 128), `crates/scaffold-core/src/backlog.rs`
  (`command` at line 677), and `crates/scaffold-release/src/*.rs` (`USAGE` and per-module parsers).
- Issue [#462](https://github.com/pantheon-org/pantheon-scaffold/issues/462), the clap spike
  [#463](https://github.com/pantheon-org/pantheon-scaffold/issues/463), [the clap evaluation](clap-evaluation.md),
  [ADR-0039](adr/0039-replace-the-hand-written-cli-parsers-with-clap.md) (superseded), the implementation issue
  [#474](https://github.com/pantheon-org/pantheon-scaffold/issues/474) and #469 (clap implementation, superseded).
