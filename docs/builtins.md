# `builtins`: does the scaffold already do this?

```bash
pantheon-scaffold builtins [<scaffold.pkl>] [--root <dir>] [--json] [--cache-dir <dir>] [--allow-local-package <dir>]... [--attempts <n>]
```

`builtins` lists every Builtin of the package version a repository uses: what it does, whether it is on, and how to switch it on. Run it before you add a workflow, a script, a git hook or a tool of your own. It writes no file. In a repository that pins the runner with mise, run `mise x -- pantheon-scaffold builtins`; in this repository, `cargo run -q -p scaffold-cli -- builtins --allow-local-package pkl`.

Without a path it reads the config in `--root`, the current directory by default, as `doctor` does ([doctor.md](doctor.md)).

```text
60 Builtins in package 0.14.0: 27 on, 33 off

On:
  agnix                  Lints agent instructions, skills and agent configuration with agnix

Off:
  rust-ci                Builds, lints and tests a Rust workspace in CI
                         -> not for a repository with ecosystem = "typescript"
  shell-scripts          Lints shell scripts with ShellCheck and tests them with bats
                         -> set `shellScripts = true` in options
```

**On** means that the options switch the Builtin on and that this config renders it. The line under one that is off is one of these:

| Line | Meaning |
|---|---|
| ``set `...` in options`` | The option to set. A value in angle brackets, such as `<path>`, is yours to fill in. Some options need a second one, and the render names it. |
| `remove "..." from options.without` | The config leaves it out by name. |
| ``add `...` to files`` or `to workflows` | The options leave it on, and the config does not include the part that renders it. |
| `not for a repository with ecosystem = "..."` | The ecosystem rules it out. |
| `the options leave it on, but this config renders nothing of it` | The config composes its own files, or the Builtin has nothing to do here, such as `dependabot` with no dependency to update. |

`--json` prints one document: `packageUri`, absent for a local package, and `builtins`, a list in name order. Each entry has `name`, `summary` and `on`, and one that is off also has `switchOn` or `note`.

The exit code is 0 when the list was read and 1 when it was not: there is no config, the config does not evaluate, or the package is older than this command. For an old package, move to a newer release with `upgrade`; the runner and the package then match.

`migrate` and `upgrade` print the "off" part of this list with their report, and `upgrade` marks what is new since the version it came from.

## When nothing in the list fits

- **Another repository could use it.** Search the [issues](https://github.com/pantheon-org/pantheon-scaffold/issues) for the same request, then propose it there.
- **Only this repository needs it.** Write it as a file of your own, or a [Preset](presets.md) when it changes a rendered file. With `options.localFiles` on, list it with the reason ([adopting.md](adopting.md#local-files)).

`options.scaffoldFirst` renders this advice as a rule for agents ([workflow-layer.md](workflow-layer.md#the-scaffold-first-builtin)).

## Where the list comes from

`pkl/Catalog.pkl` holds the summaries and the option of each Builtin, and `Config.pkl` exposes the list as the hidden member `catalog`, so it is not in the contract and changes no rendered file. The duplicate check of `check` and `migrate` takes its "how to switch it on" from the same place. A new Builtin needs a line there: `crates/scaffold-package-tests/tests/catalog.rs` fails without one, sets every option the list names and checks that the Builtin is then on.
