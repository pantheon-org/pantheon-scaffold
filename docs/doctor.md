# `doctor`: is this `scaffold.pkl` valid?

```bash
pantheon-scaffold doctor [<scaffold.pkl>] [--root <dir>] [--json] [--cache-dir <dir>] [--allow-local-package <dir>]... [--attempts <n>]
```

`doctor` answers one question: is this config valid and consistent? It reads the config, says what it found, and exits. It writes no file, changes no manifest, and needs no git state. Like `check` and `render --dry-run` it may use the package cache (`--cache-dir`, `.pkl-gen/cache` by default).

Without a path it reads `scaffold.pkl` in `--root`, which is the current directory by default. With a path it reads that file, so a config that is not called `scaffold.pkl` works too.

## What it reports

| Line | Meaning |
|---|---|
| `package` | The `package://` URI the config amends, so the version is visible. Absent for a local package. |
| `runner` | The runner that made the report, and the oldest runner the package needs (`requires.runner`). |
| `options` | `ecosystem`, `toolchain`, `skills`, `binary`, `features`, `releaseShape`, `reviewBot`, `crateName`, `skillName` and `versionFile`, with the defaults made explicit. A name that is not set reads `not set`. |
| `left out` | Each builtin that is not rendered, with the reason: `without` when `options.without` names it, `ecosystem` when the ecosystem leaves it out (a repository that is not Rust has no `rust-ci`, `rust-toolchain` or `cargo-deny`). |
| `would render` | How many files, by class (owned, seed, external), how many pins and how many Presets. It does not compare them with the disk. |

`--json` prints the same report as one JSON document, with the full list of files and their classes. Its members are `valid`, `config`, `runner`, `package`, `requiresRunner`, `options`, `leftOut`, `files`, `pins`, `presets` and `problems`. Use it from CI or an editor.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | The config is valid. |
| 1 | The config is not valid (the report names the problem), or there is no config to read. |
| 2 | A usage error. |

`doctor` never exits 4: drift between the config and the files on disk is `check`'s to report, and a config that has drifted is still valid. Run `check` as the gate ([check-in-ci.md](check-in-ci.md)) and `doctor` to find out why a config does not evaluate.

## Where a problem comes from

`doctor` has no validation rules of its own. The package already refuses an inconsistent config with a message that says what is wrong and the way out (`Presence.pkl`, `Config.pkl`), and `doctor` shows that message. So the two cannot say different things, and a rule added to the package is reported without a change to the runner.

It makes three separate reads of the config, so one failing does not hide what the others found:

1. `doctor.options`, the options with their defaults made explicit.
2. `doctor.builtins`, every builtin and whether it is present. This is `Presence.forOptions`, which throws the option problems: a builtin left out that another needs, `toolchain` missing while a Rust builtin is present, `binary` outside the Rust ecosystem, a bad `plumberMinPoints`, and the rest.
3. The contract, which is what `render` reads. It throws the problems only a builtin finds, such as `skillName` missing while `skills` is on.

`doctor.options` and `doctor.builtins` are hidden members of `pkl/Config.pkl`. They are not in the contract, so they change no rendered file. Only the first failing read is reported as the problem, because each later read depends on the one before it and would fail with the same cause. The text report shows the message of the pkl error; `--json` keeps the whole pkl output in `problems`.

## What it does not do

- It does not compare the config with the disk. That is `check`.
- It does not fix anything. A `--fix` that writes the missing option is left out: writing a config is `init` and `migrate`'s job.
- It reports the first problem, not every problem at once, because pkl stops at the first error it throws.
