# Presets: changing what the package renders for your repository

Written for the owner of a repository that uses the scaffold. A **Preset** is a small pkl file in your repository that takes something the package renders (a workflow, a job, a step, a file) and returns a changed version. Use one when a toggle in `options` is not enough and you do not want to give up the rest of the Builtin.

Presets need package **0.1.7 or later** (released on 12-11-2026) and the Rust runner of the same release. The design and the experiments behind it are in [presets-design.md](presets-design.md).

**Do not edit a rendered file by hand.** The runner refuses a hand-edited owned file. A Preset is how a change survives the next render and the next upgrade.

Run the commands below from the repository root, with the runner installed ([adopting.md](adopting.md#first-time-setup)) and the repository already adopting the scaffold.

## Preset, Builtin or a file of your own

Look at what the scaffold already offers first: `pantheon-scaffold builtins` lists it, or read [the options](adopting.md#the-options).

| What you need | Use |
|---|---|
| Something the package renders, changed for this repository only | A Preset, as on this page |
| Something new that only this repository needs | A file of your own. If your config has `localFiles`, list it there with the reason ([adopting.md](adopting.md#local-files)) |
| Something new, or a change to a Builtin, that more than one repository would use | Propose a Builtin |

To propose one, open **New issue** in your own repository on GitHub and choose **Propose a Builtin for pantheon-scaffold**, or go straight to [the form](https://github.com/pantheon-org/pantheon-scaffold/issues/new?template=propose-builtin.yml). It asks what you need, which repositories would use it, what you looked at first and for a link to your version if you have one. You do not need to know how the scaffold is built.

A proposal waits its turn: this repository closes the work it has agreed to ship before it takes on new features. Keep your own version meanwhile, with the link of the proposal as its reason in `localFiles`. When a release has the Builtin, switch it on and delete your file. A Preset that several repositories copy is a Builtin nobody has proposed yet.

## A worked example: more time for the Rust CI job

The Rust CI workflow gives its job 15 minutes. Yours needs 30.

1. **Write the Preset**, `.scaffold/presets/ci.pkl`. In the examples `PKG` stands for `package://github.com/pantheon-org/pantheon-scaffold/releases/download/vVERSION/pantheon-scaffold@VERSION::sha256:SUM`, the same address as in your `scaffold.pkl`.

   ```pkl
   import "PKG#/Workflows.pkl"
   import "PKG#/Presets.pkl"

   function apply(workflows: Mapping<String, Workflows.Workflow>): Mapping<String, Workflows.Workflow> =
     Presets.amendWorkflow(workflows, "testing", (w) ->
       w.amendJob("build-test", (j) -> (j) { `timeout-minutes` = 30 }))
   ```

2. **Apply it in `.scaffold/config.pkl`**: import it, list it in `presets`, and pass the Builtins through it.

   ```pkl
   amends "PKG#/Config.pkl"

   import "PKG#/Builtins.pkl"
   import "presets/ci.pkl" as ci

   options { ecosystem = "rust"; toolchain = "1.96.1"; skills = false; binary = false }

   presets { "presets/ci.pkl" }

   workflows = ci.apply(Builtins.standardWorkflows(options))
   ```

3. **Render.** Run `mise x -- pantheon-scaffold render` (or `pantheon-scaffold render` if the runner is on the `PATH`). `.github/workflows/ci-testing.yml` now has `timeout-minutes: 30` and nothing else about it changed.

4. **Check.** Run `mise x -- pantheon-scaffold check` (same fallback). `check` lists the Presets it applied, in order, before its verdict:

   ```text
   preset presets/ci.pkl
   check ok: 14 owned file(s) match the render
   ```

5. **Commit** `.scaffold/config.pkl`, `.scaffold/presets/` and the rendered files, including `.scaffold/manifest.json`, which now records a hash of every Preset.

Paths in `presets { }` are relative to the directory of the config, and must be a `.pkl` file under `presets/` or `.scaffold/presets/`. `.scaffold/presets/` is where Presets live from now on ([ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)): with `.scaffold.pkl` at the root, list them as `.scaffold/presets/ci.pkl` and import them by that path; a config at `.scaffold/config.pkl` lists and imports them as `presets/ci.pkl`, because that is `.scaffold/presets/` from its directory. A repository may have one of the two directories, not both.

## The helpers

`Presets.pkl` has three helpers for a whole mapping, and the `Workflow` class in `Workflows.pkl` and the `Job` class in `Jobs.pkl` have six methods for one object. Each one fails, naming what exists, when what you ask for is not there. Plain pkl does not: amending a workflow or job the package no longer has silently creates an empty one, and your change would stop working without a word.

| Helper | Changes | Fails when |
|---|---|---|
| `amendWorkflow(workflows, key, change)` | one workflow of a mapping | there is no workflow `key`. The message lists the builtins. |
| `workflow.amendJob(job, change)` (`Workflows.pkl`) | one job of a workflow | there is no such job. The message lists the jobs. |
| `workflow.replaceJob(job, newJob)` (`Workflows.pkl`) | a whole job of a workflow, replaced by `newJob`: nothing of the built-in job is kept | there is no such job. The message lists the jobs. |
| `workflow.addJob(job, newJob)` (`Workflows.pkl`) | adds `newJob` of your own to a workflow under the key `job` | the workflow already has that job. The message lists the jobs. |
| `workflow.removeJob(job)` (`Workflows.pkl`) | takes the built-in job `job` out of a workflow, with its watcher | there is no such job, another job `needs` it, or it is the workflow's only job. The message names the jobs. |
| `job.amendStep(name, change)` (`Jobs.pkl`) | the step with that `name` | no step has that name. The message lists the names. |
| `job.insertStepsBefore(name, steps)` (`Jobs.pkl`) | adds steps before the step with that `name` | no step has that name |
| `amendFile(files, path, change)` | one file of a mapping | there is no such file. The message lists the files. |
| `amendContext(files, path, overrides)` | the variables of a template file, each replaced whole. A file generated as `content` has no context and uses `amendFile` | the file is not a template, or the context has no such key. The message lists the keys. |

A step is found by its `name`. A step without one cannot be targeted.

The GitHub security settings (`options.securitySettings`, [adopting.md](adopting.md#the-github-security-settings)) are a plain object, so a Preset changes them with a function of its own. In `presets/security.pkl`, with the same `package://` address as your config's `amends` line:

```pkl
import "package://…#/Config.pkl"

function apply(base: Config.SecuritySettings): Config.SecuritySettings =
  (base) { privateVulnerabilityReporting = false }
```

and in the config, `options { securitySettings = security.apply(new Config.SecuritySettings {}) }`, with both `presets/security.pkl` and `Config.pkl` imported, and the file listed with `presets { "presets/security.pkl" }` as in the worked example.

Only a template file has a context. A config the Builtin generates as `content` in Pkl
(for example `rust-toolchain.toml`, `.rumdl.toml`, `dist-workspace.toml`, `.github/betterleaks.toml`,
`.github/actionlint.yaml`, `.coderabbit.yaml`, `.github/ctxharness.yml`, `.github/plumber.yaml`,
`.github/zizmor.yml`, `.claude/settings.json`, the issue forms under `.github/ISSUE_TEMPLATE/`,
`.github/hk.shared.pkl`, `hk.pkl`, `mise.toml`, `.mise.toml`, `.agnix.toml` or `.github/deny.toml`) rejects
`Presets.amendContext` with `preset: file "..." is not a template, so it has no context.
Change its content with amendFile, or replace the file.` Change it with `Presets.amendFile`,
for example:

```pkl
Presets.amendFile(files, ".github/ISSUE_TEMPLATE/config.yml", (f) -> (f) { content = f.content.replaceFirst("blank_issues_enabled: false", "blank_issues_enabled: true") })
```

A file that is not a workflow and uses an action, such as a composite action you add under `.github/actions/`, lists that action in the file's `pins`, as `Pins.Pin` values. The runner writes the version comment on a `uses:` line only for a pin it was told about, and refuses the render otherwise.

## Recipes

**Replace a whole built-in job.** `replaceJob` swaps the job for one of your own under the same key, so anything that `needs` it, and a required status check on its name, still find it. Nothing of the built-in job is kept: give the new job its name, steps, timeout and `if:` yourself. Use `amendJob` instead to change a few fields.

```pkl
Presets.amendWorkflow(workflows, "testing", (w) -> w.replaceJob("build-test", new Jobs.Job {
  name = "Our own build"
  `timeout-minutes` = 5
  steps { new { name = "Build"; run = "make build" } }
}))
```

`render` writes the new job, and `check` passes on it like any rendered file, fails with exit 4 when the file is edited by hand, and names the replacement on a line of its own: `replaced   build-test in .github/workflows/ci-testing.yml by a Preset`.

**Add a job of your own.** `addJob` adds a job to a workflow the package renders, beside the built-in ones. It fails when the workflow already has a job under that key, so it never overwrites a built-in job; use `amendJob` or `replaceJob` to change one.

```pkl
Presets.amendWorkflow(workflows, "testing", (w) -> w.addJob("extra", new Jobs.Job {
  name = "Extra check"
  `timeout-minutes` = 5
  steps { new { name = "Extra"; run = "make extra-check" } }
}))
```

The Rust CI job is in the `testing` workflow (amend `"rust-ci"` only with `workflowLayout { ["testing"] = "separate" }`); `addJob` calls chain (`w.addJob(...).addJob(...)`).

The added job renders like any job of the workflow:

- **The changed-path gate.** In a workflow with a path policy it gains `needs: changes` and an `if:` on the workflow's path categories; an `if:` of its own is kept, in brackets, after it.
- **A cancel-on-failure watcher.** With `cancelOnFailure` on, it gets a `<job>-cancel-run` watcher when it can run beside another job. Adding a job can also give a built-in job a watcher it did not have, because that job now has one beside it.
- **A line in `check`.** `check` names it: `added     extra in .github/workflows/ci-testing.yml by a Preset`. A job you add and then replace with `replaceJob` stays named as added.

`addJob` does not check the job's own `needs`. A job added by plain pkl amending (`jobs { ["extra"] = ... }`) renders the same way, but `check` does not name it.

The contract carries the added jobs in a field an older runner does not know and refuses, so a repository whose Preset calls `addJob` needs a runner from the release that ships it or later. A repository that does not call it sends no new field ([contract-drift.md](contract-drift.md#changing-the-contract-safely)).

**Take a built-in job out of a workflow.** `removeJob` removes one job and keeps the rest of the Builtin: its config and script files stay. To drop a whole Builtin, its files included, leave it out with `options.without` instead.

```pkl
Presets.amendWorkflow(workflows, "testing", (w) -> w.removeJob("inline-scripts"))
```

- **Its watcher goes with it.** The `<job>-cancel-run` watcher is derived from the jobs, so it goes too, and a job left on its own loses its watcher, because nothing runs beside it any more.
- **The header says so.** The workflow's header gains a last line, `A Preset removed: inline-scripts.`. The Builtin's notes stay in a merged workflow's header, because its files stay, and the manifest still names the Builtin.
- **A line in `check`.** `check` names it: `removed    inline-scripts in .github/workflows/ci-testing.yml by a Preset`.
- **A required check waits for it.** If a ruleset requires the job's check, every pull request waits for a check that never reports. `doctor` warns about a required check that no job produces before you open the pull request, and the `rulesets` workflow warns after the merge ([workflow-layer.md](workflow-layer.md#the-rulesets-builtin)). Remove the check from the ruleset first.

`removeJob` fails when another job `needs` the one you remove, as the workflow is when it is called. A later Preset that adds a job needing the removed one is not caught: GitHub rejects that workflow when it runs. A job you add and then remove is named nowhere; a built-in job you remove and then add back with `addJob` is named as replaced; a job you replace and then remove is named as removed. Like `addJob`, the contract carries the removed jobs in a field an older runner refuses, so a repository whose Preset calls `removeJob` needs a runner from the release that ships it or later ([contract-drift.md](contract-drift.md#changing-the-contract-safely)).

**Append steps to a job.** Amending `steps { ... }` appends:

```pkl
(j) { steps { new Steps.Step { name = "Extra"; run = "echo extra" } } }
```

**Replace all the steps of a job.** Assign a typed listing. An untyped `new { }` inside it is a `Dynamic` and fails the type check:

```pkl
(j) { steps = new Listing<Steps.Step> { new Steps.Step { name = "Only step"; run = "echo only" } } }
```

**Change one step, or add steps before it.**

```pkl
job.amendStep("Test", (s) -> (s) { run = "cargo test --workspace --locked" })
job.insertStepsBefore("Test", List(new Steps.Step { name = "Set up"; run = "echo hello" }))
```

**Add a workflow of your own.** Write it as a function in a Preset, and add its key to the mapping:

```pkl
// .scaffold/presets/extra.pkl
import "PKG#/Steps.pkl"
import "PKG#/Workflows.pkl"

function nightly(): Workflows.Workflow = new {
  name = "Nightly"
  on = new Mapping { ["schedule"] = new Listing { new Mapping { ["cron"] = "0 3 * * *" } } }
  jobs { ["check"] { steps { new Steps.Step { name = "Say hello"; run = "echo hello" } } } }
}
```

```pkl
// .scaffold/config.pkl
workflows = (Builtins.standardWorkflows(options)) { ["nightly"] = extra.nightly() }
```

**Add to a rendered file**, for instance more lines in `.gitignore`:

```pkl
Presets.amendFile(files, ".gitignore", (f) -> (f) { content = f.content + "\nmy-own-entry/\n" })
```

**Add a workflow of your own and keep Dependabot or Renovate off it.** The rendered `.github/dependabot.yml` lists the workflow files the package owns under `exclude-paths`, so Dependabot does not bump pins in files the runner would then report as drift. A workflow you add in a Preset is not in that list. Add its path, the same way you change any rendered file:

```pkl
Presets.amendFile(files, ".github/dependabot.yml", (f) -> (f) { content = f.content.replaceFirst("  exclude-paths:\n", "  exclude-paths:\n  - .github/workflows/nightly.yml\n") })
```

With `options.updater = "renovate"` the list is the `matchFileNames` of the first package rule of `.github/renovate.json5`, which is JSON:

```pkl
Presets.amendFile(files, ".github/renovate.json5", (f) -> (f) { content = f.content.replaceFirst("      \"matchFileNames\": [\n", "      \"matchFileNames\": [\n        \".github/workflows/nightly.yml\",\n") })
```

Workflows you write by hand, outside the scaffold config, are not owned and Dependabot or Renovate still updates them.

**Add a Starlight setting to the documentation site** of `options.astroSite`. `site/site.json` keeps its settings as values, so nothing is replaced in text ([site.md](site.md#change-more-than-the-options-do)):

```pkl
Presets.amendFile(files, "site/site.json", (f) -> (f) { starlight { ["customCss"] = new Listing { "./brand.css" } } })
```

**Keep your own version of a rendered file, or drop a Builtin.** Filter it out of the mapping, and the runner renders nothing for it:

```pkl
files.toMap().filter((path, _) -> path != ".github/deny.toml").toMapping()
```

**Do not write** `workflows { ...Builtins.standardWorkflows(options)  ["rust-ci"] = ... }`. Spreading a mapping and then assigning one of its keys is a pkl error (`Duplicate definition of member`). Amend the mapping, as the helpers do: `workflows = (standard) { ["rust-ci"] = ... }`.

## What the runner does with Presets

| Command | What it does |
|---|---|
| `render` | Records `presets` in the manifest, `.scaffold/manifest.json` (path and hash of each listed Preset). Never writes or deletes a Preset. A listed file that is missing is an error, before anything is written. |
| `check` | Prints `preset <path>` for each Preset in order. Names each built-in job a Preset replaced with `replaceJob`, one `replaced   <job> in <file> by a Preset` line each, then each job a Preset added with `addJob`, one `added     <job> in <file> by a Preset` line each, then each built-in job a Preset removed with `removeJob`, one `removed    <job> in <file> by a Preset` line each. Warns, without changing the exit code, about a file under `presets/` or `.scaffold/presets/` that your config does not list (`presets/x.pkl is not applied by scaffold.pkl`) and about a Preset that changed since the last render (`presets/x.pkl changed since the last render`). Drift in a rendered file is still exit 4. |
| `upgrade` | Moves the package imports in `presets/` and `.scaffold/presets/` with the config, then evaluates the config as it now reads, before `mise` runs. If a Preset no longer fits (a workflow or job it names was renamed or removed), it stops with exit 1 and puts every file back. `--dry-run` lists the Presets it would move and does not evaluate. |
| `detach` | Leaves `presets/` and `.scaffold/presets/` alone, like any file that is yours. |

Editing a Preset is how you change what is rendered: edit it and run `render`. If you edit a Preset and do not render, `check` reports the changed hash, or drift in the files whose content would change.

`migrate --as-presets` writes Presets of this kind for you, one per drifted file, each holding the whole file (see [migrate.md](migrate.md)).

## Messages you may meet

| Message | Meaning |
|---|---|
| `preset: workflow "rust-cii" is not a builtin of this package version. Builtins: ...` | A typo, a package that no longer has that workflow, or a builtin that `options.without` leaves out (the message ends by saying so). |
| `preset: job "build" does not exist in workflow "Rust CI". Jobs: build-test` | The same, for a job. |
| `preset: job "extra" already exists in workflow "Rust CI". Jobs: build-test, extra. Use amendJob or replaceJob to change it` | `addJob` was given a key the workflow already has. It also appears on `render` or `upgrade` when a newer package adds a built-in job under the name your Preset added: rename your job. |
| `preset: job "check" in workflow "testing" is needed by extra. Amend or remove those jobs first` | `removeJob` was given a job another job `needs`. Change that job's `needs` with `amendJob` first, or remove it too. It also appears on `render` or `upgrade` when a newer package makes a built-in job need the one your Preset removes. |
| `preset: job "build-test" is the only job of workflow "Rust CI". Leave its Builtin out with options.without` | A workflow with no jobs is not valid: leave the whole Builtin out instead. |
| `preset: job "check-cancel-run" does not exist in workflow "testing". Jobs: ... Watchers come from cancelOnFailure` | A watcher is not a job you can remove: remove the job it watches, or turn watchers off with `cancelOnFailure`. On `render` or `upgrade`, the plain `does not exist` message also means a newer package renamed the job your Preset removes. |
| `preset: context key "cacheDirsX" does not exist in the template ".github/scripts/check-no-cache-files.sh". Keys: cacheDirs` | A misspelt variable, or a package version that renamed it. The message lists the keys. |
| `preset: file ".github/deny.toml" is not a template, so it has no context. Change its content with amendFile, or replace the file.` | The file is generated as `content` in Pkl (for example `deny.toml`, `.github/plumber.yaml` or `.rumdl.toml`), so it has no context. Use `Presets.amendFile` on it, or replace the file. |
| `preset presets/x.pkl is listed by .scaffold/config.pkl but the file does not exist` | `presets { }` lists a file that is not there. |
| `scaffold.pkl does not evaluate with 0.1.8, so nothing was changed:` followed by pkl's message | `upgrade` found that the new package breaks the config or a Preset. |
| `#/presets/0: does not match ...` | A path in `presets { }` is not a `.pkl` file under `presets/` or `.scaffold/presets/`. |
| `presets/ and .scaffold/presets/ are both Presets directories: keep the Presets in .scaffold/presets/ and delete presets/` | `check` stops with exit 1 (and `render` refuses with exit 3, naming both) before anything is written: move the Presets into `.scaffold/presets/` and delete `presets/`. |

## Rules and limits

- **Order is precedence.** The Builtins come first, then your Presets in the order your config applies them. If two Presets change the same field, the later one wins, silently. The order is in `scaffold.pkl`, and `check` prints it.
- **Presets are inputs, not outputs.** They are yours. Only owned files that the runner writes are protected from hand edits.
- **A Preset cannot remove a builtin.** Leave it out with `options.without` ([adopting.md](adopting.md#leaving-builtins-out-optionswithout)). A Preset can remove one job of a builtin with `removeJob`, which keeps the builtin's files. A Preset that amends a builtin that is left out fails, because the builtin is not in the mapping.
- **The recipes hold the workflow keys.** By default the keys `zizmor`, `agnix`, `aislop`, `plumber` and `agent-docs` are not in the mapping: their jobs are in the workflow `analysis`, under their job ids (`zizmor`, `agnix`, `quality-gate`, `plumber`, `ctxharness`). The keys `rust-ci`, `inline-scripts` and `scaffold-check` are likewise the jobs `build-test`, `inline-scripts` and `check` of `testing`. A Preset that amends one of these as a workflow fails, naming the merged workflow and the job. Amend the job instead: `Presets.amendWorkflow(workflows, "analysis", (w) -> w.amendJob("zizmor", (j) -> ...))`. What a tool set at workflow level (agnix's `env`) is on its job in the merged workflow. `workflowLayout { ["analysis"] = "separate" }`, or `["testing"]`, brings the separate keys back.
- **The escape hatch still counts.** A Preset that uses `raw` counts in the quality gate like any other use.
- **`upgrade` moves the package imports in your Presets.** Every `.pkl` file under `presets/` or `.scaffold/presets/` next to your config that imports the package gets the new version and checksum, as `scaffold.pkl` does, because a Preset left at the old version makes pkl stop with `Module version conflict`. Files outside those two folders are not moved, so a helper module that imports the package from elsewhere must be updated by hand.

## This repository's own Presets

`pantheon-scaffold` is rendered by its own scaffold: `.scaffold.pkl` at the root, with seventeen Presets in `presets/`. They import the package in this checkout by a relative path, so `upgrade` has nothing to move in them.

| Preset | What it does |
|---|---|
| `presets/adoption-receiver.pkl` | Not an amendment of a Builtin: it holds this repository's own workflow that receives the adoption reports (`docs/adoption.md`), added beside the Builtins' workflows in `.scaffold.pkl`. Its comments come from the verifier, so it keeps them as verified records, and it writes the rendered page into the body of the "Adoption reports" issue after each one. |
| `presets/reporter-worker.pkl` | Not an amendment of a Builtin either: this repository's workflow that builds and lints the adoption verifier, a Cloudflare Worker that only builds for wasm32 (`docs/guides/deploy-the-adoption-verifier.md`). |
| `presets/reporter-worker-deny.pkl` | Adds a step to the required Cargo Deny job that checks the reporter Worker's own lockfile against `deny.toml`, because the Worker is its own cargo workspace, which the Builtin's check of the root workspace never reads; the step runs even when the root check failed (`amendJob`). It appends the same lockfile to the scheduled `Advisory report` job, so a new advisory against the Worker reaches the tracking issue too. |
| `presets/backlog-issue.pkl` | Publishes the backlog issue with the runner built in this checkout, instead of a released runner that may not have `backlog` yet (`amendJob`, `insertStepsBefore`, `amendStep`). |
| `presets/checks-summary.pkl` | Adds `arbitre`, this repository's own advisory workflow, to the workflows the checks notice reads (`amendJob`, `amendStep`), so a finding on a line a pull request adds or changes is listed. |
| `presets/claude-hooks.pkl` | Adds the issue-session plugin's Claude Code hooks to the rendered `.claude/settings.json`: it parses the Builtin's JSON with `pkl:json` and renders it again with a `hooks` key (`amendFile`, [ADR-0067](adr/0067-hold-each-agent-session-to-one-issue-with-a-typescript-plugin.md)). |
| `presets/gitignore.pkl` | Adds this repository's own entries to the rendered `.gitignore`, among them `!.opencode/`, so the plugins stay tracked where a global ignore file leaves `.opencode/` out (`amendFile`). |
| `presets/issue-forms.pkl` | Adds a question to the **Proposed change** field of the rendered enhancement form: how this repository and its consumers will each use the feature. It also drops the link to the form for a new Builtin from `config.yml`, because this repository's "New issue" page offers that form itself. The render fails when the Builtin's wording moves and either edit no longer has a place (`amendFile`). |
| `presets/labels.pkl` | Adds this repository's own `tech-debt` label to the rendered `.github/labels.txt`, leaving the Builtin unchanged for consumers (`amendFile`). |
| `presets/own-actions.pkl` | Adds the composite actions this repository's hand-written workflows share, under `.github/actions/`, and turns Renovate off for them (`amendFile`). |
| `presets/own-deny.pkl` | Drops the Builtin's `.github/deny.toml`, because this repository keeps its own licence list (a filter). |
| `presets/own-layout.pkl` | Writes the files a consumer gets under `.github/` at the root, because this repository keeps its root layout ([ADR-0064](adr/0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md)). |
| `presets/own-shell-scripts.pkl` | Drops the test step of the `Shell scripts` job, and installs only `shellcheck` for it, because `ci-shell-tests.yml` runs the bats tests here. |
| `presets/renovate.pkl` | Turns Renovate off for this repository's test-only crates (`crates/scaffold-features/**`, `crates/scaffold-package-tests/**`), its Cucumber fixture projects (`features/projects/**`) and Cargo `dev-dependencies`, which the Builtin's fixture exclusions do not name. It also adds a custom manager for each of `fnox` and `age` in the `#MISE tools=` header of the script in `docs/guides/fnox-github-app-token.md`, groups each tool's `mise.toml` and header updates into one pull request, and strips the `v` from fnox's release tags, so a bump keeps the two pins equal. It turns on Renovate-based automerge as well: Renovate merges each of its pull requests itself once the required checks pass, with `platformAutomerge` off because the repository does not allow GitHub's auto-merge (`amendFile`). |
| `presets/rust-ci.pkl` | Installs every pinned tool in the Mitts install step and leaves the features crate out of the test step. It also adds `docs` to the categories of the `testing` workflow, so its jobs run on a documentation-only change, which the tests can break. It amends the `build-test` job of the merged `testing` workflow (`amendJob`, `amendStep`). |
| `presets/scaffold-check.pkl` | Builds the runner in this checkout and checks with it, instead of installing a released runner. It keeps the output in the log the pull request report reads (`tee "$RUNNER_TEMP/scaffold-check.log"`). It amends the `check` job of the merged `testing` workflow (`amendJob`, `insertStepsBefore`, `amendStep`). |
| `presets/site-runner.pkl` | Installs the Rust toolchain in the `Build site` job of the `pages` workflow, because the `site:build` task here builds the runner from this checkout ([own-site.md](own-site.md)) (`amendJob`, `insertStepsBefore`). |
