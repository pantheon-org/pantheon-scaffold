# Features

The behaviour of the runner, written as cucumber features. They are black-box: each scenario runs a binary and looks at its exit code, its output and the files it leaves, so the same files run against any build of the runner. There are two builds, and both pass every scenario: the TypeScript build, and the Rust build (`crates/scaffold-cli`), which Phase 2 of the refocus plan made pass the same files. A feature that covers one Builtin alone lives beside it in `pkl/Builtins/<name>/tests/`; features shared by Builtins or covering the runner live in `features/`, and the harness discovers both.

## Run them

Build a binary, name it in `SCAFFOLD_BIN`, and run the harness. It needs `pkl` and `git` on the PATH, and Rust 1.96.1. The version is named in three places that must agree: `rust-toolchain.toml`, `mise.toml` and the rustup steps in `.github/workflows/ci.yml`. mise cannot lock Rust, so the workflows set `MISE_DISABLE_TOOLS=rust` and `mise install --locked` skips it.

```bash
cargo build -p scaffold-cli
SCAFFOLD_BIN="$PWD/target/debug/pantheon-scaffold" cargo test -p scaffold-features
```

Give `SCAFFOLD_BIN` as an absolute path. Cargo runs the harness from `crates/scaffold-features/`, so a path relative to the repository root is not found and every scenario fails at its first step.

CI builds the runner and runs the features on `linux-x64` and `linux-arm64`, and nightly on `darwin-arm64` (`ci-features-macos.yml`); a release binary is built by `scaffold-release build-rust` and checked by `scaffold-release smoke`.

### The baseline

What a repository renders is checked by `crates/scaffold-release/baseline/` (55 configurations compared with a frozen snapshot), run by the `baseline` job of `ci.yml`; see its README.

`SCAFFOLD_SKIP_TAGS` is a comma-separated list of tags, without the `@`. Scenarios carrying any of them are not run, and the harness prints the list at the start. It was used while the Rust build was missing commands: the scenarios for each carried its tag (`@detach`, `@freshness`, `@latest`, `@upgrade`), and the tag left the list in CI when the command was ported. All four are ported. The TypeScript job of CI skips the tag `rust-only`: the scenarios for Presets in the manifest and in `check`, which the TypeScript runner will never get because task 3.4 removes it. The tags stay on the scenarios, and the variable stays in the harness, for the next command that is added to one build before the other.

## Write a scenario

The step definitions are in `crates/scaffold-features/tests/features.rs`. They stay thin and say nothing about the language of the runner. A command line may use `<repo>` (the repository under test), `<package>` (this repository's `pkl` folder) and `<fixture:NAME>` (the `scaffold.pkl` in the fixture folder of that name under `crates/scaffold-package-tests/fixtures`). In a file written with `I write "..." to the file "..."`, `\n` is a newline. The harness runs `features/` and every `pkl/Builtins/<name>/tests/` folder in the repository; a single-Builtin feature lives beside its Builtin and its path is given in full below. [ADR-0042](../docs/adr/0042-colocate-each-builtins-tests-with-the-builtin.md) records the layout.

| File | What it covers |
|---|---|
| `render.feature` | `render`, `check` and `detach` on a fresh repository: the files written, the executable bit, a second render, drift, a hand edit refused, `--force`. |
| `cli.feature` | `--version`, a usage error, an unknown option, `contract`. |
| `config-location.feature` | Where the config lives: every command finds it at `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl` with no path given and renders the same files, two configs is an error naming both, a path given on the command line wins, and a root with none names the three places. |
| `layout-move.feature` | `render` moving a retired `scaffold.pkl` and `presets/` to `.scaffold/` with `git mv` and rendering the same files, `--dry-run`, a retired folder beside its new place refused with exit 3, a tree with uncommitted changes left unmoved, and the package's own repository left alone. The warning for each retired path on every run, `--strict` turning it into exit 3, `check` failing a retired path with exit 4, and neither on the new layout or in the package's own repository. |
| `analysis.feature`, `testing.feature` | The two recipes: merged by default, the `separate` layout, moving from one to the other, a hand-edited separate file that is kept and warned about, and a Preset that names a moved workflow. |
| `doctor.feature` | `doctor`: a valid config with its options, what it leaves out and its counts, nothing written, a path or the root, a problem in the package's own words, drift not counted, and `--json`. |
| `safety.feature` | The lock (held, a process that has gone, older than ten minutes, and on CI), an existing file that is not adopted, `--dry-run` and its exit code, a manifest that is not JSON or from a newer format, case collisions and a case-only rename, deleting an orphan (clean git tree, dirty tree, no git), a path that escapes the repository, an absolute path, a symlink that points outside. |
| `lifecycle.feature` | Seeds (written once, kept, dropped from the config, turned into an owned file), an orphan edited by hand with and without `--force`, `--repair`, and `detach` (dry run, an edited file, `--force`, no manifest). |
| `releases.feature` | `latest` (newest stable, pre-releases, known-bad, a tag that is not a version, nothing qualifies, a failed or malformed list), `freshness` (fresh, stale, `--max-age-days`, a malformed record, a record from the future, a failed fetch), and the checks `upgrade` makes before it reaches the network. |
| `encoding.feature` | An owned file whose line endings became CRLF (a recorded gap, see below), and a file name with an accented letter. |
| `pkl/Builtins/mise-ci/tests/mise-ci.feature` | `options.miseTasks`: one job per task, named after the task, with the install step, the token on the tasks that ask for it, a pull-request-only task against the base branch, and the option errors. |
| `pkl/Builtins/pages/tests/pages.feature` | `options.pages`: the build on every change, the deploy by hand on main or on every push to main, the `github-pages` environment and the deploy-only permissions, and the option errors. |
| `pkl/Builtins/plumber/tests/plumber-gate.feature` | `options.plumberMinPoints`: the action's own score gate switched back on beside the Critical gate, and the option errors (a score outside 0 to 100, plumber left out). |
| `pkl/Builtins/plumber/tests/plumber-comments.feature` | `options.plumberComments`: the Plumber findings issue and the pull request comment, on by default (the job's write permissions and the two scripts), and the job as it was with the option off. |
| `pkl/Builtins/plumber/tests/plumber-security-jobs.feature` | `options.plumberSecurityJobs`: the Critical `securityJobsMustNotBeWeakened` control added beside the two controls every repository gets, and the option error when the builtin is left out (#704). |
| `pkl/Builtins/rulesets/tests/rulesets.feature` | `options.rulesets`: the weekly check on main, its script, the default that renders nothing, and the option error when the builtin is left out. |
| `pkl/Builtins/actions-lock/tests/actions-lock.feature` | `options.actionsLock`: the verify job pinned to the `verify/` tag, the upgrade step that regenerates the lock with `--no-narrow`, the default that renders nothing, and the option error when the builtin is left out. |
| `pkl/Builtins/backlog-issue/tests/backlog-issue.feature` | `options.backlogIssue`: the workflow that publishes the backlog issue, its write permission, the `needs-human` label, the default that renders nothing, and the option error when the builtin is left out. |
| `pkl/Builtins/release/tests/release-dry-run.feature` | The release dry run of a repository with a binary, on by default: the workflow takes its matrix from `dist plan`, runs only on the release-please pull request, holds `contents: read` and publishes, attests and tags nothing; `check` fails when it is edited by hand; nothing is rendered with `releaseDryRun = false` or without a binary. |
| `pkl/Builtins/no-cache-files/tests/no-cache-files.feature` | The `no-cache-files` builtin, on by default: the workflow and the script with the ecosystem's folder list, the warning `render` and `doctor` print for a tracked cache folder (and not for an ignored one), and nothing rendered or warned with the builtin left out. |
| `pkl/Builtins/conflict-markers/tests/conflict-markers.feature` | `options.conflictMarkers`, off by default: the workflow, the script and the `hk` pre-commit step with the option on, nothing with it off, and the error that names both options when the builtin is left out. |
| `pkl/Builtins/telemetry/tests/telemetry.feature` | The `telemetry` builtin, off by default: the workflow and the script when `options.telemetry` is on, a job that holds no secret and no App token (only `id-token: write` beside read), nothing rendered with the option off, and the error when the option is on and the builtin is left out. Also `telemetry --print`, and the report shown by `init` and by the first `render` with the option on. |
| `pkl/Builtins/branch-skew/tests/branch-skew.feature` | The `branch-skew` builtin, on by default: the script and the pre-push step of `hk.shared.pkl`, and neither with the builtin left out. |
| `pkl/Builtins/pr-conflict-label/tests/pr-conflict-label.feature` | The `pr-conflict-label` builtin, on by default: the workflow, the script and the `conflict` line of `.github/labels.txt`, and none of them with the builtin left out. |
| `features/path-policy.feature` | The changed-path policy (#206): the `changes` classifier job and job-level gates on the rendered workflows, a documentation-only and a pkl-only change through the rendered classifier, and `options.alwaysRun` turning gating off. |

`--version` is checked against `SCAFFOLD_VERSION` (default `0.0.0`, which is what a build without a version prints). CI sets it to the version it built.

The harness removes `CI` from the environment the binary sees, because the runner judges a stale lock differently on CI. A scenario that needs it says `Given the environment variable "CI" is "true"`.

It also removes every `GIT_*` variable and keeps git, in the harness's own steps and in whatever the binary runs, away from the developer's global and system configuration and their default ignore file (`GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1`, and `core.excludesFile` set to `/dev/null`), as `tests/shell/test_helper.bash` does for the bats tests. A personal setting, such as a global ignore file that lists `node_modules/` or `.agents/*`, would otherwise decide what a scenario commits.

A scenario that needs a web server starts one with `Given the stub server answers "/path" with '...'` (or `with status 500`, or `with a freshness record from N days ago`) and uses `<stub>` for its address in a command line or an environment value. `Given the stub server serves the known-bad list '...'` points `PANTHEON_SCAFFOLD_KNOWN_BAD_URL` at it, so no scenario reaches the network.

## The pkl version

The runner reads pkl through the `pkl` on the PATH. The version is pinned exactly in `mise.toml` (the lock file holds its checksums), so every run of the features uses the same pkl.

## Behaviour map

What the runner does, and where it is specified. (It was first written as a TypeScript runner, retired in the pull request that added `docs/ts-runner-test-mapping.md`.) A behaviour is a feature when a black-box run shows it, and a Rust unit test (ported one for one from `runner/test`) when only the code shows it.

| Behaviour | Where |
|---|---|
| Render, executable bit, second render, `check`, drift, a hand edit refused, `--force`, `detach` | `render.feature` |
| Version, usage, `contract` | `cli.feature` |
| `doctor`, the options and builtins it reports, the problems it names | `doctor.feature` |
| Lock held, stale (dead process, older than ten minutes, on CI only the age), an existing file not adopted, dry run, bad manifest, case rules, orphan deletion and its guard, unsafe paths | `safety.feature` |
| Seeds, a hand-edited orphan and `--force`, `--repair`, `detach` and its options | `lifecycle.feature` |
| Package version rules: an older package is refused, `--strict`, a known-bad version | Rust unit tests in Phase 2 (`preflight`). A black-box run needs a `package://` download, and a local package has no version, so no scenario can reach it without a real release |
| `latest`, `freshness`, and what `upgrade` checks before the network | `releases.feature` |
| `upgrade` past the checksums download (attestation through `gh`, `mise install`, `mise lock`, rollback) | Rust unit tests in Phase 2, with the three outside calls replaced. A black-box run needs a real release and `gh attestation verify` |
| CRLF checkouts, an accented file name | `encoding.feature` |
| Unicode normalisation (a name written two ways) and an interrupted write | Not a feature, see "Gaps" |
| Freshness, latest, preflight, lock check, pins, checksums, semver, contract and schema validation, package-URI handling, versions, the known-bad list, the equality rule's edge cases | Rust unit tests in Phase 2 |

## Gaps

Where a scenario and the runner disagree, or a behaviour cannot be a black-box scenario, it is recorded here. The owner decides each one: the Rust build reproduces it (the scenario stays) or fixes it (the scenario changes with the fix).

| Gap | What happens today | Decision |
|---|---|---|
| CRLF line endings | The runner compares bytes. A checkout that turned every line ending of an owned file into CRLF (for example git `autocrlf` on Windows) is refused as a hand edit by `render` (exit 3) and reported as drift by `check` (exit 4), and the printed diff shows identical lines. `--force` rewrites the file with LF. Scenarios in `encoding.feature` record this. | Reproduce (owner, 10-11-2026): the Rust build keeps today's behaviour and the `encoding.feature` scenarios stay as they are. Revisit if a consumer hits it. |
| Unicode normalisation of paths | Two paths that differ only in how an accented letter is written (one character, or a letter and a combining mark) are not detected as a collision: the runner lowercases names and nothing else. On a filesystem that treats them as one file (macOS) they would overwrite each other. Not a scenario, because the outcome depends on the filesystem. Not tried on a real filesystem. | Open |
| An interrupted write | Each file is written to a staging folder inside `.pkl-gen` and renamed into place, so a half-written file should never appear at its path. A black-box run cannot stop the runner part-way, so no scenario shows it. To be a Rust unit test in Phase 2. | Open |
| The text of a network error | When a request cannot be made at all (nothing listens, no route), the message ends with what the HTTP library says. The TypeScript build prints Bun's `Unable to connect. Is the computer able to access the url?`, the Rust build prints the operating system's `io: Connection refused (os error 61)`. Everything before it matches (`could not fetch <url> after <n> attempts, failing closed:`), and so does the exit code (1). A status error (`HTTP 500`) is the same in both. Found by running both builds side by side on 11-11-2026 (`freshness`, and again for `latest`), not a scenario: the scenarios only check `failing closed`. | Open. Proposal: accept, because the text is the library's and the part that scripts rely on is the prefix and the exit code. |

### Presets

`presets.feature` starts from a small project in `features/projects/<name>` (a `.scaffold/config.pkl` and its `.scaffold/presets/`, or the retired root layout for the scenarios that test it), copied into an empty repository by the step `Given the project "<name>"`, which replaces `@PACKAGE@` in every `.pkl` file with the package under test. The scenarios for the pkl API pass since task 4.2 (the helpers in `Presets.pkl`, the `presets` list of the config and its validation); since task 4.3 the Rust runner records Presets in the manifest and `check` lists them, and the four scenarios for that are tagged `rust-only`. The two `upgrade` scenarios of `docs/presets-design.md` are integration tests in `crates/scaffold-cli/tests/upgrade.rs` (task 4.3), because they need a published package with a renamed job. The context-helper scenarios use `.github/scripts/check-no-cache-files.sh` (`preset-context`, `preset-context-bad-key`, `preset-context-flags`) because it remains a template; `preset-context-not-template` calls `Presets.amendContext` on the Pkl-generated `deny.toml` and asserts the error names `amendFile`. `preset-replace-job` replaces the whole `build-test` job of `rust-ci` with `Workflow.replaceJob` (#576): `render` writes the new job, `check` passes and names the replacement, and a hand edit is drift (exit 4); `preset-replace-missing-job` names a job that does not exist and fails with the list of jobs. `preset-add-job` adds a job of its own, `extra`, to `rust-ci` with `Workflow.addJob` (#773): it renders with the path gate and a watcher, and `check` names it. `preset-add-job-merged` adds two jobs to the merged `testing` workflow, `preset-add-existing-job` adds one under a key that exists and fails with the list of jobs, and `preset-add-then-replace-job` replaces a job it added, which stays named as added. `preset-remove-job` takes `inline-scripts` out of the merged `testing` workflow with `Workflow.removeJob` (#774): its watcher goes, the header names it, and `check` names it. `preset-remove-needed-job`, `preset-remove-missing-job`, `preset-remove-only-job` and `preset-remove-watcher-job` fail with their messages, `preset-remove-sequences` covers add then remove, remove then add and replace then remove, and `preset-remove-job-no-watchers` removes a job with `cancelOnFailure = false`. `preset-scaffold-dir` keeps its Presets under `.scaffold/presets/` beside a root `scaffold.pkl` (applied, hashed, an unlisted one and a changed one warned about, and both directories refused); `preset-scaffold-config` lists them as `presets/` from `.scaffold/config.pkl` (#622).

### init

`init.feature` is tagged `rust-only`: the TypeScript runner has no `init`. It runs against the package in this checkout (`--allow-local-package`), so it needs no release. The release part of `init` (the newest stable release that is not known bad, its checksum, the attestation) is tested in `crates/scaffold-cli/tests/init.rs` with a local server and fake `gh` and `pkl`.

### migrate

`migrate.feature` is tagged `rust-only`: the TypeScript runner has no `migrate`. It was written ahead of the command (task 5.2) and has passed since task 5.3. It fixes the contract of the command: the classes `identical`, `drifted`, `new` and `per-repo`, printed as the class padded to ten columns and then the path (an existing seed is printed as `seed-kept` and an external file as `external`, and neither is counted); the YAML equality rule for `.yml` and `.yaml` files and byte equality for the rest; `per-repo` limited to `.github/` and the top of the repository; the dry run as the default; exit 3 for an existing `scaffold.pkl`, and for `--write` while a file is drifted unless `--as-presets` keeps each one as a Preset (task 5.4a: a whole-file Preset per drifted file, proved by evaluating the config with the Presets before anything is written); exit 2 without `--toolchain`. `features/projects/migrate-mixed` has two identical files, one drifted, and files of the repository's own, with no `scaffold.pkl`; `migrate-adopt` has no drift, so `--write` runs on it. `migrate-own-tools` has a markdownlint and a Biome config: the report lists them as `tool` lines, `--write` turns `markdownlint` and `biome` on in `scaffold.pkl` (which leaves `rumdl` out), and `check` warns a repository that carries both Markdown linters. Two scenarios cover the release history (#535): a git repository with a `v1.2.2` tag (the step `Given I tag the last commit "<tag>"`) and an inline `release-type: node` gets a `1.2.2` manifest and a `node` config, and `doctor` warns once the manifest falls behind the tag; an empty repository is told it has no release history and keeps `0.0.0` and `simple`. Two cover the release warnings (#762): a virtual workspace with a tag-triggered `release.yml` and a `changelog.d/` folder is warned about all three, with their fixes, and still seeds `simple`; with `--binary` only the fragment warning is printed. One covers the files a replaced workflow leaves behind (#536): three scripts a replaced `repo-sync-labels.yml` ran are reported as `orphaned`, and `--remove-orphans --write` deletes them. One covers a kept `hk.pkl` that writes its steps out (#570): `migrate`, `check` and `doctor` each warn that `hk.shared.pkl` is unused. Two cover a workflow that duplicates a Builtin (#577): an `ai-hygiene.yml` that runs ctxharness and aislop through mise tasks is reported by `migrate` and `check` and fails `check --strict` (exit 4), and `migrate --ignore-duplicate` writes `duplicateIgnore`, after which neither reports it. The `--as-presets` dry run also checks the block under the kept Preset that lists what it adds beyond the scaffold's file, with the line that sends a shared addition to an issue (#543).
