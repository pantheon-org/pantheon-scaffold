# `doctor`: is this scaffold config valid?

```bash
pantheon-scaffold doctor [<scaffold.pkl>] [--root <dir>] [--json] [--cache-dir <dir>] [--allow-local-package <dir>]... [--attempts <n>]
```

`doctor` answers one question: is this config valid and consistent? It reads the config, says what it found, and exits. It writes no file, changes no manifest, and needs no git state: the one thing it reads from git, the tracked files for the `warning` lines, is skipped outside a git work tree. Like `check` and `render --dry-run` it may use the package cache (`--cache-dir`, `.pkl-gen/cache` by default).

Without a path it reads the one config in `--root`, which is the current directory by default: `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl` ([ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)); two of them is an error naming both. With a path it reads that file, so a config with another name works too.

## What it reports

| Line | Meaning |
|---|---|
| `package` | The `package://` URI the config amends, so the version is visible. Absent for a local package. |
| `runner` | The runner that made the report, and the oldest runner the package needs (`requires.runner`). |
| `options` | `ecosystem`, `toolchain`, `skills`, `binary`, `features`, `releaseShape`, `reviewBot`, `crateName`, `skillName` and `versionFile`, with the defaults made explicit. A name that is not set reads `not set`. |
| `left out` | Each builtin that is not rendered, with the reason: `without` when `options.without` names it, `option` when an option switches it (`biome` and `markdownlint` are off until `options.biome` and `options.markdownlint` turn them on, and `markdownlint` takes `rumdl` out), `ecosystem` when the ecosystem leaves it out (a repository that is not Rust has no `rust-ci`, `rust-toolchain` or `cargo-deny`). |
| `warning` | One line per folder git tracks that the `no-cache-files` check of the rendered config would fail on (`target/`, `node_modules/`, `.cache/` and the rest of the list), with the two commands that fix it ([workflow-layer.md](workflow-layer.md#the-no-cache-files-builtin)). The list is read from the config's rendered `check-no-cache-files.sh`, so a config that leaves the builtin out gets none. It also warns for every required status check in `.github/rulesets/*.json` whose workflow under `.github/workflows/` is path-filtered on pull requests, naming the ruleset, the workflow file and the `options.alwaysRun` line that keeps it unfiltered ([workflow-layer.md](workflow-layer.md#changed-path-policy)), and for every required status check that no job of any workflow produces, because a job was removed or renamed, naming the check and the ruleset ([workflow-layer.md](workflow-layer.md#the-rulesets-builtin)). It also warns when the repository has a `skills/<name>/SKILL.md` and the config renders no `ci-audit-skill.yml`, with the `skills = true` and `skillName` fix ([migrate.md](migrate.md#skills-the-repository-ships)). It also warns when the `.` version of `.github/release-please-manifest.json` is older than the latest release tag, because release-please would then propose versions that already exist, and names the version to set ([migrate.md](migrate.md#the-release-history)). It also warns when the config renders `hk.shared.pkl` and the repository's own `hk.pkl` does not import it, so the shared hook steps never run ([adopting.md](adopting.md#one-off-hkpkl)). It also warns when `.scaffold/agent-policy.conf` does not flag the scaffold config, naming the line to add ([workflow-layer.md](workflow-layer.md#the-agent-policy-builtin)). It also warns when `options.telemetry` is on and the report cannot be sent ([workflow-layer.md](workflow-layer.md#the-telemetry-builtin)). It also warns when `options.fileSizeLimits` is on and `.github/file-size-limits.conf` covers no tracked file, or a line naming a folder matches nothing ([workflow-layer.md](workflow-layer.md#the-file-size-builtin)). A warning never changes `valid` or the exit code. |
| `would render` | How many files, by class (owned, seed, external), how many pins and how many Presets. It does not compare them with the disk. |

`--json` prints the same report as one JSON document, with the full list of files and their classes. Its members are `valid`, `config`, `runner`, `package`, `packageVersion`, `requiresRunner`, `options`, `leftOut`, `files`, `pins`, `presets`, `problems` and `warnings`. Use it from CI or an editor.

`package` is the URI the config amends, and `packageVersion` is the version it names, so a report says which pair of runner and package it read without the reader parsing a URI. Both are absent for a local package.

`valid` is `true`, `false`, or `null`. `null` means the report could not be made, and it is not the same as `false`: see [A runner newer than the package](#a-runner-newer-than-the-package).

## A runner newer than the package

`doctor` reads two members the package keeps for it, `doctor.options` and `doctor.builtins`, and parses the contract. Those two are not in the contract and change no file, so a package can be older than the runner and still render: `check` passes, and `doctor` has nothing to read.

That is not a broken config, and calling it one is wrong in the direction that matters, because a report that says `valid: false` about a working repository teaches people to ignore the report. When the contract parses and the failure is the package having no `doctor` member, the verdict is **unknown**: `valid` is `null`, `problems` keeps pkl's own message, and the text report says `doctor could not say` and names the cause.

Fix it by moving the package to the runner's release with `upgrade`, which moves them together ([runner-upgrade.md](runner-upgrade.md)).

## Exit codes

| Code | Meaning |
|---|---|
| 0 | The config is valid. |
| 1 | The config is not valid (the report names the problem), the verdict is unknown, or there is no config to read. |
| 2 | A usage error. |

An unknown verdict exits 1 on purpose: `doctor` never exits 0 on a report it could not make, the same way `check` fails closed rather than reporting a pass it could not verify.

`doctor` never exits 4: drift between the config and the files on disk is `check`'s to report, and a config that has drifted is still valid. Run `check` as the gate ([check-in-ci.md](check-in-ci.md)) and `doctor` to find out why a config does not evaluate.

## Where a problem comes from

`doctor` has no validation rules of its own. The package already refuses an inconsistent config with a message that says what is wrong and the way out (`Presence.pkl`, `Config.pkl`), and `doctor` shows that message. So the two cannot say different things, and a rule added to the package is reported without a change to the runner.

It makes three separate reads of the config, so one failing does not hide what the others found:

1. `doctor.options`, the options with their defaults made explicit.
2. `doctor.builtins`, every builtin and whether it is present. This is `Presence.forOptions`, which throws the option problems: a builtin left out that another needs, `toolchain` missing while a Rust builtin is present, `binary` outside the Rust ecosystem, a bad `plumberMinPoints`, and the rest.
3. The contract, which is what `render` reads. It throws the problems only a builtin finds, such as `skillName` missing while `skills` is on.

`doctor.options` and `doctor.builtins` are hidden members of `pkl/Config.pkl`. They are not in the contract, so they change no rendered file. Only the first failing read is reported as the problem, because each later read depends on the one before it and would fail with the same cause. The text report shows the message of the pkl error; `--json` keeps the whole pkl output in `problems`.

## What it does not do

- It does not compare the config with the disk. That is `check`. The `warning` lines read only which files git tracks and the ruleset and workflow files that pair a required check with a path filter.
- It does not fix anything. A `--fix` that writes the missing option is left out: writing a config is `init` and `migrate`'s job.
- It reports the first problem, not every problem at once, because pkl stops at the first error it throws.
