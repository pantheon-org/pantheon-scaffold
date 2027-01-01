# `init`: putting a new project under the scaffold

Written for the owner of a new repository. `pantheon-scaffold init` writes `.scaffold/config.pkl` once and renders the standard set into the repository. It starts a repository that is not Rust (`typescript` is the default); a Rust repository names its ecosystem with `--ecosystem rust`. For a project that already has its own workflows and files, use [`migrate`](migrate.md) (it lists the differences and does not write over a file that differs, and is in release 0.1.8 and later); `init` refuses to overwrite anything. It needs the runner of release 0.1.7 or later. `--ecosystem`, and the `ecosystem` option it writes into `.scaffold/config.pkl`, need release 0.5.2 or later: 0.5.0 added the option but is known bad, and 0.5.1 stayed a pre-release, so 0.5.2 is the first release that `latest` offers with it. A package older than that refuses the config, because it cannot find the property `ecosystem`.

Run the commands from the **new repository's root** (the folder where `git init` has been run), in a terminal, with the runner already installed ([runner-install.md](runner-install.md)) and `gh` signed in (`gh auth login`), because `init` downloads and verifies a release.

```sh
pantheon-scaffold init                               # a TypeScript project: shows what it would do, writes nothing
pantheon-scaffold init --write                       # writes .scaffold/config.pkl and the files
pantheon-scaffold init --ecosystem rust --toolchain 1.96.1 --write   # a Rust project
mise lock                                            # records the checksums of the tools, then commit
```

The first command is the success check for the dry run: it prints the config and the files it would write, then `dry run: init would write .scaffold/config.pkl and N file(s). Run again with --write to write them.` With `--write`, the command exits 0 and `scaffold.pkl` and the rendered files are on disk. Read the files, then commit them on a branch and open a pull request; the rendered `Scaffold check` workflow then holds the result on every pull request. A refusal is in [When it refuses](#when-it-refuses-exit-3).

`--toolchain` without `--ecosystem` still names a Rust project, so the older `init --toolchain 1.96.1` command keeps working. `python` and `go` are accepted values that reserve the ecosystem and render the same non-Rust set as `typescript` for now.

`init` needs `mise` and the `gh` CLI, signed in to GitHub, like `upgrade`: it downloads the release's `checksums.txt` and checks that the release workflow attested it on the release tag, as `upgrade` does ([runner-upgrade.md](runner-upgrade.md)), before it pins anything.

## Options

| Option | Meaning |
|---|---|
| `--ecosystem <rust\|typescript\|python\|go>` | The language of the repository. The default is `typescript`, or `rust` when `--toolchain` is given. `rust` renders the Rust Builtins (`rust-ci`, `rust-toolchain`, `cargo-deny`) and needs `--toolchain`; every other value leaves them out and needs no toolchain. `python` and `go` render the same set as `typescript` for now. |
| `--toolchain <x.y.z>` | The Rust toolchain every file that names one uses. Required with `--ecosystem rust`, and refused with any other value. |
| `--package-version <x.y.z>` | The release to use. Without it, the newest stable release that is not a draft and not on the known-bad list (what `latest` prints). A known-bad release is refused even when named. |
| `--binary --crate-name <name>` | The repository releases a binary with cargo-dist. Both are needed together, and only with `--ecosystem rust`. |
| `--skills --skill-name <name>` | The repository carries a skill. Both are needed together. A repository that is not Rust can carry one. |
| `--composite-action` | The repository is the skill auditor itself: its own action runs the audit, and zizmor also scans `action.yml`. |
| `--git-dependency-ignore <name>` | A git dependency Dependabot cannot resolve and must leave alone. Repeat it for each one. Names hold letters, digits, dots, dashes and underscores, and are given once. |
| `--features <default\|all>` | The package's `features` option. `all` makes the Rust CI workflow and the hooks build, lint and test with `--all-features`, and adds a "Build with default features" step to the workflow. `default` is the package's default and writes nothing, so the config is the same as without the flag. The last one given wins. It is not cargo's list of features: `--features foo,bar` is refused. Only `init` and `migrate` read it. |
| `--write` | Write. Without it `init` is a dry run. |
| `--telemetry`, `--no-telemetry` | Answer whether the repository reports its adoption, written as `telemetry = true` or `false`. With neither, a `--write` run at a terminal says what is sent and asks `[y/N]`; with nobody to ask, nothing is written. `migrate` takes the same two ([workflow-layer.md](workflow-layer.md#the-telemetry-builtin)). |
| `--root <dir>` | The repository, default the current directory. |

Both toggles are written out in `.scaffold/config.pkl` (`skills = false`, `binary = false` unless you turn them on). They default on for `ecosystem = "rust"` and off otherwise, so the written values are explicit.

The config also holds an empty `localFiles {}`. From then on `check` fails on a workflow, script or action of your own until the config gives a reason for it ([adopting.md](adopting.md#local-files)). `check` reads the files from git, so run it in a git repository. A package older than 0.13.5 does not have the option, and the config for one leaves it out.

## What it does

1. Picks the release and verifies it, as above. Any failure stops here with exit 1 and nothing is written.
2. Builds the text of `.scaffold/config.pkl` and evaluates it against the package, in a scratch folder, so the package itself says what it would render.
3. Dry run: prints the config and the list of files the render would write, then `dry run: init would write .scaffold/config.pkl and N file(s). Run again with --write to write them.`
4. With `--write`: writes `.scaffold/config.pkl` (never over an existing one), then renders. A failure after that removes `.scaffold/config.pkl` again. Its last line names `pantheon-scaffold settings check`, which compares the repository's GitHub security settings with the ones the config asks for ([adopting.md](adopting.md#the-github-security-settings)); no call to GitHub is made for it.

Before it builds the config, it looks at the root for a linter or formatter the project already uses. A tool the scaffold has a Builtin for (markdownlint, Biome) turns that option on in the generated `scaffold.pkl` (`markdownlint = true`, which leaves `rumdl` out, and `biome = true`), and each tool found is listed as a `tool` line, including the Rust tools its workflows run; see [migrate.md](migrate.md#tools-the-repository-already-uses). It also looks for an agent skill: one `skills/<name>/SKILL.md` sets `skills = true` and `skillName = "<name>"`, several are a usage error until `--skills --skill-name` names one, and a skill under `.agents/skills/` is only reported ([migrate.md](migrate.md#skills-the-repository-ships)).

`migrate` also reads how the repository releases today and writes `seedReleaseVersion` and `seedReleaseType` into `.scaffold/config.pkl`, so the seeded release-please files continue its version line; `init` does not, because a new repository has no releases ([migrate.md](migrate.md#the-release-history)). `migrate --ignore-duplicate <path>` likewise writes `duplicateIgnore`, the workflows of the repository's own the duplicate check leaves alone; `init` has no such flag ([migrate.md](migrate.md#a-workflow-that-duplicates-a-builtin)).

A dry run may leave pkl's download cache in `.pkl-gen/cache/`, as `render --dry-run` does. It is ignored by the `.gitignore` the render writes.

## What `.scaffold/config.pkl` holds

A repository that is not Rust:

```pkl
amends "package://.../pantheon-scaffold@0.1.6::sha256:<checksum>#/Config.pkl"

import "package://.../pantheon-scaffold@0.1.6::sha256:<checksum>#/Builtins.pkl"

options { ecosystem = "typescript"; skills = false; binary = false }

workflows { ...Builtins.standardWorkflows(options) }

files {
  ...Builtins.standardFiles(options)
  ...Builtins.baseFiles(options)
  ...Builtins.toolingFiles(options)
  ...Builtins.miseFiles(options)
  ...Builtins.hkFiles(options)
}
```

A Rust repository writes `ecosystem = "rust"` and `toolchain = "1.96.1"` instead of `ecosystem = "typescript"`.

That is the whole standard set. From here on only `upgrade` edits the amends line and the imports of the package, and everything else is yours: to change what a Builtin renders, use a Preset ([presets.md](presets.md)).

## When it refuses (exit 3)

| Message | Why |
|---|---|
| `<config> already exists in <dir>: init writes it once. Use upgrade to move it to another release.` | `<config>` is `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl`, whichever the root holds. Nothing is overwritten. |
| `refused N file(s), nothing was written:` followed by the files | The render would overwrite a file that is there and differs, such as a `.gitignore` or `deny.toml` you wrote. Nothing is written, not even `scaffold.pkl`. These are the files `migrate` is for. |
| the known-bad message of `render` | The release you named is on the known-bad list. |

A usage mistake (`--ecosystem rust` without `--toolchain`, `--toolchain` with a repository that is not Rust, `--binary` without `--crate-name`, and so on) exits 2 with a usage error; run `pantheon-scaffold init --help` for the options.

## For working on the package itself

`--allow-local-package <dir>` makes `init` amend that folder instead of a release, and skips the release and the attestation. It writes the folder's absolute path into `.scaffold/config.pkl` and pins the runner version of this binary, so it is for testing the package, never for a repository you will commit.
