# `migrate`: bringing an existing project under the scaffold

Written for the owner of a repository that already has its own workflows and files. `pantheon-scaffold migrate` compares what the standard set would render with what the repository has, and lists the difference. It is in release 0.1.8 and later (not in 0.1.7). `--write` is refused while a drifted file has no choice. Choose for one file with `--keep <path>` (keep it as a Preset) or `--overwrite <path>` (replace it with the Builtin's file), or for every file you do not name with `--as-presets` (keep) or `--accept-builtins` (replace); all four are below. Turning a difference into a smaller Preset, such as a changed `timeout-minutes`, is task 5.4b and is not built yet.

Run the commands from the **root of the repository you are adopting** (the folder with `.git`), in a terminal, with the runner already installed ([runner-install.md](runner-install.md)) and `gh` signed in (`gh auth login`), because `migrate` pins a verified release.

```sh
pantheon-scaffold migrate                          # a repository that is not Rust: lists every file, writes nothing
pantheon-scaffold migrate --write                  # writes scaffold.pkl and the new files
pantheon-scaffold migrate --ecosystem rust --toolchain 1.96.1   # a Rust repository
mise lock                                          # then commit
```

If the repository had no `mise.lock` before, [write it with the mise version the workflows use](adopting.md#1-install-the-runner-with-mise), or CI may not be able to read it.

The dry run is the success check before writing: it prints one line per file and ends with `migrate: N identical, N drifted, N new, N per-repo. Nothing was written.` With `--write`, read the report and the `git diff`, then commit the result on a branch and open a pull request. A write ends by naming `pantheon-scaffold settings check`, which compares the repository's GitHub security settings with the ones the config asks for ([adopting.md](adopting.md#the-github-security-settings)). A write that is refused is exit 3, with the reason and nothing written (see [Exit codes](#exit-codes)).

It takes the same options as [`init`](init.md) (`--ecosystem` defaults to `typescript`, or `rust` when `--toolchain` is given; with a Rust repository set `--composite-action`, `--git-dependency-ignore` and `--features all` too when the repository does, or `dependabot.yml`, `ci-audit-skill.yml`, `scan-zizmor.yml` and `ci-rust.yml` will show as drifted for that reason) and needs `mise` and the `gh` CLI for the same reason: it pins a verified release. Like `init`, it writes `ecosystem` into `options`, so it needs release 0.5.2 or later, the first release that `latest` offers with that option.

A repository that has a workflow of its own also gets the updater's GitHub Actions updates, so `dependabot.yml` can be listed even where no other reason renders it (`dependabotGithubActions`, [adopting.md](adopting.md#upgrading)).

## What the report says

One line per file, the class padded to ten columns, then the path. A drifted file is followed by what differs, in words, and by the two commands that choose what happens to it.

| Class | Meaning | What `--write` does |
|---|---|---|
| `identical` | The file is the same as the Builtin. A `.yml` or `.yaml` file is compared as YAML by the equality rule (`crates/scaffold-core/src/equality.rs`), so quoting, comments and layout do not count; `check` does not use that rule, it compares the text as it is. Any other file must match byte for byte. | Nothing, or, for a YAML file whose text differs, replaces it with the render's text. Its comments and layout change; the report marks these files with `equal as YAML, different text`. |
| `drifted` | The path is a Builtin's and the content differs. | Refuses while the file has no choice. Nothing is written. With `--keep <path>` or `--as-presets`, keeps the file as a Preset. With `--overwrite <path>` or `--accept-builtins`, replaces it with the render. |
| `new` | The standard set has this file and the repository does not. | Creates it. |
| `seed-kept` | A seed file (such as `SECURITY.md`) that exists. `migrate` never overwrites a seed. | Nothing. Not counted. |
| `external` | A file another tool writes (`release.yml` from cargo-dist). | Nothing. Not counted. |
| `per-repo` | A file the standard set does not render, under `.github/` or at the top of the repository. Files elsewhere (`src/`, `docs/`) are not listed. | Nothing. It is never read or changed. |

After the files, the report lists what the written config will ask of you and what it leaves off ([ADR-0102](adr/0102-ask-for-a-reason-for-local-files-at-adoption-and-warn-where-the-option-is-unset.md)):

- **The workflows, scripts and actions of your own.** `migrate` writes `localFiles {}` into the config, so `check` fails until each one has a reason or gives way to a Builtin ([adopting.md](adopting.md#local-files)). A file git does not track yet is not listed.
- **The Builtins that are off**, each with the option that switches it on. It is the "off" part of `pantheon-scaffold builtins` ([builtins.md](builtins.md)), without the Builtins the ecosystem rules out. Read it beside your own files: one of these may already do the job.

The last line gives the four counts: `migrate: 2 identical, 1 drifted, 38 new, 3 per-repo. Nothing was written.`

No YAML file can stop the run. A file that cannot be read as YAML is `drifted` like any other, with `not valid YAML: <reason>` as its only explanation, and so is one nested deeper than 128 levels, which is rejected before it is parsed because the parser would otherwise run out of stack on it.

## Reading what differs

Each drifted file is explained under its line, yours against the scaffold's file, one sentence per difference:

```text
drifted    .github/workflows/scan-plumber.yml
           what differs, yours against the scaffold's file:
             - `jobs.plumber.timeout-minutes` is 30 in yours and 5 in the scaffold's
             - yours sets `jobs.plumber.permissions` to a group of 2 settings; the scaffold does not set it, so an overwrite removes it
           --keep .github/workflows/scan-plumber.yml: your file stays, as a Preset, and no longer follows the scaffold
           --overwrite .github/workflows/scan-plumber.yml: the scaffold's file replaces yours; git must hold yours
```

A YAML file is compared by value, so quoting, comments and layout never appear. A list or a group is counted, not printed, and a long value is cut at 60 characters. Any other file is compared by line: a line only yours has is one an overwrite removes, and a line only the scaffold's file has is one it adds. At most eight differences are named per file, then a count of the rest. The header of a Preset written by `--keep` or `--as-presets` keeps the raw comparison, and the report lists what the kept file adds ([below](#what-a-kept-file-adds)).

A file the package has moved ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)) and the repository still has at its old path is reported as `move <old> -> <new>` and compared as the new file; `--write` moves it with `git mv`, which needs a clean tracked tree.

## Choosing per file: `--keep` and `--overwrite`

```sh
pantheon-scaffold migrate --toolchain 1.96.1 --keep .gitignore --keep .github/plumber.yaml --overwrite .github/workflows/pr-agent.yml
pantheon-scaffold migrate --toolchain 1.96.1 --accept-builtins --keep .gitignore --write
```

Both flags take one path and repeat. A path must be a file the report lists as `drifted`, and no path may be in both; either mistake is exit 2 and names the drifted files. `--as-presets` and `--accept-builtins` become the choice for every drifted file you did not name. With neither, `--write` is refused while any drifted file is unchosen, and the refusal lists them. `--overwrite` carries the same git guard as `--accept-builtins`, for the files it replaces only.

## The `migrate-repository` skill

A list of differences does not say whether a difference matters. The runner carries a skill that does the sorting with an agent: it runs the dry run, reads each drifted file against the scaffold's, calls each difference cosmetic, a pin or timeout, or a change of behaviour, recommends `--keep` or `--overwrite` per file, asks you only about the behaviour changes, then writes, proposes an issue here for each kept addition other repositories would want, checks and opens one pull request.

```sh
pantheon-scaffold skill --install              # copy it into the skills folder of each agent found on this machine, for this project
pantheon-scaffold skill --install --global     # or into your home folder, for every project
pantheon-scaffold skill --install --agent claude-code --dry-run   # name an agent; list the folders, write nothing
pantheon-scaffold skill                        # print SKILL.md
pantheon-scaffold skill --list                 # the skill's files
pantheon-scaffold skill --file references/classify-drift.md
pantheon-scaffold skill --write <dir>          # write it to <dir>/migrate-repository/
```

It works before the repository has any scaffold file, which is why the runner holds it. `--install` and `--write` replace files of the same name and delete none. The agent folders come from the [agentic harness dev kit](https://github.com/pantheon-org/pantheon-agentic-harness-dev-kit), the same list pantheon-journal and pantheon-adr install into. The flags are listed by `pantheon-scaffold skill --help` and in the [CLI reference](cli-reference.md#pantheon-scaffold-skill). The decision is [ADR-0040](adr/0040-ship-the-migrate-skill-inside-the-runner.md).

## Tools the repository already uses

The scaffold ships `rumdl` for Markdown, and a Builtin for each of the tools below that it runs when asked: `options.markdownlint` and `options.biome`, both off by default. `init` and `migrate` look at the root for the configuration files below and write `<option> = true` into the generated `scaffold.pkl` for each tool they find, so the scaffold pins and runs the tool the repository already uses and does not add a second one beside it. `markdownlint = true` also leaves `rumdl` out. The Builtins render no configuration: the repository keeps its own `.markdownlint.yaml` and `biome.json`. A tool the scaffold has no Builtin for is only reported and left alone. The Rust tools below are reported only, and are also found by the command or the action a workflow runs, because most of them need no configuration file.

| Kind | Tool | Found by | Option it turns on |
|---|---|---|---|
| markdown lint | markdownlint | `.markdownlint.json`, `.jsonc`, `.yaml` or `.yml`; `.markdownlint-cli2.jsonc`, `.yaml` or `.cjs`; `.markdownlintrc` | `markdownlint` (leaves `rumdl` out) |
| typescript lint and format | Biome | `biome.json`, `biome.jsonc` | `biome` |
| typescript format | Prettier | `.prettierrc` and its variants, `prettier.config.*` | none |
| typescript lint | ESLint | `.eslintrc*`, `eslint.config.*` | none |
| spelling | typos | `typos.toml`, `_typos.toml`, `.typos.toml`; `typos` or the `crate-ci/typos` action in a workflow | none |
| toml lint and format | taplo | `taplo.toml`, `.taplo.toml`; `taplo` in a workflow | none |
| rust unused dependencies | cargo-machete | `cargo machete` or the `bnjbvr/cargo-machete` action in a workflow | none |
| rust test runner | cargo-nextest | `.config/nextest.toml`; `cargo nextest` or `cargo llvm-cov nextest` in a workflow | none (`options.rustNextest` is yours to turn on) |
| rust coverage | cargo-llvm-cov | `cargo llvm-cov` in a workflow | none |

The report says what it found, one line each: `tool       markdown lint: markdownlint (.markdownlint.yaml): markdownlint = true: the scaffold runs it and leaves its rumdl out. To move to rumdl, the scaffold's default, set markdownlint = false, remove .markdownlint.yaml and fix what rumdl reports`. The move is offered and never made ([ADR-0101](adr/0101-report-the-tool-of-every-builtin-and-offer-the-preferred-one-first.md)). A tool found in a workflow names the first workflow that runs it: `tool       rust coverage: cargo-llvm-cov (.github/workflows/ci.yml): the scaffold has no Builtin for it, so keep the step that runs it`. When the report also says that workflow is replaced, move the step to a workflow of your own or a Preset first. What is read in a workflow is the same as for [a duplicate](#a-workflow-that-duplicates-a-builtin). The matrix is `TOOLS` in `crates/scaffold-core/src/tools.rs`; a new row there is one more recognised tool, and a Builtin and an option for it make it one the scaffold runs.

`check` and `render` warn about a repository that still renders `rumdl` while it has a markdownlint config, and give two fixes: move to `rumdl` (fix what it reports, then remove the markdownlint config and what runs markdownlint), or keep markdownlint by adding `markdownlint = true` to `options` and rendering. The warning never changes the verdict. A repository adopted before this was written carries both tools until it does that. markdownlint-cli2 is installed from npm, so the repository needs node in its `mise.toml`.

## A kept `hk.pkl`

`hk.pkl` is a seed, so a repository that already has one keeps it (`seed-kept  hk.pkl`). The hk Builtin still renders `.github/hk.shared.pkl`, which holds the hook steps every repository shares, and only an `hk.pkl` that imports it runs them. When the kept `hk.pkl` has no `import "hk.shared.pkl"` line, `migrate` prints a `warning` line under the report, and `check`, `render` and `doctor` keep warning until it does. The two ways out (adopt the shared steps, or leave the hk Builtin out with `without { "hk" }`) are in [adopting.md](adopting.md#one-off-hkpkl).

## A workflow that duplicates a Builtin

A repository often has its own workflow for a check the scaffold now renders: claude-code-personalities kept `ai-hygiene.yml`, which runs ctxharness and aislop through `mise run ctx` and `mise run slop:check`, beside the rendered aislop and agent-docs workflows. `migrate` lists such a file as `per-repo` and, on a `duplicate` line, says what it duplicates:

```text
duplicate  .github/workflows/ai-hygiene.yml runs aislop and ctxharness in job `hygiene`, which the aislop and ctxharness Builtins also run (.github/workflows/scan-analysis.yml). Keep the Builtins: move what only .github/workflows/ai-hygiene.yml does into a Preset, then `git rm .github/workflows/ai-hygiene.yml`. Job `hygiene` fits the analysis domain: add what it still needs there, in scan-analysis.yml, with `Presets.amendWorkflow(workflows, "analysis", (w) -> w.addJob("<name>", new Jobs.Job { ... }))`. Or keep .github/workflows/ai-hygiene.yml: add ".github/workflows/ai-hygiene.yml" to duplicateIgnore in the options of the scaffold config (docs/migrate.md#a-workflow-that-duplicates-a-builtin)
```

- **What is read.** Every workflow directly under `.github/workflows/` that the package does not render: the actions of its `uses:` values, the text of its `run:` steps, and, one step further, the mise tasks (`mise run <task>`, from `mise.toml`, `.mise.toml`, `.mise/tasks/` or `mise-tasks/`) and package scripts (`npm run`, `bun run`, `pnpm run`, `yarn run`, from `package.json`) those steps call.
- **What it is compared with.** The tools each Builtin runs, whether it is rendered or switched off, which the package lists in the contract (`builtinTools`, from `pkl/BuiltinTools.pkl`): a command matched as a whole word, with or without an `@version` (`npx aislop@1 ci` runs aislop; `.aislop/config.yaml` does not), or an action matched at the start of a `uses:` value. A comment line is not read. Builtins that run a tool every repository runs anyway, such as `rust-ci` and cargo, or that run no tool of others, are in `noTool` in the same file with the reason, so a hand-written CI workflow is not a duplicate of them. A test fails when a new Builtin is in neither list.
- **A Builtin that is switched off.** The line says the scaffold offers it and how to switch it on: the option to set, or the name to remove from `without`. A Builtin your ecosystem cannot have is not offered.
- **A documentation site of your own.** A workflow that builds your own Astro site is not a duplicate of the `astro-site` Builtin, and is not reported. To move to the scaffold's site, follow [the steps in site.md](site.md#a-repository-that-already-has-a-site).
- **A tool the scaffold prefers another for.** For markdownlint the line offers moving to `rumdl` first, then keeping markdownlint with `markdownlint = true`. Nothing is moved for you.
- **A tool the scaffold runs only in the git hooks.** `actionlint`, `biome`, `markdownlint` and `rumdl` have no CI job, so your job repeats nothing: with the Builtin on there is no line, and with it off the line says to keep the job.
- **Which to keep.** The Builtin follows the package as it changes, so keep it. The line names the jobs that run the tool. When those are all the workflow's jobs, move what only your workflow does (a combined report, an extra step) into a Preset and delete your file. When the workflow has other jobs, it asks you to remove only the named ones: move anything else they do into a Preset first, drop any `needs` on them, and keep the file. A file that also does things no Builtin does is still reported, because the overlap is real; decide, then ignore it if you keep it.
- **Which domain workflow.** When the Builtin belongs to a workflow recipe (`analysis` or `testing`, [workflow-layer.md](workflow-layer.md#merged-workflows-recipes)), the line ends by naming that domain and the `addJob` call that puts a job of your own in its workflow ([presets.md](presets.md)). Unless the domain workflow is already rendered, it says which `workflowLayout` setting renders it. A Builtin in no recipe, such as `ctxharness`, gets no domain.
- **Ignoring a file.** List it in `duplicateIgnore` in the options of the scaffold config, or give `migrate --ignore-duplicate <path>` (repeatable), which writes the option for you. `"*"` ignores every workflow. `migrate` and `check` both read it.
- **A report of your own.** Where a workflow of your own already comments a ✅ report of the checks, `migrate` prints a `report` line: set `checksSummary = false`, or remove the workflow, so a pull request does not get two.
- **After onboarding.** `check` reports the same duplicates on stderr with `warning:`, and `check --strict` exits 4 on one, so a duplicate added later is caught too ([ADR-0049](adr/0049-detect-per-repo-files-that-duplicate-a-builtin.md)).

The report changes nothing: no file is edited or deleted.

## The release history

The scaffold seeds `.github/release-please-config.json` and `.github/release-please-manifest.json`: it writes them once, when the repository does not have them, and never again. Left alone, the manifest starts at `0.0.0` and the config uses the release type of the release shape (`simple`, or `rust` for `cargo-dist`). A repository that already releases would then start its version line again and stop bumping the file it bumped before. So `migrate` reads how the repository releases today, writes what it found into `scaffold.pkl` as `seedReleaseVersion` and `seedReleaseType`, and the seeds are written from those.

| What | Where `migrate` reads it | What it seeds |
|---|---|---|
| The latest release tag | `git tag --list`: the highest tag that is a stable semantic version, with or without a leading `v`; the highest pre-release (`-rc.1`) only when there is no stable one | `seedReleaseVersion`, the tag without its `v` |
| The version file | `version` in `package.json`, then `[package]` or `[workspace.package]` of `Cargo.toml`, then `[project]` or `[tool.poetry]` of `pyproject.toml` | `seedReleaseVersion`, only when there is no release tag |
| The release type | `release-type` in `.github/release-please-config.json` (the `.` package's, then the top-level one), then the `release-type` input of a `release-please-action` step in `.github/workflows/` | `seedReleaseType` |

The report says what it found and what it chose, one line per file, before the file lines:

```text
release    .github/release-please-manifest.json starts at 1.2.2: the latest release tag is v1.2.2
release    .github/release-please-config.json gets release-type node: it is set in .github/workflows/release-please.yml
```

- **Nothing is guessed.** A release type is seeded only when the repository sets one. A `package.json` alone does not make the type `node`, because many repositories keep one only for their tooling. When none is set, the report says `gets release-type simple: no release-please workflow or config sets one`; after `--write` the seeded file is the repository's to change.
- **What would change is a warning, with its fix.** Under the report, `migrate` prints a `warning` line for each release behaviour the seeds would change, on a dry run and on `--write`, once: nothing checks the seeded files again afterwards. The lines and their fixes are in the table below.
- **A pre-release never wins over a stable tag.** With `v0.16.1` and `v0.16.2-rc.1` the seed is `0.16.1`, and the report says `v0.16.2-rc.1 is a newer pre-release tag, so it is not used`. `doctor` compares the manifest with the same tag.
- **The tag wins over the version file.** A release tag is what release-please continues from. When the version file holds another version, the report says so on its own line. A version that is not `x.y.z` (such as `0.1.0.dev0`) is named and not used.
- **When nothing is found**, the report says `starts at 0.0.0: there is no release tag and no version in package.json, Cargo.toml or pyproject.toml` and the options are not written, so the seeds are the package's own.
- **A file the repository already has is kept**, as every seed is: the report says `is the repository's own and is kept`, and nothing is seeded into it.
- **Fetch the tags first.** `migrate` reads the tags in the local clone; a shallow clone or one made with `--no-tags` has none, and the report then says there is no release tag. Run `git fetch --tags` before `migrate`.

| When | The fix the line names |
|---|---|
| No type is set, the config is not the repository's own, no `--binary`, and the root `Cargo.toml` holds a version in `[package]` | Set `"release-type": "rust"` for the `.` package |
| The same, with the version only in `[workspace.package]` (a virtual workspace, which the `rust` type cannot bump) | Add `{"type": "toml", "path": "Cargo.toml", "jsonpath": "$.workspace.package.version"}` to `extra-files` of the `.` package |
| No type is set, the config is not the repository's own, no `--binary`, and the root `package.json` holds a `version` | Set `"release-type": "node"` for the `.` package, and `seedReleaseType = "node"` in the options of the scaffold config: without it `release-automerge` refuses a release pull request that changes `package.json` ([adopting.md](adopting.md)) |
| The same, and the root `Cargo.toml` also holds a version in `[package]`, whose line names the `rust` type (a package has one type) | Add `{"type": "json", "path": "package.json", "jsonpath": "$.version"}` to `extra-files` of the `.` package |
| No `--binary`, and a workflow with no release-please step runs on `push: tags:` | release-please creates the tag and a published release, so a step that creates the release again fails: upload to that release instead |
| `changelog.d/`, `.changeset/`, `.changes/` or `newsfragments/` is a folder | release-please also writes `CHANGELOG.md`: drop the fragment tool, or set `"skip-changelog": true` |

With `--binary` the release is cargo-dist's: the type is `rust` and the tag-triggered `release.yml` is the scaffold's own, so only the fragment line can appear.

`doctor` keeps the manifest in step afterwards: it warns when the `.` version of `.github/release-please-manifest.json` is older than the latest release tag, because release-please would then propose versions that already exist, and it names the version to set.

## The commit subjects

The scaffold renders `pr-conventional-commits.yml`, which fails a pull request whose title is not a conventional commit (`feat: add a flag`), and release-please, which proposes a release only from conventional commits. A repository that writes its subjects another way meets both on its first pull request. So `migrate` reads the subjects of the last 50 commits and prints one line under the report when fewer than half of them start with a commit type, on a dry run and on `--write`:

```text
warning    0 of the last 50 commit subjects start with a conventional commit type (`feat: ...`, `fix: ...`). The scaffold's title check fails ...
```

- **The fix is one of two.** Write conventional pull request titles from the onboarding pull request on, and squash-merge, so only the titles matter and the old history can stay as it is. Or leave the Builtins out with `without { "conventional-commits"; "commit-types"; "release-please" }` in the `options` of the scaffold config; `commit-types` goes with them because it cannot work without `conventional-commits`. Add the line after `--write`, commit it with the files that wrote, then run `render`: it deletes the files of those Builtins, which it does only on a clean tree.
- **What is counted.** The default branch of `origin`, or the branch checked out when the clone does not know it. Merge commits are left out. A repository with fewer than 50 commits is judged on the ones it has, and one with no commits gets no line. The types are those in `.github/commit-types.txt`; the rest of the title check's pattern (the lower-case first letter) is not looked at.
- **It is only a warning.** It changes no verdict and no option, and `check` does not read the history. The detection is `crates/scaffold-core/src/commit_history.rs`.

## Adoption reports

`migrate --write` at a terminal asks whether the repository reports its adoption, and `--telemetry` or `--no-telemetry` answers without asking, as with `init` ([workflow-layer.md](workflow-layer.md#the-telemetry-builtin)). The `migrate-repository` skill asks the owner and passes the flag, because an agent's shell has no terminal.

## Skills the repository ships

A repository that publishes an agent skill has a `skills/<name>/SKILL.md`. `init` and `migrate` look for it before they build the config. With exactly one, they write `skills = true` and `skillName = "<name>"` into the generated `scaffold.pkl`, so the scaffold renders `ci-audit-skill.yml` and the skill lines of `SECURITY.md` and the review-bot config, and report it with a line: `skill      skills/personality/SKILL.md: skills = true, skillName = "personality": the scaffold audits it, and the first audit can fail below B`. With several, the command stops with a usage error that names them; choose one with `--skills --skill-name <name>`. `--skill-name` given on the command line is used as it is, and the folders are not read.

A skill under `.agents/skills/<name>/SKILL.md` is a development skill, for the people working on the repository. It is listed (`skill      .agents/skills/dev/SKILL.md: a development skill, reported and not audited`) and changes no option.

The audit grades the skill, so the first `ci-audit-skill.yml` run on a repository adopted this way can fail below B. Read the grade, then improve the skill or set `skillGate` ([adopting.md](adopting.md#the-options)).

`doctor`, `check` and `render` warn about a repository that ships an end-user skill and renders no `ci-audit-skill.yml`, which is the repository adopted before this was written, or one that set `skills = false`: `warning: skills/personality/SKILL.md is an agent skill this repository ships, and options.skills is off, so nothing audits it. Fix: add `skills = true` and `skillName = "personality"` to options in scaffold.pkl, then render.` The warning never changes the verdict. The detection is `crates/scaffold-core/src/skills.rs`.

## Keeping drifted files: `--as-presets`

```sh
pantheon-scaffold migrate --toolchain 1.96.1 --as-presets           # lists the Presets it would write
pantheon-scaffold migrate --toolchain 1.96.1 --write --as-presets   # writes them, scaffold.pkl and the new files
```

Each drifted file becomes one Preset under `.scaffold/presets/`, listed in the config as `presets/<name>.pkl` and named after the file (`presets/aislop.pkl` for `.github/workflows/scan-aislop.yml`; a name already taken gets `-2`, `-3`). The Preset holds the whole file as it was and replaces the Builtin's file with it. Its header lists what differed when it was written. `scaffold.pkl` imports it, lists it under `presets { }` and applies it, as in [presets.md](presets.md), so `check` lists it, the manifest records its hash, `upgrade` moves its package import, and `detach` leaves it alone.

A Preset made this way is a **fork**: the file no longer follows the Builtin when the package changes. That is the price of keeping it as it was. To follow the Builtin again, delete the Preset, take it out of `scaffold.pkl` and render.

Before it writes anything, `migrate` evaluates the new config with the Presets and compares again. If any file still differs it stops with exit 1 and writes nothing. A file that is not UTF-8 text cannot be kept this way and stops the run. It never overwrites a file under `presets/`.

### What a kept file adds

Under each `preset` line, for `--keep` and `--as-presets` alike, with or without `--write`, the report lists what the kept file has beyond the scaffold's file. That is what the Preset carries and what would be lost to every other repository if it stays there. A consumer that kept its own `.github/plumber.yaml` and `.gitignore` sees:

```text
preset     presets/plumber.pkl  keeps .github/plumber.yaml
           adds beyond the scaffold's file:
             - `github.controls.branchMustBeProtected.defaultMustBeProtected` = true (inert: enabled is false)
             - `github.controls.securityJobsMustNotBeWeakened` = enabled, securityJobPatterns (13 items), allowFailureMustBeFalse (1 setting), rulesMustNotBeRedefined (1 setting), whenMustNotBeManual (1 setting)
           an addition other repositories would want belongs in pantheon-scaffold: file an issue (migrate-repository skill, "Findings to feed back")
preset     presets/gitignore.pkl  keeps .gitignore
           adds beyond the scaffold's file:
             - the line `bun.lock`
             - the line `skills-lock.json`
           an addition other repositories would want belongs in pantheon-scaffold: file an issue (migrate-repository skill, "Findings to feed back")
```

- **A setting only yours has** is one line. A group is named with its settings (`enabled, tags (6 items), ...`), a list of plain values with its values.
- **A value set differently** shows both: `` `jobs.t.timeout-minutes` = 20 (the scaffold's: 10) ``.
- **A list both files set** names each plain value only yours lists (`gains "peter-evans/find-comment"`), and counts the groups only yours lists, such as workflow steps, because one changed pin makes a whole step look new.
- **A setting under a group whose `enabled` is false** is marked `(inert: enabled is false)`: it changes nothing while the group is off. Turning a group off is itself shown, unmarked.
- **Another file** lists each line only yours has, leaving out blank lines and `#` comments.
- What only the scaffold's file sets is not listed here; the `drifted` explanation above names it. Every addition is listed, with no cap.

A kept file that adds nothing prints `adds nothing beyond the scaffold's file: --overwrite <path> would lose nothing of yours`. The [skill](#the-migrate-repository-skill) proposes the additions other repositories would want as issues in this repository, and files those the owner approves.

## Replacing drifted files: `--accept-builtins`

Use it when the drift is only age: the repository has an older `dependabot.yml`, an older pin or an older `.mise.toml`, and you want the package's file.

```sh
pantheon-scaffold migrate --toolchain 1.96.1 --accept-builtins           # lists the drift, checks git, writes nothing
pantheon-scaffold migrate --toolchain 1.96.1 --accept-builtins --write   # replaces every drifted file, writes scaffold.pkl and the new files
git diff                                                                  # read what was replaced, then commit
```

It replaces every drifted file you did not name with `--keep`. To keep some and replace others, name the ones to keep, or use `--overwrite` for the ones to replace (see above).

**Git is the record and the way back.** `--write` is refused (exit 3, nothing written) unless the folder is a git work tree, is not a sparse or partial checkout, has no uncommitted changes to tracked files, and tracks every drifted file. A drifted file the package has also moved is checked at its old path, where git holds it: the write moves it with `git mv` and then replaces it, so you do not move it by hand first. The lines `migrate` prints for a non-YAML file are only the first differences, so read the `git diff` of the adoption commit, which is the full record. If a write fails part-way, the files it already replaced stay replaced, and git restores them. After a successful write, `migrate` names the replaced files on its last lines. A dry run runs the same git check and says whether a write would be refused.

**Read the difference first.** `migrate` cannot tell a stale file from a change someone made on purpose. The dry run lists each drifted file with its differences, and nothing is replaced until you add `--write`.

**Set every option first.** A file that drifts because an option is missing (`--composite-action`, `--git-dependency-ignore` and `--features all`) is not stale. `--accept-builtins` would replace it with the wrong render. The dev-kit's `ci-rust.yml` is the known case: run `migrate --features all` first, and check that `ci-rust.yml` is `identical` before you accept the rest.

It is for first adoption. It does not change files a manifest already records, and it cannot be combined with `--as-presets` or used with `init`; `--keep` and `--overwrite` are `migrate` only too. The decisions behind it are in [migrate-accept-builtins-design.md](migrate-accept-builtins-design.md).

## Files a replaced file leaves behind: `--remove-orphans`

A workflow the scaffold replaces may have run scripts of its own that the scaffold's workflow does not: the old `scan-plumber.yml` ran `.github/workflows/scripts/plumber-gate.sh`, the rendered one runs `.github/scripts/plumber-gate.sh`. After the write nothing runs the old script, and nothing would say so. `migrate` does:

```text
orphaned   .github/workflows/scripts/plumber-gate.sh: named by .github/workflows/scan-plumber.yml, which the scaffold's file replaces, and by nothing that stays
           --remove-orphans with --write deletes the 1 orphaned file(s); git must hold them
```

- **What counts as a reference.** Any path under `.github/` written in the replaced file: a script in a `run:` step, a local action in `uses: ./`, a command in a hook or task file. A folder stands for every file under it. A script that only an orphan calls is an orphan too.
- **What keeps a file.** Any file that stays after the write naming it: a rendered file, a seed the repository keeps, a workflow or script of the repository's own, or a file kept with `--keep` or `--as-presets`, which still names what it named. A name counts wherever it is written, comments included, so a file a comment still mentions is kept. A file the package has moved is read where it is now, and is not an orphan at its old path: the write moves it.
- **Which files are replaced.** The drifted files `--overwrite` or `--accept-builtins` replace. A dry run that has not chosen yet reports what replacing every unchosen file would leave behind.
- **Only `.github/` is searched.** A workflow also names the repository's own sources (`--manifest-path crates/x/Cargo.toml`), which are never left behind by a migration.
- **Deleting them.** `--remove-orphans --write` deletes each orphan last, after every other file is written, and names it on a `deleted` line. Like `--accept-builtins`, it needs git to hold what it deletes: the folder must be a git work tree with no uncommitted changes to tracked files, and every orphan must be tracked. Otherwise nothing is written (exit 3). Without `--remove-orphans` the orphans stay, and the report is the record.

## A Renovate file at the root: moved into a Preset

Renovate reads the first of its configuration files that exists (`renovate.json`, then `renovate.json5`, then the ones under `.github/`), so a root `renovate.json5` is read instead of the `.github/renovate.json5` the Renovate Builtin renders, and the Builtin refuses to render beside it. When the repository has such a file, `migrate` does not stop. It reads the file and writes `presets/renovate.pkl` (`-2`, `-3` when the name is taken), a Preset that adds the file's rules to the rendered `.github/renovate.json5`:

- Each package rule is added after the Builtin's own, as it was written, comments included. An `extends` entry the Builtin does not have is added to its list.
- A setting the Builtin also renders (`schedule`, `labels`, `minimumReleaseAge`, `prConcurrentLimit`, `semanticCommits`) is replaced by the old file's value. Any other setting (`timezone`, `reviewers`) is added. The old `$schema` is dropped, because the rendered file has one.
- The dry run lists the move and what is carried (`move  renovate.json5  ...`, then one `carried:` line each) and writes nothing. A part it cannot carry over is named on a `left out:` line, with the reason, and is also written in the Preset's header.
- `--write` writes the Preset and then deletes the old file, in the same run, after the render has succeeded. Git holds the old file, so the commit shows the move.
- Before anything is written, `migrate` evaluates the config with the Preset and checks that every rule and setting of the old file is in the rendered file. If one is missing, it stops with exit 1 and writes nothing.
- A file that is not JSON5, or not UTF-8 text, stops the run with exit 1, naming the file and the line.

The Preset follows the Builtin: when the package changes what it renders, the Preset applies on top of the new file, and fails, saying which edit found nothing to change, if the Builtin's file no longer has the shape it edits. After the move, `check` and `render` see no root file, so the refusal in the Builtin stays in force against one coming back. The rules are carried over as written; they are not translated into Dependabot settings. Only `renovate.json5` and the other JSON-shaped files in Renovate's list are read.

## The report as JSON: `--json`

`migrate --json` prints the dry run as one JSON document on standard output and nothing else there, for a program that reads the report. It takes the other options of a dry run, and is refused with `--write` (exit 2).

| Field | What it holds |
|---|---|
| `schema_version` | `1`. A renamed or removed field raises it; a new field does not. |
| `exit_code` | The run's exit code. |
| `counts` | `identical`, `drifted`, `new` and `per_repo`, as in the last line of the text. |
| `files` | One entry per file: `path`, `class`, `explanation` (what differs, for a drifted file) and `equal_as_yaml_different_text`. These are the classes before `--keep`, `--overwrite` and the like are applied. |
| `moves` | `from` and `to` for each file the package has moved. |
| `presets` | The Presets the choices would write: `path`, `target` and `adds`. |
| `renovate_move` | `source`, `preset`, `carried` and `left_out`, or `null`. |
| `orphans` | `path` and `used_by` for each file a replaced file would leave behind. |
| `own_files` | The workflows, scripts and actions of the repository's own that need a reason in `localFiles`. |
| `builtins_off` | `name`, `summary`, `switch_on` and `note` for each Builtin that is off; `switch_on` is `null` for one the ecosystem rules out, and `note` says so. `null` when the package has no list of its Builtins. |
| `notes` | Every other line of the report as `kind` and `text`. The kinds are `tool`, `skill`, `release`, `warning`, `duplicate`, `report`, `guard` and `stderr`, the last holding what also went to standard error. |

A run that stops before it has classified the files, for example on a missing `--toolchain`, prints no document: standard error says why.

## Exit codes

| Code | When |
|---|---|
| 0 | A report was produced (even with drift), or `--write` finished. |
| 2 | `--ecosystem rust` without `--toolchain`, `--toolchain` with a repository that is not Rust, or an option does not fit (for example `--binary` without `--crate-name`, or `--accept-builtins` with `--as-presets`, or `--keep` or `--overwrite` naming a file that has not drifted, or `--json` with `--write`). |
| 3 | a config already exists (`scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl`), or `--write` was asked while a drifted file has no choice, or `--overwrite` or `--accept-builtins` with `--write` found that git cannot hold what it would replace, or `--remove-orphans` with `--write` found that git cannot hold an orphan, or the render would be refused. Nothing is written. |
| 1 | An error: the release could not be verified, a file could not be read, or the Presets would not reproduce a file. |

## What it never does

- It deletes no file, with two exceptions: with `--write` it deletes a root Renovate configuration file once its rules are in a Preset (above), and with `--remove-orphans --write` it deletes the files a replaced file leaves behind, when git holds them (above).
- It never overwrites a file that has drifted, unless you add `--overwrite <path>` or `--accept-builtins` and `--write` in a clean git tree (with `--as-presets` the file is kept by a Preset and is not changed). It overwrites an identical YAML file only to replace it with the same content in the render's text.
- A failure after `.scaffold/config.pkl` is written takes it back, as `init` does.

## Checks

The scenarios are in `features/migrate.feature`, and they run against the package in this checkout. They were written first (task 5.2) and pass since task 5.3. The classification of the four `pantheon-*` repositories is task 5.5 and has not been run.
