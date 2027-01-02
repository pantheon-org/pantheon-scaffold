# Adopting pantheon-scaffold in a repository

How to put one repository under the scaffold, keep it there, and take it out again. Written for the owner of a repository, Rust or not. Everything below was run in the Phase 7 proof, against scratch clones of the real Rust repositories, with the published release ([proof-report-0.1.3.md](evidence.md#release-proof)).

**Status.** No repository has adopted the package yet. Adopting stays the decision of each repository's owner. Check the release you pick: some early releases are on the known-bad list (see "Choosing a version").

## What you get

A scaffold config, `.scaffold/config.pkl` in your repository, says which options you use (`.scaffold.pkl` at the root works too). The runner renders a set of shared files from the package into your repository and keeps them in step.

| Kind | Meaning | Examples |
|---|---|---|
| **Owned** | The runner writes it, and refuses to overwrite a hand edit | the standard workflows, `.mise.toml`, `.rumdl.toml`, the nine shared scripts, `.github/hk.shared.pkl` |
| **Seeded** | Written once if it does not exist, then yours (one exception: [ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md)) | `mise.toml`, `hk.pkl`, `SECURITY.md` |
| **External** | Listed so it is known, never written by the runner | `mise.lock`, and `release.yml` written by `cargo-dist` |

To change what the package renders without giving up the rest of a Builtin, use a Preset: [presets.md](presets.md).

What the package does **not** touch: your source, your `Cargo.toml`, and anything it does not list. It never deletes a file it did not render, and it deletes an orphan only from a clean tracked tree, apart from [the scaffold's own uncommitted changes](runner-safety.md#orphan-deletion-and-the-delete-guard).

## Before you start

- A git repository with a **clean tracked tree**, on a branch of its own (see "Adopt on a clean branch").
- **Every command below runs from the repository root**, in a terminal.
- `mise` and the `gh` (GitHub CLI) tools installed and on the `PATH`. If `mise --version` prints nothing, follow [mise's install guide](https://mise.jdx.dev/getting-started.html). If `gh --version` prints nothing, install the GitHub CLI from [cli.github.com](https://cli.github.com/). Then sign in with `gh auth login` (choose **GitHub.com**, **HTTPS**, and **Login with a web browser**), and check it with `gh auth status`, which must name the account and say `Logged in`.
- Write access to the repository. Importing the rulesets also needs **admin** access to the repository ([.github/rulesets/README.md](../.github/rulesets/README.md)).
- A runner exists for `linux-x64`, `linux-arm64` and `macos-arm64` only. There is none for Intel Macs or musl Linux, and a `windows-x64` build is released but not locked unless the repository opts in.

## Choosing a version

Pick the newest release that is not on the known-bad list:

```sh
gh release list --repo pantheon-org/pantheon-scaffold
curl -s https://raw.githubusercontent.com/pantheon-org/pantheon-scaffold/main/known-bad.json
```

Below, `VERSION` stands for the version you picked, for example `0.1.5`. Versions are never re-published and never deleted: a bad release is superseded by the next patch version and listed in `known-bad.json`, and the runner warns when your package is on that list.

## First-time setup

### 1. Install the runner with mise

In the repository root, create `mise.toml` if it does not exist, and add this to it. It installs the runner before the first render. The first render then writes `.mise.toml` with the same settings and the runner pin; `.mise.toml` wins a conflict, so you can remove the duplicate lines from `mise.toml` afterwards. Your own tools stay in `mise.toml`.

```toml
[settings]
lockfile = true
locked_verify_provenance = true
lockfile_platforms = ["linux-x64", "linux-arm64", "macos-arm64"]

[tools]
pkl = "0.32.2"
"github:pantheon-org/pantheon-scaffold" = "VERSION"
```

Always set `lockfile_platforms`. Without it mise locks every platform it knows, and for a platform with no runner it records some other file of the release as if it were one.

Write the first `mise.lock` with the mise version the scaffold's workflows use, which is 2026.10.25 for this release. A newer mise can start the file in a format that version does not read, and CI then fails with `is not in the lockfile` although everything passes on your machine. If `mise --version` shows another version, run `mise x aqua:jdx/mise@2026.10.25 -- mise lock` in place of the first command below. Later runs of `mise lock`, and `upgrade`, keep the format of the file that is there, so any version will do.

```sh
mise lock
mise install --locked
mise x -- pantheon-scaffold --version     # prints VERSION
```

`mise install --locked` fails on a checksum that does not match or an attestation that does not verify. It also installs hk's git hooks into the repository (through `git config`), so expect the hook commands to appear.

### 2. Get the package checksum, from a release you have verified

Run these from the repository root. `gh` must be signed in (see "Before you start").

```sh
gh release download vVERSION --repo pantheon-org/pantheon-scaffold -p checksums.txt
gh attestation verify checksums.txt --repo pantheon-org/pantheon-scaffold \
  --signer-workflow pantheon-org/pantheon-scaffold/.github/workflows/release.yml \
  --source-ref refs/tags/vVERSION --deny-self-hosted-runners
grep ' pantheon-scaffold@VERSION$' checksums.txt      # the checksum to use below
```

The `grep` line prints one line; that line, including the checksum at its start, is what the next step needs. If it prints nothing, the version has no package file under that name: check the version in both the download and the `grep`, or pick the newest release again. An `attestation verify` failure means the file was not attested by this repository's release workflow on the tag `vVERSION`; do not use it. `--signer-workflow` and `--source-ref` are what make it that check: with `--repo` alone, an attestation made by any workflow of the repository, on any branch, would pass.

### 3. Write `.scaffold/config.pkl`

Create `.scaffold/config.pkl` in the repository (make the `.scaffold/` folder first). Replace `SUM` with the checksum from the last command, and `VERSION` with the release from "Choosing a version". This example is the one used for the Rust tools with a binary and a skill; the options are explained in the next section.

```pkl
amends "package://github.com/pantheon-org/pantheon-scaffold/releases/download/vVERSION/pantheon-scaffold@VERSION::sha256:SUM#/Config.pkl"
import "package://github.com/pantheon-org/pantheon-scaffold/releases/download/vVERSION/pantheon-scaffold@VERSION::sha256:SUM#/Builtins.pkl"

options {
  ecosystem = "rust"
  toolchain = "1.96.1"
  crateName = "my-crate"
  skillName = "my-skill"
  localFiles {} // each workflow and script of your own, with the reason; see "Local files" below
}

workflows { ...Builtins.standardWorkflows(options) }
files {
  ...Builtins.standardFiles(options)
  ...Builtins.baseFiles(options)
  ...Builtins.toolingFiles(options)
  ...Builtins.miseFiles(options)
  ...Builtins.hkFiles(options)
}
```

`upgrade` moves the version and the checksum in both places, so you edit them by hand only this once.

A repository that is not Rust writes `ecosystem = "typescript"` (the default, so it may be left out) and no `toolchain`, `crateName` or `skillName` unless it has them. `python` and `go` reserve the value and render the same set as `typescript` for now.

### 4. Look before you write, then render

```sh
mise x -- pantheon-scaffold render --dry-run
```

The first render refuses every file that already exists and differs from the package's (exit 3), and lists them. That is the safe default. Look at each. When you accept the package's version of them, render with `--force`:

```sh
mise x -- pantheon-scaffold render --force
mise x -- pantheon-scaffold check      # exit 0: every owned file matches
mise x -- pantheon-scaffold render     # writes 0 files
```

Commit the result, including `.scaffold/manifest.json` (what the runner knows it wrote) and `mise.lock`. Do **not** commit `.pkl-gen/cache/`: the rendered `.gitignore` already ignores it, and the cache rumdl writes in `.rumdl_cache/`.

## The options

| Option | Default | What it changes |
|---|---|---|
| `ecosystem` | `"typescript"` | The language of the repository. `"rust"` renders the Rust Builtins (`rust-ci`, `rust-toolchain`, `cargo-deny`) and needs `toolchain`; `"typescript"`, `"python"` and `"go"` leave them out, so a repository that is not Rust needs no toolchain and writes no Rust file, no cargo entry in `dependabot.yml` and no Rust in `.mise.toml` and no `fmt` task in `mise.toml`. `"python"` and `"go"` reserve the value and render the same set as `"typescript"` for now. It also defaults `skills` and `binary` |
| `toolchain` | unset | the Rust toolchain every file that names one uses. Required while a Rust Builtin is present, and refused with an ecosystem that is not `"rust"` |
| `securitySettings` | all four `true` | the GitHub security settings the repository asks for: `privateVulnerabilityReporting`, `secretScanning`, `secretScanningPushProtection` and `dependabotAlerts`. It renders no file: `pantheon-scaffold settings` compares it with GitHub. Leave one out with `securitySettings { dependabotAlerts = false }`: `false` means the repository does not ask for it, so it is not compared and never turned off. `secretScanningPushProtection` needs `secretScanning`, so leaving out secret scanning leaves out both. A Preset can change it too |
| `skills` | on for `"rust"`, off otherwise; needs `skillName` | adds `ci-audit-skill.yml`, and the skill lines of `.coderabbit.yaml` or `.pr_agent.toml`, `SECURITY.md` and the `agnix` files |
| `skillGate` | `"regression"` | when `ci-audit-skill.yml` fails on the skill's grade. `"regression"` also grades the skill on the base commit (a pull request's base, or the commit a push moved from) and fails only when the grade is below B and lower than the base grade, or below B with no base grade (a new skill); a skill already below B that the change did not lower passes with a warning, and a drop that stays at B or above is a warning. `"floor"` fails on any grade below B, the bar before 0.5.3 |
| `binary` | on for `"rust"`, off otherwise; needs `crateName` | adds `dist-workspace.toml`, `release-dist-check.yml`, `tag-release.sh`, the dist lint config, and the artifact-action ignore in `dependabot.yml` |
| `features` | `"default"` | `"all"` builds and tests with `--all-features` |
| `compositeAction` | `false` | the repository's own `action.yml` is audited and scanned |
| `releaseDryRun` | follows `binary` | adds `release-dry-run.yml`: on the release-please pull request, and on no other, every cargo-dist target is built with `dist build --artifacts=local`, so a build that breaks turns the release pull request red before the tag exists. Publishes nothing. `false` leaves the workflow out |
| `releaseShape` | follows `binary` (`"cargo-dist"` with a binary, otherwise `"published"`) | how a release is made: `"draft"` makes release-please create a draft that your own release workflow publishes (see [Releasing with release-please](#releasing-with-release-please)); it cannot be used with `binary` |
| `releaseAutomerge` | `"always"` | `"always"`: the Monday schedule merges the release PR and so publishes a release, behind its checks and file gates; `"variable"`: the Monday merge only runs when the repository variable `RELEASE_AUTOMERGE_SCHEDULE` is `true`, so the pull request is merged by hand unless that switch is on. The default was `"variable"` in 0.4.0; an existing config that leaves this unset is pinned to `"variable"` by `upgrade`, and `render` and `upgrade` warn until the config sets it |
| `releaseAutomergeCron` | `"37 8 * * 1"` | the cron of that Monday schedule, in the five fields GitHub reads (minute, hour, day of month, month, day of week) and in UTC. GitHub dispatches a scheduled run when it gets to it rather than at the minute it names, so read the hour as the earliest it starts; a repository that wants the merge in the small hours sets its own (`"17 2 * * 1"` for Monday 02:17 UTC). A value that is not five fields stops the render |
| `releaseWorkflowName` | `"release-please"` | the file name, without `.yml`, of the release-please workflow under `.github/workflows/`, and its key in `standardWorkflows`: `dependabot.yml` or `renovate.json5` lists that file, and a Preset amends it under the same name (`Presets.amendWorkflow`). The next `render` deletes the file under the old name. `"release"` is refused with `binary` and with `releaseShape = "draft"`, which have a `release.yml` of their own |
| `versionFile`, `versionCommitScope` | unset | adds the release-bump workflow, which sets the `version = "x.y.z"` line of that file to the next patch after a release (needs `releaseShape = "draft"`) |
| `dependabotGithubActions` | `"auto"` | whether the updater watches GitHub Actions: the github-actions entry of `dependabot.yml`, or Renovate's github-actions manager. `"auto"` turns it on for a repository with a `binary`, a `compositeAction`, `releaseShape = "draft"`, a workflow Builtin left out with `without`, or a workflow file of its own in `.github/workflows/`, and off otherwise (a repository whose workflows are all rendered gives Dependabot nothing to scan, and it fails with `dependency_file_not_found`). A repository with an `action.yml` but no `compositeAction` sets `"on"`; `"off"` turns it off. The workflows the scaffold renders are left out either way. See [Upgrading](#upgrading) |
| `seedReleaseConfig` | `true` | seeds `.github/release-please-config.json` and `.github/release-please-manifest.json` once; `false` when your release-please configuration is elsewhere |
| `seedReleaseVersion`, `seedReleaseType` | unset (`0.0.0`, and `simple` or `rust` by shape) | the version the seeded manifest starts at (`x.y.z`, no `v`) and the `release-type` of the seeded config. `migrate` writes them from the repository's latest release tag or version file and from an existing release-please `release-type`, so the version line continues ([migrate.md](migrate.md#the-release-history)). Like the seeds, they matter only the first time the files are written, with one exception: `seedReleaseType = "node"` also lets the Monday merge of `release-automerge` accept `package.json`, `package-lock.json`, `npm-shrinkwrap.json`, `samples/package.json` and a root `changelog.json` in the release pull request ([workflow-layer.md](workflow-layer.md)) |
| `duplicateIgnore` | none | workflows of your own, by path (`".github/workflows/ai-hygiene.yml"`), that the duplicate check of `migrate` and `check` leaves alone; `"*"` leaves out every one. `migrate --ignore-duplicate <path>` writes it ([migrate.md](migrate.md#a-workflow-that-duplicates-a-builtin)) |
| `localFiles` | unset; `init` and `migrate` write `localFiles {}` | the workflows, scripts and actions of your own, by path, each with the reason it is not the scaffold's. Once it is set, `check` fails on one that is not listed. See [Local files](#local-files) |
| `conventionalCommitsEvent` | `"pull_request"` | the event that starts `pr-conventional-commits.yml`. `"pull_request"` needs no token and no checkout, because the workflow only reads the pull request title. `"pull_request_target"` is the trigger of the pantheon-adr copy: GitHub blocks it on public repositories by default (brownouts from November 2026, enforced from 2 December 2026) unless an Actions event policy allows it. A `pull_request` run uses the workflow file of the pull request branch, a `pull_request_target` run the one on the base branch |
| `reviewBot` | `"auto"` | the review bot: `"pr-agent"`, `"coderabbit"`, or `"auto"` (pr-agent, unless the repository already has a `.coderabbit.yaml`). See [feature-toggles.md](feature-toggles.md#the-review-bot) |
| `prAgentProviders` | OpenCode Go, Gemini, Mistral, Cerebras | the LLM providers of the pr-agent workflow, in order: the first is the primary model, the rest are fallbacks. One is valid. An entry can set `apiBase` for an OpenAI-compatible endpoint |
| `astroSite` | unset | renders a documentation site from the repository's own Markdown: `site/`, the mise tasks `site:install`, `site:build` and `site:preview`, and the `pages` workflow set to build it. `astroSite = new {}` publishes every page in `docs/`. After switching it on, run `mise lock`. See [site.md](site.md) |
| `pages` | unset | renders `.github/workflows/repo-pages.yml`: a mise task builds a static site and it is deployed to GitHub Pages by hand on `main` (`deploy = "dispatch"`, the default) or on every push to `main` (`deploy = "push"`). Set `buildTask`, `installTask`, `artifactPath` and `needs` too: see [workflow-layer.md](workflow-layer.md#the-pages-builtin) |
| `rulesets` | `false` | renders `.github/workflows/repo-rulesets.yml` and `.github/scripts/check-rulesets.sh`, which compare every file under `.github/rulesets/` with the live repository rulesets on a push to `main`, weekly and by hand, and warn about each difference. It never fails a run. The live comparison needs the `RULESET_READ_TOKEN` secret (a fine-grained token with Administration: read); without it the files are validated only. See [workflow-layer.md](workflow-layer.md#the-rulesets-builtin) |
| `cancelOnFailure` | `true` | adds a `<job>-cancel-run` watcher job beside each job that another job of its workflow can still be running beside, so a failing job cancels the rest of the run. Only the watcher holds `actions: write`. A workflow of one job or of a chain renders none; a workflow opts out alone with `cancelOnFailure = false`. See [workflow-layer.md](workflow-layer.md#cancelling-the-run-when-a-job-fails) |
| `prIssue` | `false` | renders `.github/workflows/pr-issue.yml`, whose `Pull Request Issue` job fails a pull request whose description names no issue, and the branch check of the `hk` pre-push hook. See [workflow-layer.md](workflow-layer.md#the-pr-issue-builtin) |
| `prTemplate` | `"enforce"` | with `prIssue`, whether the same job fails a description that does not fill in `.github/pull_request_template.md` (every `##` heading, in order, each written): `"enforce"` fails, `"warn"` annotates and passes, `"off"` leaves the step and its script out. Any other value with `prIssue` off is an error. See [workflow-layer.md](workflow-layer.md#the-template-check-enforce-warn-off) |
| `prIssueRefs` | `"enforce"` | with `prIssue`, what the same job does with `Refs #N`: it is accepted on a Feature, or with a non-empty `Remaining:` line in the description; otherwise `"enforce"` fails, `"warn"` annotates and passes, `"off"` looks nothing up and drops `issues: read`. Any other value with `prIssue` off is an error. See [workflow-layer.md](workflow-layer.md#the-refs-rule-enforce-warn-off) |
| `telemetry` | `false` | renders `.github/workflows/repo-telemetry.yml` and `.github/scripts/send-adoption-report.sh`, which report the repository's package and runner version, ecosystem, options, Builtins, Preset names, drift count and `check` result to pantheon-scaffold, proved by the job's GitHub OIDC token. The job holds no secret, only `contents: read` and `id-token: write`. Off, a repository sends nothing. See [workflow-layer.md](workflow-layer.md#the-telemetry-builtin) |
| `codeql` | `false` | renders `.github/workflows/scan-codeql.yml`: GitHub CodeQL code scanning of the language of `ecosystem` (`javascript-typescript`, `python` or `go`), on every pull request, every push to `main` and weekly, with no path filter. Needs code scanning: free on a public repository, GitHub Advanced Security on a private one. `true` with `ecosystem = "rust"` is an error, as is `true` with `without { "codeql" }` ([workflow-layer.md](workflow-layer.md#the-codeql-builtin)) |
| `actionsLock` | `false` | renders `.github/workflows/ci-actions-lock.yml`, whose `Verify actions.lock` job checks `.github/workflows/actions.lock` with `gh actions-lock --verify` on every pull request and push to `main`, and adds a step to `repo-upgrade-scaffold.yml` that regenerates the lock with `--no-narrow`. The lock is yours: create it once, see [Locking the actions](#locking-the-actions) |
| `dependencyDashboard` | unset (on where Renovate renders) | where `options.updater` resolves to `renovate`, renders `dependencyDashboard: { pinned: true, labels: ["dependencies"] }` in `.github/renovate.json5`, so the hosted Renovate app keeps its Dependency Dashboard issue pinned and labelled; `false` renders `dependencyDashboard: { enabled: false }`. `true` with Dependabot, or with `renovate` left out by `without`, stops the render. An existing config that leaves it unset is pinned to `false` by `upgrade`, and `render` and `upgrade` warn until the config sets it. See [feature-toggles.md](feature-toggles.md#the-dependency-updater) |
| `backlogIssue` | `false` | renders `.github/workflows/repo-backlog-issue.yml`, which keeps the backlog order (priority, effort, age) in one pinned issue with `pantheon-scaffold backlog publish` when an issue changes and nightly, and adds the `needs-human` label to `.github/labels.txt`. It needs the `Priority` and `Effort` issue fields. See [workflow-layer.md](workflow-layer.md#the-backlog-issue-builtin) |
| `backlogGate` | unset | needs `backlogIssue`. `"status"` gates the backlog page on the native issue Status: the publish step runs `backlog publish --gate status`, which ranks only issues whose Status is in the planned or started category (`Todo`, `In progress`, `In review` by default) and lists the rest under "Needs review". Cannot be set with `backlogReadiness`. See [workflow-layer.md](workflow-layer.md#the-backlog-issue-builtin) |
| `backlogReadiness` | unset | deprecated: use `backlogGate = "status"`, and `render` and `check` warn while it is set. Needs `backlogIssue`. Names the single-select issue field that gates the backlog page: the publish step runs `backlog publish --readiness <field>`, which ranks only issues whose field reads `Ready` and lists the rest under "Needs review". See [workflow-layer.md](workflow-layer.md#the-backlog-issue-builtin) |
| `issueReview` | unset | set with `new IssueReview { model = "..." }`. Renders `.github/workflows/repo-issue-review.yml`, its three scripts and `.github/issue-review-checklist.md`, and adds `needs-human` to `.github/labels.txt`: a model reviews each new issue with no token and no tool, and a second job comments and moves a passing issue to the planned native Status. `fieldId` is deprecated: set, the review also writes the `Readiness` field, and `render` and `check` warn. It sends issue text to the model provider and needs its key as a repository secret. See [workflow-layer.md](workflow-layer.md#the-issue-review-builtin) |
| `bdd` | `false` | TypeScript and Rust only. Runs the acceptance criteria as Gherkin scenarios: seeds `features/` with an example, its steps and a README, pins the runner and adds the `test:bdd` task to `.mise.toml`, renders `.github/workflows/ci-bdd.yml`, and asks the bug and enhancement forms for Given/When/Then checkbox items. Commit the lock files it names, and make `bdd` a required check. See [workflow-layer.md](workflow-layer.md#the-bdd-builtin) |
| `rustIdioms` | `false` | Rust only. Renders the idiomatic Rust rule as `.agents/rules/rust.md` and adds the lints it names to the Clippy step of `ci-rust.yml`, so CI fails on them. Copy the `[workspace.lints]` block from the rule's Enforcement section into your `Cargo.toml` so a local `cargo clippy` agrees; the two documentation lints (`missing_errors_doc`, `missing_panics_doc`) are in the rule and the block, but the Builtin does not add them to CI yet because existing public functions must document their errors and panics first. See [workflow-layer.md](workflow-layer.md#the-rust-idioms-builtin) |
| `rustComplexity` | `false` | Rust only. Renders `clippy.toml` with the thresholds (cognitive complexity 15, 100 lines, 7 arguments, type complexity 250) and adds clippy's four complexity lints to the Clippy step of `ci-rust.yml` and the pre-push clippy step of `.github/hk.shared.pkl`. See [workflow-layer.md](workflow-layer.md#the-rust-complexity-builtin) |
| `rustUnusedDeps` | `false` | Rust only. The `build-test` job of `ci-rust.yml` installs [cargo-shear](https://github.com/Boshen/cargo-shear) from the CI tool lock in `.scaffold/mise/` and fails on a dependency no code uses, one in the wrong table, an unused workspace dependency or a source file no module links. It does not expand macros: list a dependency only a macro uses, with a comment saying why, in `[workspace.metadata.cargo-shear] ignored`. See [workflow-layer.md](workflow-layer.md#the-rust-unused-deps-builtin) |
| `rustNextest` | `false` | Rust only. The `build-test` job of `ci-rust.yml` runs the tests with cargo-nextest, which stops a hung test and names it, then the doctests. Writes `.github/nextest.toml` once. A test target with `harness = false` must answer nextest's `--list` ([workflow-layer.md](workflow-layer.md#the-rust-nextest-builtin)) |
| `scaffoldFirst` | `false` | renders `.agents/rules/scaffold-first.md` through `Builtins.toolingFiles(options)`, an agent rule that says to run [`pantheon-scaffold builtins`](builtins.md) before adding CI, tooling or scripts. You point your harness at it. See [workflow-layer.md](workflow-layer.md#the-scaffold-first-builtin) |
| `conflictMarkers` | `false` | renders `.github/workflows/ci-conflict-markers.yml`, whose `Conflict Markers` job fails when a tracked file holds a merge-conflict marker, `.github/scripts/check-conflict-markers.sh` through `Builtins.toolingFiles(options)`, and a `conflict-markers` step in the pre-commit hook of `.github/hk.shared.pkl` that checks the staged text. A Markdown heading underlined with exactly seven `=` is reported too: make the underline longer or shorter. See [workflow-layer.md](workflow-layer.md#the-conflict-markers-builtin) |
| `fileSizeLimits` | `false` | renders `.github/workflows/ci-file-size.yml`, whose `File Size` job fails a pull request that grows a file past the larger of its limit and its size on the base branch, `.github/scripts/check-file-sizes.sh`, and seeds the limits in `.github/file-size-limits.conf`, which are yours to edit. See [workflow-layer.md](workflow-layer.md#the-file-size-builtin) |
| `shellScripts` | `false` | lints and tests your own shell scripts. Renders `.github/workflows/ci-shell-scripts.yml`, whose `Shell scripts` job runs ShellCheck on every tracked `.sh`, `.bash` and `.bats` file and the bats tests in `tests/shell/`, and fails when a script of yours in `.github/scripts/` has no test; `.github/scripts/check-shell-scripts.sh`; the bats helper `tests/shell/test_helper.bash`; and a `bats` pin with the `lint:shell` and `test:shell` tasks in `.mise.toml`. Run `mise lock` after the render and commit `mise.lock`. Needs the `mise` builtin. See [workflow-layer.md](workflow-layer.md#the-shell-scripts-builtin) |
| `shellScriptsExclude` | empty | needs `shellScripts`. Paths the lint leaves out, such as test fixtures that are bad on purpose: globs from the root of the repository, for example `shellScriptsExclude { "crates/*/tests/fixtures/**" }`. See [workflow-layer.md](workflow-layer.md#the-shell-scripts-builtin) |
| `evaluatedProjects` | `false` | looks again at the outside projects you evaluated for ideas. Renders `.github/workflows/repo-evaluated-projects.yml` and `.github/scripts/evaluated-projects.sh`, which on the first days of January, April, July and October compare each project recorded in the `## Reviewed` table of an issue with the commit reviewed last, and list the changed ones in one issue. See [workflow-layer.md](workflow-layer.md#the-evaluated-projects-builtin) |
| `issueFieldVariables` | `false` | gives the workflows that open issues the ids of your organisation's Priority and Effort fields. Renders `.github/scripts/issue-field-variables.sh` and the task `issue-fields:variables` in `.mise.toml`: `mise run issue-fields:variables` prints what would change, and with `-- --apply` it sets the repository variables `PRIORITY_FIELD_ID` and `EFFORT_FIELD_ID`. Needs the `mise` builtin. See [workflow-layer.md](workflow-layer.md#the-issue-field-variables-builtin) |
| `agentPolicy` | `false` | renders `.github/workflows/pr-agent-policy.yml` and `pr-agent-policy-trigger.yml`, which post a failing `Agent Policy` commit status on a pull request whose diff touches what `.scaffold/agent-policy.conf` flags, until it carries the `agent-policy-approved` label; the two scripts it runs; and that policy file, written once. `true` with `without { "agent-policy" }` is an error ([workflow-layer.md](workflow-layer.md#the-agent-policy-builtin)) |
| `agentPolicyCommand` | `false` | renders `.github/workflows/pr-agent-policy-command.yml` and `.github/scripts/agent-policy-approve.sh`, so a code owner can approve a flagged pull request with a `/approve` comment. Needs `agentPolicy` and the App of `appName`; `true` without `agentPolicy` is an error ([workflow-layer.md](workflow-layer.md#the-agent-policy-builtin)) |
| `mittsHook` | `false` | Rust only, needs the `hk` and `rust-ci` Builtins. The pre-push `test` step runs through `.github/scripts/mitts-or-cargo.sh`: with [Mitts](https://github.com/alex09x/mitts) where it is installed, so a worktree reuses the dependencies another one built, and with cargo where it is not. See [tooling-layer.md](tooling-layer.md#testing-through-mitts) |
| `mittsCi` | `false` | Rust only, needs the `rust-ci` and `mise` Builtins. The `rust-ci` job builds and tests through Mitts, with its store cached beside `rust-cache`, and `.mise.toml` pins Mitts. Run `mise lock` after the render and commit `mise.lock`. See [tooling-layer.md](tooling-layer.md#testing-through-mitts) |
| `markdownlint` | `false` | Lints the Markdown with markdownlint-cli2 instead of rumdl: pins `npm:markdownlint-cli2` in `.mise.toml`, adds a `markdownlint` hook step and the `lint` tasks to the seeded `mise.toml`, and leaves `rumdl` and `.rumdl.toml` out. It renders no configuration: the repository owns its `.markdownlint.yaml` or `.markdownlint-cli2.*`, and needs node for the npm tool. `migrate` and `init` turn it on when they find a markdownlint config. Leaving `markdownlint` out in `options.without` while this is on is an error |
| `biome` | `false` | Checks and formats JavaScript, TypeScript and JSON with Biome: pins `biome` in `.mise.toml` and adds a `biome` hook step. It renders no configuration: the repository owns `biome.json`. The step leaves every file the scaffold owns alone, as the `markdownlint` step does. `migrate` and `init` turn it on when they find one |
| `plumberMinPoints` | unset | the minimum Plumber score, 0 to 100, below which `scan-plumber.yml` fails. Unset, only a Critical finding blocks. Set, the Plumber action runs without `soft-fail` and with `min-points`, so a score under it blocks too, and so does a transient scan error. See [workflow-layer.md](workflow-layer.md#the-plumber-score-gate) |
| `checksSummary` | `true` | keeps a notice at the end of each pull request's description that lists only the checks that failed or need a look, and stops agnix, Plumber, ctxharness, the secret scan and the scaffold check posting their own comments. Renders `pr-checks-summary.yml` and `checks-summary.sh`. `false` leaves it out, and each tool comments as before. See [workflow-layer.md](workflow-layer.md#the-reporting-recipe) |
| `plumberComments` | `true` | shows the High, Medium and Low findings that the gate does not block on: one rolling issue for what is on `main` and a report on each pull request from the same repository (in the job summary, or a comment with `checksSummary = false`). It widens the `plumber` job to `issues: write` and, with `checksSummary = false`, `pull-requests: write` and renders `plumber-file-issues.sh` and `plumber-assemble-comment.sh` under `.github/scripts/`. `false` keeps the findings in the Security tab only. See [workflow-layer.md](workflow-layer.md#the-plumber-findings-issue-and-comment) |
| `plumberSecurityJobs` | `false` | turns on Plumber's `securityJobsMustNotBeWeakened` control in `.github/plumber.yaml`. Its finding (ISSUE-410) is Critical, so it blocks a pull request: on GitHub it fires on a job with a job-level `continue-on-error: true` whose name matches a security pattern such as `*scan*`. Check your own workflows before you turn it on. See [workflow-layer.md](workflow-layer.md#the-plumber-controls) |
| `ctxharnessIssues` | `true` | keeps tracked issues for the agent-doc drift that `ci-agent-docs.yml` reports: one for a missing path and one for a failing assertion, opened on a push or a pull request, refreshed and closed by the run on `main`. It widens the `ctxharness` job to `issues: write` and renders `ctxharness-file-issues.sh` under `.github/scripts/`. `false` keeps the report to the job summary and the pull request comment. See [workflow-layer.md](workflow-layer.md#the-drift-issues) |
| `scorecardPublish` | `true` | whether `scan-scorecard.yml` publishes the OpenSSF Scorecard results to the Scorecard API, which the Scorecard badge reads. The API takes results from a public repository only, so a private repository sets `false`: the score then shows in the Security tab only. See [workflow-layer.md](workflow-layer.md#the-scorecard-builtin) |
| `secretScanners` | unset (both scanners) | which scanners of the `secrets` Builtin are on, written `secretScanners = new Listing { "kingfisher" }` (a bare `secretScanners { ... }` block amends nothing). `betterleaks` is the gate: its job in `scan-secrets.yml`, its two scripts, the seeded `.github/betterleaks.toml`, the `betterleaks` pre-commit step of `.github/hk.shared.pkl` and its pin in `.mise.toml`. `kingfisher` is the audit: its full-history job. A scanner left out renders none of its parts; an empty list, a repeat, or a list while `without` leaves out `secrets` stops the render with an error |
| `without` | empty | builtins left out, by name (next section) |
| `workflowLayout` | empty (every recipe `"merged"`) | how a group of builtins is laid out, by recipe. By default `scan-analysis.yml` holds the jobs of zizmor, agnix, aislop, plumber and ctxharness, and `ci-testing.yml` those of rust-ci, inline-scripts and scaffold-check. `workflowLayout { ["analysis"] = "separate" }` (or `["testing"]`) renders one workflow for each instead. `without` still switches each builtin off by its own name. See [workflow-layer.md](workflow-layer.md#merged-workflows-recipes) |
| `localActions` | empty | builtins whose job steps render as a composite action under `.github/actions/`, which the job calls, with the builtin's scripts beside it. Only `agnix` can be named. While one is rendered, `inline-scripts` shellchecks the `run` blocks of your actions and Renovate leaves the rendered ones alone. See [workflow-layer.md](workflow-layer.md#local-actions) |
| `alwaysRun` | empty | workflow keys (file name without `.yml`) whose changed-path policy is turned off, so the workflow runs on every change. The job-level gated workflows (`rust-ci`, `cargo-deny`, `zizmor`, `agnix`, `aislop`, `plumber`, `scaffold-check`, `inline-scripts`, and the merged recipes `analysis` and `testing`) lose their `changes` job and gating; the path-filtered ones (`commit-types`, `audit-skill`, `dist-check`, `sync-labels`) lose their `paths`. For a merged recipe name `analysis` or `testing`, not a tool inside it. See [workflow-layer.md](workflow-layer.md#changed-path-policy) |

A toggle that needs a name and has none stops the render with an error that names the option. Details and what each toggle removes: [feature-toggles.md](feature-toggles.md).

### Local files

Set `localFiles` to have `check` ask, before a workflow or a script of your own is merged, why it is not the scaffold's ([ADR-0100](adr/0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md)). `init` and `migrate` set it in the config they write. In a repository that has not set it, `check` and `upgrade` warn and name the files, and `check --strict` exits 4 ([ADR-0102](adr/0102-ask-for-a-reason-for-local-files-at-adoption-and-warn-where-the-option-is-unset.md)).

```pkl
options {
  localFiles {
    [".github/workflows/deploy.yml"] = "deploys to our own hosting"
    [".github/scripts/seed-data.sh"] = "https://github.com/pantheon-org/pantheon-scaffold/issues/123"
    [".github/actions/setup/"] = "installs a tool only this repository uses"
  }
}
```

To turn it on, set `localFiles {}`, commit, and run `pantheon-scaffold check`: it exits 4 and names each file to list. From then on:

- **A file with no entry fails `check`, with exit 4.** That covers every file git tracks under `.github/workflows/`, `.github/scripts/` and `.github/actions/` that the scaffold does not render, except Markdown. A file you have not added to git yet is not seen.
- **An entry that covers nothing fails too**, so the list stays true: a file you deleted, or one the scaffold renders now.
- **An action can be named by its folder**, `.github/actions/<name>/`. Any other folder is refused: name its files one by one.
- **An empty reason stops the render.** Whether a reason is a good one is for the reviewer.

Before you add a file, look for the feature in [the options](#the-options) and in [workflow-layer.md](workflow-layer.md). When the scaffold has it, switch it on. When it does not, and another repository would want it, [open an issue](https://github.com/pantheon-org/pantheon-scaffold/issues/new/choose) and give its link as the reason: you can merge your own version meanwhile. When only your repository needs it, say so in the reason.

## Leaving builtins out: `options.without`

`options.without` lists builtins to leave out, by the folder names under `pkl/Builtins/` in the package (`plumber`, `aislop`, `rumdl`, `pull-request-template`, `mise`, `hk` and the rest; the list is `builtinNames` in `Shared.pkl`):

```pkl
options {
  ecosystem = "rust"
  toolchain = "1.96.1"
  without { "plumber"; "aislop" }
}
```

What it does:

- The aggregators (`standardWorkflows`, `standardFiles`, `baseFiles`, `toolingFiles(options)`, `workflowFiles(options)`, `miseFiles`, `hkFiles` and the others) skip a left-out builtin and keep the order of the rest. `dependabot.yml` stops excluding workflow files that are not rendered. With `without` empty the render is what it was.
- `options.ecosystem` also leaves builtins out: `typescript` (the default), `python` and `go` act as if `rust-ci`, `rust-toolchain` and `cargo-deny` were in `without`, so naming one of them is allowed and no `toolchain` is needed.
- It affects only the aggregators. A single builtin function (`Builtins.rustCi(options)`) renders whatever you pass it, and not spreading an aggregator is not leaving its builtins out. A Preset cannot remove a builtin; `without` does. A Preset can remove one job with `removeJob` ([presets.md](presets.md#recipes)), which keeps the builtin's files.
- A name that is not a builtin, an empty name, or a name listed twice stops the render with an error that lists the builtins.
- A builtin that cannot work without another fails with an error that names both and the way out. `commit-types` needs `conventional-commits`, and `rust-ci` needs `rust-toolchain` and `cargo-deny`, because its `check-toolchain-version.sh` reads their files. Leave the dependent out too, or keep the other.
- `mise` and `hk` are not on that list, because you can supply `.mise.toml` and `hk.pkl` yourself. If you leave `mise` out, `scaffold-check`, `release`, `upgrade` and the toolchain check of `rust-ci` still read `.mise.toml` and the runner pin in it, so write your own.
- What stays reads what is left out. `.mise.toml` pins only the tools a present builtin needs, and has only the env and hooks of the builtins that are present; the seeded `mise.toml` keeps its own tasks; `.github/hk.shared.pkl` holds only the steps of the builtins that are present; and text that names another builtin (the `mise run lint` hint in `.rumdl.toml`, the zizmor header, the hk comments) appears only when it is true. `.rumdl.toml` keeps its ignore for the pull request template whatever is left out, because it does nothing when that file is absent. The owners and the full list are in [feature-toggles.md](feature-toggles.md#what-a-left-out-builtin-changes-in-the-files-that-stay).

In a repository that already uses the scaffold, leaving a builtin out is a render like any other:

- Its owned files are deleted on the next `render` when they are tracked, unedited and the tree is clean. A file you edited by hand makes the render refuse (exit 3, "it is not deleted"), and `--force` deletes it together with your edit.
- A seeded file is never deleted, and never re-rendered once its Builtin is left out. Leaving out `hk` removes `.github/hk.shared.pkl`, and also the `hk` pin, `HK_MISE` and the hooks from `.mise.toml`. The `setup` and `check` tasks are in the seeded `mise.toml`, so they stay; delete them yourself if you want them gone. It keeps `hk.pkl`, which still imports the file that is gone: delete `hk.pkl` yourself, or, to keep your own `hk.pkl`, add `hk = { version = "latest", lazy = true }` to `mise.toml`. Leaving out `rust-ci` or `rumdl` removes their steps from `.github/hk.shared.pkl` but keeps a `hk.pkl` of yours that calls them by name, and that breaks: edit your `hk.pkl`. The same goes for `SECURITY.md`.
- `mise.lock` belongs to mise and is not touched: run `mise lock` after you change `.mise.toml` or `mise.toml`, and so after you change `options.without`, because dropping or adding a tool changes the file. A `.mise.toml` you edited by hand is refused on the next render (exit 3), as any owned file is.
- Putting a builtin back writes its files again.

Checks: `crates/scaffold-package-tests/tests/presence.rs` (what each of the 34 builtins removes when it is left out, the errors, and the cases above in a scratch git repository) and `features/without.feature`.

## What the render changes in a real repository

Expect these, all of which were checked in the proof against the four repositories:

- **Workflows are rewritten from data.** The triggers, permissions, steps and every `run:` script are equal. Layout changes, the key `on` is quoted, and explanatory comments inside the file are dropped. A warning comment you rely on (for example "do not rename this job, the ruleset matches it") is lost, so keep that note somewhere else.
- **`.mise.toml`** is new and owned: the lock settings, the runner pin, the shared tools, `HK_MISE` and the hooks. **`mise.toml`** is seeded once and then yours; an existing one is kept as it is (`seed-kept`).
- **`hk.pkl`** is the one file with a one-off migration (below).
- **`.gitignore`**, **`dist-workspace.toml`** and **`dependabot.yml`** change in the ways the plan decided (decisions 74, 85, 86 and 87).
- **`sync-labels.sh`** becomes executable (a mode change only).
- **New files:** `.github/hk.shared.pkl`, `.mise.toml`, `ci-scaffold-check.yml` and, with `binary`, `release-dist-check.yml`.

## One-off: `hk.pkl`

Your repository has an `hk.pkl` with the pre-commit and pre-push steps written out. The package's seed imports the same steps from `.github/hk.shared.pkl`, which the runner owns. A seed is never written over an existing file, so until you migrate it the shared steps never run. `migrate` says so on a `warning` line, and `check`, `render` and `doctor` keep warning while `hk.pkl` has no `import "hk.shared.pkl"` line:

```text
hk.pkl is the repository's own and does not import .github/hk.shared.pkl, so the scaffold's hook steps in .github/hk.shared.pkl never run. Fix: adopt them with the one-off steps in docs/adopting.md#one-off-hkpkl, which keep your own steps, or leave the hk Builtin out with `without { "hk" }` in the options of the scaffold config
```

There are two ways out. To keep only your own steps, add `without { "hk" }` to the options of the scaffold config and render: `.github/hk.shared.pkl` is no longer rendered and the warning stops (see [Leaving builtins out](#leaving-builtins-out-optionswithout) for what else leaving `hk` out removes and keeps). To adopt the shared steps and keep your own, migrate `hk.pkl` once, from the repository root:

1. Copy the repository to a scratch folder, delete `hk.pkl` in the copy, and run `mise x -- pantheon-scaffold render` there. The render writes the seeded `hk.pkl`, because the file is absent. Open it; your own `hk.pkl` is untouched.
2. Compare its `hooks` block with yours. They are the same except that the inline steps are `shared.preCommit()` and `shared.prePush()`.
3. Move any step of your own into the hook that needs it. A module can define `hooks` only once.
4. Copy the seeded `hk.pkl` over yours, add those steps, delete the inline `local preCommit` and `local prePush`, and run `mise x -- hk check --all`. Success is exit 0 with no finding, and your next commit runs the same steps as before.

Details: [tooling-layer.md](tooling-layer.md).

## One-off: Markdown findings

`rumdl` reports Markdown findings in all four existing repositories today, with or without the package. Fix or exempt yours before you enforce `hk check --all` in CI. The render does not change them, with one exception: from 0.1.9 the `.rumdl.toml` it renders exempts the pull request template from MD041, a rule that file always failed.

## Adopt on a clean branch

Work on a branch cut from an up-to-date main, with nothing uncommitted. The runner refuses to delete any file unless the tracked tree is clean, is not a sparse or partial checkout, and the file is tracked by git. After `upgrade`, commit the changed pins before you render again if the new package drops a file.

## Publishing the Markdown as a site

`astroSite = new {}` in the options builds a website, with a menu and search, from the Markdown the repository already has. It is off by default. [site.md](site.md) has the steps:

- [switch it on](site.md#switch-it-on) and look at the site on your machine;
- [publish it](site.md#publish-it), which needs someone with admin rights once;
- [move from a site the repository already has](site.md#a-repository-that-already-has-a-site), which keeps the old one until the new one is right.

## Keeping a repository in step

| Command | What it does | Exit |
|---|---|---|
| `check` | renders in memory, compares with the files on disk, writes nothing | 0 match, 4 drift |
| `render` | writes what changed, refuses a hand edit | 3 refused |
| `upgrade VERSION` | moves the pins, installs and locks the new runner, renders | see below |
| `detach` | ends management, keeps every file | 0 |
| `settings check`, `settings apply` | compares the repository's [GitHub security settings](#the-github-security-settings) with the ones the config asks for, or turns on what is missing | 0 match, 4 not on, 1 cannot tell |
| `site prepare` | writes the pages of a [documentation site](site.md) from the Markdown, or lists what is wrong with them | 0 written, 1 a problem |

`ci-scaffold-check.yml` runs `check` on every pull request, so drift shows up in CI. A repository that never runs it, or edits the workflow, is not checked.

### The GitHub security settings

Four protections are settings of the repository on GitHub, not files, so `render` cannot write them. The config says which ones the repository asks for (`options.securitySettings`, all four unless you change it), and `settings` compares them with GitHub and can turn on what is missing.

| Setting | What it does once it is on | Where GitHub has it |
|---|---|---|
| `privateVulnerabilityReporting` | anyone can report a vulnerability to you in private, which is what the rendered `SECURITY.md` asks them to do | public repositories |
| `secretScanning` | GitHub looks for secrets, such as access tokens, in the files and the history, and opens an alert for each one | public repositories; a private one needs GitHub Secret Protection, a paid feature |
| `secretScanningPushProtection` | GitHub refuses a push that contains a secret it recognises. It needs `secretScanning` | the same as `secretScanning` |
| `dependabotAlerts` | GitHub opens an alert for each dependency with a known vulnerability. Renovate, where it may read the alerts, opens a pull request for each one at once: it does not wait for its `schedule` or count its hourly limit ([Renovate's documentation](https://docs.renovatebot.com/configuration-options/#vulnerabilityalerts)) | every repository |

**Who can run it.** A person with the Admin role on the repository, on their own machine. Without that role GitHub hides three of the four settings, and the command says "cannot tell". If you do not have the role, ask the owner of the repository to run it.

**Before you start** you need the GitHub CLI, `gh` ([cli.github.com](https://cli.github.com)), signed in to your own account: run `gh auth status`, and `gh auth login` if it says you are not signed in. If `GH_TOKEN` or `GITHUB_TOKEN` is set in your terminal, `gh` uses that token in place of your sign-in; a fine-grained token then needs the repository permission "Administration": read to compare, read and write to apply.

1. In a terminal, go to the root of the repository's checkout. Its `origin` remote must be the repository on github.com: `git remote get-url origin` prints it. In a fork, `origin` is the fork, so the fork is what is compared.

2. Compare. This changes nothing:

   ```sh
   mise x -- pantheon-scaffold settings check
   ```

   The first line names the repository. Then there is one line for each setting. If the last line starts with `settings ok`, you are done.

3. List what would be turned on, and its effect. This changes nothing either:

   ```sh
   mise x -- pantheon-scaffold settings apply
   ```

4. Turn it on:

   ```sh
   mise x -- pantheon-scaffold settings apply --write
   ```

   Success is a last line that starts with `settings ok`. Running it again changes nothing.

| The line says | It means | What to do |
|---|---|---|
| `on` | the setting is on | nothing |
| `off` | it is off, and the config asks for it | `settings apply --write` |
| `not asked` | the config sets it to `false`: it is not compared, and never turned off | nothing |
| `not offered` | GitHub does not have it for this repository: private reporting on a private repository, or secret scanning without GitHub Secret Protection | get the feature, or set the options the line names to `false` in `.scaffold/config.pkl` |
| `cannot tell` | GitHub did not say, and its answer follows. Usually you do not have the Admin role, or a token is used in place of your sign-in | run it as an administrator, without `GH_TOKEN` and `GITHUB_TOKEN` |
| `refused`, after `--write` | GitHub did not accept the change, and its answer follows. The other settings still went ahead | an organisation policy can decide a setting: ask an owner of the organisation |
| `accepted`, after `--write` | GitHub makes the change a little later | run `settings check` in a minute |

`check` exits 0 when every wanted setting is on, 4 when one is off or not offered, and 1 when one cannot be told, which is never reported as a match. `apply` without `--write` exits 0, or 1 when a setting cannot be told; with `--write` it exits as `check` does, and 1 when GitHub refused a change. An archived repository is not changed.

**No workflow does this for you.** Nothing notices a setting that somebody turns off later, so run `settings check` again when you want to know. The command refuses to run in a GitHub Actions job (exit 3) unless it is a private repository's own job, because anyone can read the log of a public one and would see which protection is missing ([ADR-0096](adr/0096-compare-and-turn-on-security-settings-with-the-persons-own-gh-sign-in.md)).

### Locking the actions

With `options.actionsLock = true`, the `Verify actions.lock` job fails until the repository has a `.github/workflows/actions.lock` that
matches its workflows. The lock is a file of yours that [`gh actions-lock`](https://github.com/github/gh-actions-lock) writes; the scaffold
does not render it. Create it once, on the branch that turns the option on.

You need the GitHub CLI (`gh`), signed in to github.com with `gh auth login`, and a clone of the repository with `origin` on github.com.

1. Install the extension: `gh extension install github/gh-actions-lock`. It prints `Installed extension github/gh-actions-lock`.
   If it is already installed, `gh extension upgrade actions-lock` moves it to the latest release.
2. Render first, so the workflows on disk are the ones the lock describes: `pantheon-scaffold render`.
3. From the root of the clone, type `gh actions-lock --no-narrow`. It ends by listing the actions it pinned and writes
   `.github/workflows/actions.lock`. Always pass `--no-narrow`: without it the command rewrites every rendered `uses:` line from a
   commit to a tag, and `pantheon-scaffold check` then fails with exit 4 on every workflow. If that happened, run
   `pantheon-scaffold render --force` to put the lines back, then repeat this step.
4. Check the result: `gh actions-lock --verify` prints no error and exits 0, and `pantheon-scaffold check` exits 0.
5. Commit the lock with the workflows: `git add .github/workflows/` and commit.

After that, `repo-upgrade-scaffold.yml` regenerates the lock in each upgrade pull request. A render you run by hand, or any `uses:` line you
change in a workflow of your own, needs step 3 again before you push; the `Verify actions.lock` job says `Not pinned` when you forget.
When it reports `Pinned commit not in upstream history` instead, an action's tag moved upstream: read the
[troubleshooting page](https://github.com/github/gh-actions-lock/blob/main/docs/troubleshooting.md#unreachable-pin) before you accept the
new commit, and never pass `--accept-moved` in automation. To stop locking, set `actionsLock = false`, render, and delete
`.github/workflows/actions.lock`.

## Upgrading

Run these from the repository root. `NEWVERSION` is a release from "Choosing a version".

```sh
mise x -- pantheon-scaffold upgrade NEWVERSION --dry-run   # verifies and prints the file plan, changes nothing
mise x -- pantheon-scaffold upgrade NEWVERSION
```

It verifies the new release's attestation first, then rewrites the `amends` line, **every import of the package**, and the runner pin in one step, runs `mise install` and `mise lock`, renders with the new runner, and runs `mise lock` again if the render changed `.mise.toml`. Success is the second command exiting 0, with the pins, the lock file and the rendered files updated; run `mise x -- pantheon-scaffold check` and expect exit 0, then commit. If `mise` fails before the render, everything is put back. If the final render is refused, the pins stay updated: fix what it reports and run `render` again.

**PR-Agent no longer reports an `expect` that names an invariant ([#1193](https://github.com/pantheon-org/pantheon-scaffold/issues/1193)).** This reaches a Rust repository with the `pr-agent` Builtin. Up to this release its review instructions asked for every `expect` in non-test code, including one the Rust rules allow. `upgrade` rewrites `.pr_agent.toml`; `check` fails on the old file until then. There is nothing else to do.

**`.mise.toml` pins `hk` instead of following `latest` ([#1188](https://github.com/pantheon-org/pantheon-scaffold/issues/1188)).** This reaches a repository with the `hk` Builtin. hk 2.20.0 is signed from hk's `main` branch and not from a tag, so mise refuses it, and up to this release `mise lock` and a first `mise install` failed with `expected an identity starting with ".../release.yml@refs/tags/"`. The pin is `2.19.0`. A `mise install --locked` with a committed `mise.lock` that already names hk is not affected.

`upgrade` runs `mise lock` before it renders, so on the release you have now it fails the same way. Run it with hk left out of that step, which keeps the hk entry of your lock:

```sh
MISE_DISABLE_TOOLS=hk mise x -- pantheon-scaffold upgrade NEWVERSION
mise lock hk
```

Commit `mise.lock` with the other files. Success is `mise install --include-lazy` installing `hk@2.19.0`. Until you upgrade, put `MISE_DISABLE_TOOLS=hk` in front of any `mise lock` or `mise install` that fails with the message above.

**A page of the documentation site keeps the text under its title ([#1151](https://github.com/pantheon-org/pantheon-scaffold/issues/1151)).** This reaches a repository with `options.astroSite`. In 0.13.6 a page with a `---` line straight after its title was published without the text up to the next `---`, and nothing failed. `site prepare` now writes that line in a form Astro does not take for front matter. You change nothing: the text is back at the first build after `upgrade`.

**The `biome` and `markdownlint` hook steps leave the scaffold's files alone ([#886](https://github.com/pantheon-org/pantheon-scaffold/issues/886)).** This reaches a repository with `options.biome` or `options.markdownlint` on. Up to 0.13.6 the pre-commit hook could reformat a rendered file, such as `.claude/settings.json`, and `check` then exited 4. The steps in `.github/hk.shared.pkl` now exclude every owned file and `.scaffold/manifest.json`; your own files, seeded ones included, are still formatted. `upgrade` re-renders the steps. If a commit already holds a reformatted owned file, the render refuses to write over it: run `mise x -- pantheon-scaffold render --force`, which restores every owned file and drops hand edits to them, then commit. A `biome check --write` or `markdownlint-cli2 --fix` that you run yourself is not covered: leave the rendered files out in your own `biome.json` or markdownlint configuration.

**Renovate offers `rust-version` updates again where you have a custom manager for them ([#980](https://github.com/pantheon-org/pantheon-scaffold/issues/980)).** This reaches a Rust repository on Renovate. Up to 0.13.6 the rule that keeps Renovate off the Rust toolchain also turned off a custom manager of your own whose dependency is named `rust`, such as one that raises `rust-version` in `Cargo.toml`. The rule now covers Renovate's built-in managers only. `upgrade` re-renders `.github/renovate.json5`, and `check` exits 4 until the repository commits it. If a custom manager of your own reads the toolchain version (for example in a workflow), Renovate now offers that update too: remove the manager, or turn it off with a Preset, because the toolchain moves by hand.

**The title check no longer cancels a run on a bot's pull request ([#1155](https://github.com/pantheon-org/pantheon-scaffold/issues/1155)).** This reaches every repository that renders the `conventional-commits` Builtin, which is on by default. release-please pushes its branch and edits the description at once, which starts two runs of `Conventional Commit Title`. Up to 0.13.6 one of them was cancelled, and when GitHub counted the cancelled one, a release pull request with a valid title stayed blocked. `cancel-in-progress` in `pr-conventional-commits.yml` is now false for a pull request a bot opened and true for a person's, as before. `upgrade` re-renders the file, and `check` exits 4 until it has. If a cancelled run blocks a release pull request before you upgrade, re-run that run.

**`upgrade` now moves `options.runnerVersion` too ([#1093](https://github.com/pantheon-org/pantheon-scaffold/issues/1093)).** This reaches a repository whose config sets that option. Up to 0.13.6 `upgrade` left it alone, so the render put the old runner back in `.mise.toml`. It is now rewritten to the new version with the other pins. An expression, such as `read("env:RUNNER")`, cannot be rewritten, so `upgrade` stops with exit 1 before it changes anything and names the line. The fix is to remove the line: the runner then has the version of the package. The `upgrade` command that runs is the one your repository pins before the move, so remove the line yourself before the upgrade to the release that carries this fix.

**`upgrade` now locks the tools that the new release adds ([#1094](https://github.com/pantheon-org/pantheon-scaffold/issues/1094)).** Up to 0.13.5 `upgrade` ran `mise lock` before the render only, so a tool the new release added to `.mise.toml` was missing from `mise.lock` and `mise install --locked` failed. The `upgrade` command that runs is the one your repository pins before the move, so the upgrade to the release that carries this fix still has the fault: if `mise install --locked` fails there, run `mise lock` and commit `mise.lock`.

**Scripts give the same verdict on a large change ([#933](https://github.com/pantheon-org/pantheon-scaffold/issues/933)).** This reaches every repository that renders `changed-paths.sh` and nine other scripts. Before, when a change listed more file names than a pipe holds (about 64 KB), `changed-paths.sh` could report `rust=false` for a change that touches Rust, and the jobs gated on it were skipped. Nothing to do: `upgrade` replaces the scripts. A very large pull request may now run jobs it used to skip.

**Mitts moves from 0.6.3 to 0.6.15 ([#830](https://github.com/pantheon-org/pantheon-scaffold/issues/830)).** This reaches a repository with `mittsHook = true` or `mittsCi = true`. On some Macs 0.6.3 held an incremental test build for minutes. `upgrade` moves the pin in `.mise.toml`, but it refreshes `mise.lock` before that render, so the lock still names 0.6.3. After `upgrade`, run `mise lock "github:alex09x/mitts"` and commit `mise.lock` with the other files, or the `mittsCi` job fails at `mise install --locked`. Then run `mise install --include-lazy` on each machine that pushes. The first build on each machine, and in CI, compiles every dependency again, because 0.6.15 does not reuse what a version before 0.6.11 stored. Success is a push that prints `mitts-or-cargo: building with Mitts` with `0.6.15` in the path.

**`check` warns while `localFiles` is not set, and `upgrade` lists the Builtins you do not use ([#1111](https://github.com/pantheon-org/pantheon-scaffold/issues/1111), [ADR-0102](adr/0102-ask-for-a-reason-for-local-files-at-adoption-and-warn-where-the-option-is-unset.md)).** This reaches every repository that has not set the option. `check` still passes, but it prints a warning that names your own workflows, scripts and actions, and `check --strict` exits 4. To clear it:

1. Add `localFiles {}` to the `options` of the scaffold config and run `mise x -- pantheon-scaffold check`. It exits 4 and names each file.
2. For each file, look for a Builtin that does the same with `mise x -- pantheon-scaffold builtins`. If there is one, switch it on and delete your file. If not, add the file to `localFiles` with the reason, as in [Local files](#local-files).

Success is `mise x -- pantheon-scaffold check --strict` with exit 0. `upgrade`, and the pull request of the upgrade workflow, now end with the Builtins that are off, the new ones marked. An upgrade runs in the runner you had before, so you see that list from the next upgrade on; run `pantheon-scaffold builtins` once for this one. A repository adopted with `init` or `migrate` from this release on has `localFiles {}` from the start, so its first `check` fails until each file of its own has a reason.

**The "New issue" page links to a form that proposes a Builtin ([#1107](https://github.com/pantheon-org/pantheon-scaffold/issues/1107)).** This reaches every repository that renders the issue forms. `.github/ISSUE_TEMPLATE/config.yml` gains a contact link, **Propose a Builtin for pantheon-scaffold**, which opens a form in the pantheon-scaffold repository. `upgrade` re-renders the file, and `check` exits 4 until the repository commits it. GitHub reads the file from the default branch, so the link appears once the upgrade is merged. A Preset that replaces the whole content of `config.yml` keeps the link out; one that replaces only the `blank_issues_enabled` line still works. When to use the form: [presets.md](presets.md#preset-builtin-or-a-file-of-your-own).

**`check` also reports a workflow of your own that runs the tool of a Builtin you have switched off ([#1104](https://github.com/pantheon-org/pantheon-scaffold/issues/1104)).** Up to 0.13.5 the duplicate check read only the Builtins a repository renders, so a job that ran ShellCheck, CodeQL or markdownlint-cli2 by hand was not mentioned. Now `migrate` and `check` print a line for it, and `check --strict` exits 4 on it. For each line, do one of these:

- **Use the Builtin:** set the option the line names, or remove the name from `without`, run `pantheon-scaffold render`, then do what the line says about your job.
- **Move from markdownlint to `rumdl`,** the scaffold's default: run `rumdl check .` in the job instead, fix what it reports and remove the markdownlint configuration. To stay on markdownlint and have the scaffold pin it, set `markdownlint = true`.
- **Keep your workflow as it is:** add its path to `duplicateIgnore` in the options of the scaffold config.

Success is `pantheon-scaffold check --strict` with no line about the workflow. A job that runs `rumdl`, `actionlint`, `biome` or `markdownlint` beside the same Builtin is no longer reported, because those Builtins run in the git hooks and have no CI job: you can remove a `duplicateIgnore` entry you added for one. The new contract needs the runner of the same release, which `upgrade` moves with the package. See [migrate.md](migrate.md#a-workflow-that-duplicates-a-builtin).

**With the `agent-policy` Builtin, a config at `.scaffold.pkl` is now flagged ([#959](https://github.com/pantheon-org/pantheon-scaffold/issues/959)).** This reaches a repository with `agentPolicy = true` whose config is `.scaffold.pkl`. `.scaffold/agent-policy.conf` is yours and `upgrade` leaves it as it is, so until you edit it a pull request can change the config without the `Agent Policy` check holding it. `check`, `render` and `doctor` warn, and `check --strict` fails. Add the line `path .scaffold.pkl` to `.scaffold/agent-policy.conf`, commit it and merge: the gate reads the policy from your default branch, so it applies from the next pull request. The one that adds the line is itself held, because the policy flags `.scaffold/*`; approve it with the `agent-policy-approved` label. Success is `mise x -- pantheon-scaffold check` with no such warning.

**A `Scaffold check` that passes with warnings now says so on the pull request ([#1105](https://github.com/pantheon-org/pantheon-scaffold/issues/1105)).** Up to 0.13.5 a warning of `check`, such as a workflow of your own that duplicates a Builtin, was only in the log of a green job. Now the notice in the pull request's description lists `Scaffold check` as a job that needs a look, and the job summary holds the warnings. With `checksSummary = false` the job posts them as a comment. The job still passes, so nothing new blocks a merge. `upgrade` re-renders the workflow and its scripts, and `check` exits 4 until the repository commits them. To clear a warning, do what it says. A Preset that replaces the command of the step `Check that the scaffold files match the render` has to keep its `tee "$RUNNER_TEMP/scaffold-check.log"`, because the report reads that file.

**In a repository with a binary, Renovate no longer edits the runners of `release.yml` ([#1076](https://github.com/pantheon-org/pantheon-scaffold/issues/1076)).** This reaches a repository on Renovate with `binary = true`. Up to 0.13.2 Renovate offered to move the runners of the generated `release.yml` (for example `ubuntu-22.04` to `ubuntu-26.04`), an edit `dist generate` does not make. `upgrade` re-renders `.github/renovate.json5`, and `check` exits 4 until the repository commits it. Close any open Renovate pull request that edits those runners. The runners come from `[dist.github-custom-runners]` in `dist-workspace.toml`, which the package renders, so they move when a release of the package moves them. To move them yourself, amend that file with a Preset, run `render`, then `dist generate`.

**In a repository with a binary, a release no longer blocks the next one ([#1069](https://github.com/pantheon-org/pantheon-scaffold/issues/1069)).** This reaches a repository with `binary = true` and the `cargo-dist` release shape. Up to 0.13.2 the merged release pull request kept the label `autorelease: pending`, and release-please opens no new release pull request while a merged one carries it: its run log says `There are untagged, merged release PRs outstanding - aborting`, and the run is still green. `tag-release.sh` now moves the label to `autorelease: tagged` once the version has its tag. `upgrade` re-renders the script, and `check` exits 4 until you commit it; there is nothing to edit.

- **Your releases have already stopped:** merging the upgrade into `main` moves the label, and the next release pull request opens on the run after that one, if there is something to release. If you do not want to wait for another push, start the workflow by hand: on the repository's page, **Actions**, **Release: Pull request** in the list on the left, **Run workflow**.
- **You have a workflow of your own that moves the label:** delete it in the same pull request as the upgrade. Left in, it does the same job at the same moment, and the run that comes second can fail.
- **The run fails with `Could not move release pull request #N`:** GitHub refused the change of label. Run the job again; if it fails again, check that the App may write pull requests, or change the label by hand on the pull request.

**The first `Sync Labels` run deletes labels, and the deletion cannot be undone ([ADR-0028](adr/0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md), [#1034](https://github.com/pantheon-org/pantheon-scaffold/issues/1034)).** A repository that upgrades from a release without `.github/labels.retired.txt` gets that file, and the first `Sync Labels` run on `main` deletes every label it lists: `bug`, `enhancement`, `documentation`, `question`, `priority: now`, `priority: next`, `priority: later`, `effort: small`, `effort: half-day` and `effort: days`. GitHub removes a deleted label from every issue and pull request that carried it, and creating a label with the same name later does not put it back. The kind, priority and effort now live in the issue type and the Priority and Effort issue fields.

To keep some of them, add a Preset **in the same pull request as the upgrade**, before that run. This one keeps `bug` and `enhancement`. Save it as `.scaffold/presets/keep-labels.pkl`, where `PKG` is the address your config amends, without `#/Config.pkl`:

```pkl
import "PKG#/GenFiles.pkl"
import "PKG#/Presets.pkl"

function apply(files: Mapping<String, GenFiles.GenFile>): Mapping<String, GenFiles.GenFile> =
  Presets.amendFile(files, ".github/labels.retired.txt", (f) -> (f) {
    content = f.content.replaceFirst("\nbug\n", "\n").replaceFirst("\nenhancement\n", "\n")
  })
```

Then in `.scaffold/config.pkl` import it, list it in `presets { }` and pass your files through it ([presets.md](presets.md) has a worked example):

```pkl
import "presets/keep-labels.pkl" as keepLabels

presets { "presets/keep-labels.pkl" }

local allFiles = new Mapping {
  ...Builtins.standardFiles(options)
  ...Builtins.baseFiles(options)
  ...Builtins.toolingFiles(options)
  ...Builtins.miseFiles(options)
  ...Builtins.hkFiles(options)
}

files = keepLabels.apply(allFiles)
```

Render, and check that `.github/labels.retired.txt` no longer lists the labels you keep. If your labels are already gone, a re-run cannot restore which issues carried them.

**A repository on pr-agent where CodeRabbit still comments gets an issue that says how to stop it ([#1134](https://github.com/pantheon-org/pantheon-scaffold/issues/1134)).** This reaches a repository that renders the `pr-agent` Builtin and has a provider key set. Moving to pr-agent removes `.coderabbit.yaml`, but not the access of the CodeRabbit GitHub App, which only an owner of the account or organisation can remove. The workflow now files one `Task` with [the steps and GitHub's documentation](feature-toggles.md#removing-the-coderabbit-apps-access), and the `needs-human` label where the repository has it. Close it as not planned to keep both bots. Priority and Effort are set when the repository variables `PRIORITY_FIELD_ID` and `EFFORT_FIELD_ID` hold the ids of your organisation's fields. `upgrade` re-renders `pr-agent.yml`, adds `.github/scripts/coderabbit-access-issue.sh` and, in a repository without the `cargo-deny` Builtin, `.github/scripts/set-issue-fields.sh`. `check` exits 4 until you commit them; there is nothing to edit. To stop the comments before the issue arrives, follow the steps now.

**A slow model no longer turns the PR Agent check red ([#1099](https://github.com/pantheon-org/pantheon-scaffold/issues/1099)).** This reaches a repository that renders the `pr-agent` Builtin. Before, the job stopped after 10 minutes, and two models that timed out used 8 of them, so the job could be cancelled while a fallback wrote the review. Now a model that times out is not tried a second time, and the job limit follows the length of `prAgentProviders`: 45 minutes for the default five models, 13 for one. The limit is a ceiling, so a normal review takes no longer than before. `upgrade` re-renders `pr-agent.yml`, and `check` exits 4 until you commit it; there is nothing to edit.

**A comment no longer cancels a running pr-agent review ([#955](https://github.com/pantheon-org/pantheon-scaffold/issues/955)).** This reaches a repository that renders the `pr-agent` Builtin. Up to 0.13.2 any new comment on a pull request, a bot's included, cancelled the review that was running, and the pull request got no review. Now only a newer review request replaces it: a pull request being opened, reopened or marked ready, or a team member's comment that starts with `/review`. Every other comment runs beside the review, so `/describe`, `/ask` and `/improve` no longer cancel it either. `upgrade` re-renders `pr-agent.yml`, and `check` exits 4 until you commit it; there is nothing to edit.

**A pr-agent run that made no review now says so ([#962](https://github.com/pantheon-org/pantheon-scaffold/issues/962)).** This reaches a repository that renders the `pr-agent` Builtin. The `PR Agent` job is green when every model failed, because the review is advisory. When the review step failed and posted no review, the run now ends with a `::warning::` and a job summary line that say no review was made. The job still never fails, no permission or option changes, and a comment that asks for no review, such as `/release`, raises no warning. `upgrade` re-renders `pr-agent.yml` and `.github/scripts/pr-agent-served-by.sh`; commit them. `check` exits 4 until you do.

**The release auto-merge now checks `main` in a repository without a `ci.yml` ([#1062](https://github.com/pantheon-org/pantheon-scaffold/issues/1062)).** `release-automerge.sh` read only `ci.yml`, which the package does not render, so most repositories merged a release while `main` was red. It now also reads `ci-testing.yml`, `ci-rust.yml`, `ci-inline-scripts.yml`, `ci-mise.yml` and `ci-bdd.yml`, whichever are on `main`, and refuses the merge unless each latest run is green. If your `main` is red, the Monday merge and `/release` stop until you fix it; the run summary names the workflow and links the run. After a rebase it also waits for the checks of the new commit instead of reporting a failed check ([#1061](https://github.com/pantheon-org/pantheon-scaffold/issues/1061)). `upgrade` re-renders the script and the workflow, and `check` exits 4 until you commit them; there is nothing to edit.

**The cargo-deny advisory issue is moved to your first planned status ([#866](https://github.com/pantheon-org/pantheon-scaffold/issues/866)).** This reaches a repository that renders the `cargo-deny` Builtin. A new `cargo-deny: new security advisories` issue now leaves the backlog for the first status in the `planned` category (`Todo` by default), so a backlog page with `backlogGate = "status"` ranks it at once. Issues already open are not moved. `upgrade` re-renders `cargo-deny-report.sh` and `set-issue-fields.sh`, and `check` exits 4 until they are committed; there is nothing to edit. A Status the token cannot read or set is a warning in the run, and the issue is still filed.

**The agnix and ctxharness jobs file their issues with an issue type, not a retired label ([#1034](https://github.com/pantheon-org/pantheon-scaffold/issues/1034)).** Up to 0.13.0 they asked for the labels `bug` and `enhancement`, which `Sync Labels` deletes. They now set the type `Bug`, or `Task` for an agnix warning; an account that does not define the type gets the issue without one and a notice in the run log. `upgrade` re-renders the two scripts, `scan-analysis.yml` (or `scan-aislop.yml` and `ci-agent-docs.yml`) and the agnix action, and `check` exits 4 until they are committed. A Preset that sets `ISSUE_LABEL` or `WARNING_ISSUE_LABEL` still gets its label.

**The config now says which GitHub security settings the repository asks for ([ADR-0096](adr/0096-compare-and-turn-on-security-settings-with-the-persons-own-gh-sign-in.md), [#1000](https://github.com/pantheon-org/pantheon-scaffold/issues/1000)).** Private vulnerability reporting, secret scanning, push protection and Dependabot alerts are asked for unless you say otherwise. `upgrade` changes no file and no setting for this, and the render it runs names the command. When it suits you, an administrator runs `mise x -- pantheon-scaffold settings check`, then `settings apply --write` if something is off: see [the GitHub security settings](#the-github-security-settings). To leave one out, set it to `false`, for example `securitySettings { dependabotAlerts = false }` in `options`. An older package does not know the option, so take `securitySettings` out of your config before you roll back.

**A Rust library's `SECURITY.md` no longer names another repository's crates ([ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md), [#997](https://github.com/pantheon-org/pantheon-scaffold/issues/997)).** Up to 0.12 a repository with `ecosystem = "rust"` and `binary = false` was given the text of `pantheon-agentic-harness-dev-kit`, whose scope is the crates `pahdk-core` and `pahdk-install`. The text is now true of any repository.

- **You never edited the file:** `upgrade` replaces it, and lists it as `update    SECURITY.md`. Commit it. `upgrade NEWVERSION --dry-run` shows it first.
- **You edited it, or it has CRLF line endings:** it is kept. If it still names the crates, `check` and `render` print a warning with the line numbers, and fail under `--strict` (exit 4 and exit 3). Correct those lines, or commit your changes, delete the file and run `mise x -- pantheon-scaffold render` to get the current text.
- **Your repository has the crates:** nothing changes and nothing is printed.
- **You leave the `security` Builtin out with `options.without`:** nothing is printed. Read the "Scope" section of your `SECURITY.md` yourself.

**You can pause, resume or force a release from the release pull request (#986).** `upgrade` adds `release-command.yml`, `release-hold.yml` and `.github/scripts/release-command.sh`, and a `release-paused` line in `.github/labels.txt`; `check` exits 4 until they are committed. Commenting `/pause` on the release pull request holds it, `/resume` lifts the hold and `/release` releases it at once, with the same checks as the Monday merge ([release-process.md](release-process.md)). Only a person with write access whom GitHub reports as owner, member or collaborator is obeyed. A release nobody pauses is merged as before. **One step is yours:** to block the merge button of a paused release, add `Release hold` to the required status checks of `main`. Start on the repository's page, with the Admin role: **Settings**, **Rules**, **Rulesets**, the ruleset that targets `main`, **Require status checks to pass**, **Add checks**, type `Release hold`, pick it, **Save changes**. If `Release hold` is not offered, open a pull request first so the check runs once. A repository with no ruleset can skip this: the automation still honours the hold. With `rulesets = true`, add the check to your ruleset file too, or the rulesets run warns that no file requires it. An open pull request without the check waits for it until its branch is updated from `main`.

**The aislop gate and the ctxharness report install with mise from one locked config, and ctxharness writes from a second job ([ADR-0093](adr/0093-install-the-ci-tools-from-one-mise-config.md), [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949), [#964](https://github.com/pantheon-org/pantheon-scaffold/issues/964), security).** It replaces the `scanaislop/aislop` action and `npx ctxharness`, which resolved their dependencies at run time. `upgrade` re-renders `scan-analysis.yml` (or `scan-aislop.yml` and `ci-agent-docs.yml`), `.github/scripts/ctxharness-report.sh`, `.github/plumber.yaml`, `upgrade-scaffold.yml` and your Renovate config, and adds `.scaffold/mise/mise.toml`, `mise.lock` and the graphs under `.scaffold/mise/.mise/locks/`.

- Commit all the new files. If a `.gitignore` rule of yours ignores `mise.lock` or `.mise/`, add them with `git add --force`, or the job fails at `mise install`.
- The jobs use `jdx/mise-action` and download Node from nodejs.org. They work whether or not you use the `mise` Builtin, and do not touch your own mise config; if your organisation restricts actions, allow `jdx/mise-action`.
- Do not edit these files or merge a Dependabot security pull request against them: that is drift, and `check` exits 4. They move with the package.
- A new job, `ctxharness-report` (`ctxharness report`), files the ctxharness issues and posts its comment. A Preset that changes those steps on the `ctxharness` job must name the new job.
- A Preset that sets `uses` or `with` on the `aislop ci` step, or changes the `setup-node` step of either job, no longer fits; change it or remove it.
- A workflow of your own that uses `scanaislop/aislop` is still reported as a duplicate, and the rendered `.github/plumber.yaml` no longer trusts that action.
- The report script no longer downloads ctxharness. Run by hand, it uses `CTXHARNESS_BIN`, or the `ctxharness` on your `PATH`.
- The upgrade job installs the mise version the other jobs use, not the latest.

**The workflow files and their names are grouped by purpose ([ADR-0084](adr/0084-group-the-workflow-files-and-names-by-purpose.md), [#391](https://github.com/pantheon-org/pantheon-scaffold/issues/391), [#392](https://github.com/pantheon-org/pantheon-scaffold/issues/392), breaking).** A file name starts with its group (`ci-`, `pr-`, `release-`, `scan-`, `repo-`) and the `name:` in the Actions sidebar starts with the same group (`CI: Rust`). `upgrade` moves the workflow files with `git mv` and re-renders them; commit the move. Job names, which required status checks use, do not change, and neither does `release.yml` or any key in your config or Presets.

By hand, where you have them:

- **If your ruleset requires the `Agent Policy` check,** switch that requirement off before you merge the upgrade's pull request and back on afterwards. The gate listens for its trigger from the default branch, which still knows the old name, so that one pull request never gets the status. On GitHub, open the repository's **Settings**, then **Rules**, **Rulesets** and the ruleset for your default branch; under **Require status checks to pass**, remove `Agent Policy` and save. Merge, then add `Agent Policy` back the same way. Editing rulesets needs admin rights on the repository. Until you add it back, a pull request can merge without the policy check.

A `workflow_run` trigger of your own lists workflows by `name:`. Change each old name to the new one, or it never runs again. `check` exits 4 and names the file, `render --strict` refuses, and `doctor` lists it.
- Badges, scripts, `.github/zizmor.yml` and `.github/actionlint.yaml` entries use the new file names. Regenerate `.github/workflows/actions.lock` if you have one.
- A file of your own, or a Preset's file, written at an old path such as `.github/workflows/rust-ci.yml` still replaces that workflow; it is rendered at the new path.

**Code scanning keeps the old configuration of a workflow that uploads SARIF.** A code scanning configuration is tied to the workflow file, so after `plumber.yml`, `analysis.yml`, `codeql.yml` or `scorecard.yml` is renamed, every later pull request shows a neutral "configuration not found" check until the old one is deleted on `main`. The same happens to a repository whose `plumber.yml` became part of `analysis.yml` with the merged layout of 0.10.0. Once the new workflow has run on `main`, delete the old configuration: on the repository's **Security** tab open **Code scanning**, open an alert the old file reported, and under **Affected branches** open `main` and delete the configuration. With no alert to open, list its analyses and delete them by id (this cannot be undone; re-running a workflow makes new ones):

```sh
gh api "repos/OWNER/REPO/code-scanning/analyses?ref=refs/heads/main&per_page=100" \
  --jq '.[] | select(.analysis_key | startswith(".github/workflows/plumber.yml:")) | .id'
gh api -X DELETE "repos/OWNER/REPO/code-scanning/analyses/ID?confirm_delete=true"
```

The delete answers with `next_analysis_url` while older analyses of the same configuration are left; repeat with that id until it is empty. A 403 means your token lacks `security_events`.

The old and new file names and workflow names:

| File before | File now | Name before | Name now |
| --- | --- | --- | --- |
| `actions-lock.yml` | `ci-actions-lock.yml` | Actions lock | CI: Actions lock |
| `agent-docs.yml` | `ci-agent-docs.yml` | Agent docs | CI: Agent docs |
| `agent-policy.yml` | `pr-agent-policy.yml` | Agent Policy | PR: Agent policy |
| `agent-policy-trigger.yml` | `pr-agent-policy-trigger.yml` | Agent Policy trigger | PR: Agent policy trigger |
| `agnix.yml` | `scan-agnix.yml` | agnix | Scan: agnix |
| `aislop.yml` | `scan-aislop.yml` | aislop | Scan: aislop |
| `analysis.yml` | `scan-analysis.yml` | analysis | Scan: Analysis |
| `audit-skill.yml` | `ci-audit-skill.yml` | Audit skill | CI: Audit skill |
| `backlog-issue.yml` | `repo-backlog-issue.yml` | Backlog issue | Repo: Backlog issue |
| `bdd.yml` | `ci-bdd.yml` | bdd | CI: BDD |
| `cargo-deny.yml` | `scan-cargo-deny.yml` | Cargo Deny | Scan: cargo-deny |
| `checks-summary.yml` | `pr-checks-summary.yml` | Checks summary | PR: Checks summary |
| `codeql.yml` | `scan-codeql.yml` | CodeQL | Scan: CodeQL |
| `commit-types.yml` | `ci-commit-types.yml` | Commit Types | CI: Commit types |
| `conflict-markers.yml` | `ci-conflict-markers.yml` | Conflict Markers | CI: Conflict markers |
| `conventional-commits.yml` | `pr-conventional-commits.yml` | Conventional Commit Title | PR: Title |
| `dist-check.yml` | `release-dist-check.yml` | Dist check | Release: Dist check |
| `inline-scripts.yml` | `ci-inline-scripts.yml` | Inline Scripts | CI: Inline scripts |
| `issue-review.yml` | `repo-issue-review.yml` | Issue review | Repo: Issue review |
| `mise-ci.yml` | `ci-mise.yml` | mise CI | CI: mise |
| `no-cache-files.yml` | `ci-no-cache-files.yml` | No Cache Files | CI: No cache files |
| `pages.yml` | `repo-pages.yml` | Pages | Repo: Pages |
| `plumber.yml` | `scan-plumber.yml` | Plumber | Scan: Plumber |
| `pr-agent.yml` | unchanged | PR Agent | PR: Agent |
| `pr-auto-rebase.yml` | unchanged | Auto-rebase PR branches | PR: Auto-rebase branches |
| `pr-conflict-label.yml` | unchanged | Label conflicting PRs | PR: Label conflicts |
| `pr-issue.yml` | unchanged | Pull Request Issue | PR: Issue link |
| `release-automerge.yml` | unchanged | Release Auto-merge | Release: Auto-merge |
| `release-bump.yml` | unchanged | release-bump | Release: Bump |
| `release-dry-run.yml` | unchanged | Release dry run | Release: Dry run |
| `release-please.yml` | unchanged | Release Please | Release: Pull request |
| `rulesets.yml` | `repo-rulesets.yml` | Repository rulesets | Repo: Rulesets |
| `rust-ci.yml` | `ci-rust.yml` | Rust CI | CI: Rust |
| `scaffold-check.yml` | `ci-scaffold-check.yml` | scaffold-check | CI: Scaffold check |
| `scorecard.yml` | `scan-scorecard.yml` | Scorecard | Scan: Scorecard |
| `secret-scan.yml` | `scan-secrets.yml` | Secret scan | Scan: Secrets |
| `sync-labels.yml` | `repo-sync-labels.yml` | Sync Labels | Repo: Sync labels |
| `telemetry.yml` | `repo-telemetry.yml` | Adoption report | Repo: Adoption report |
| `testing.yml` | `ci-testing.yml` | testing | CI: Testing |
| `upgrade-scaffold.yml` | `repo-upgrade-scaffold.yml` | Upgrade pantheon-scaffold | Repo: Upgrade scaffold |
| `zizmor.yml` | `scan-zizmor.yml` | zizmor | Scan: zizmor |

**The release-please, plumber, betterleaks and ctxharness config moves under `.github/` ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md), [#389](https://github.com/pantheon-org/pantheon-scaffold/issues/389), breaking).** `upgrade` moves the files you have with `git mv`; commit the move with the re-rendered workflows and scripts.

| From | To |
| --- | --- |
| `release-please-config.json` | `.github/release-please-config.json` |
| `.release-please-manifest.json` | `.github/release-please-manifest.json` |
| `.plumber.yaml` | `.github/plumber.yaml` |
| `.betterleaks.toml` | `.github/betterleaks.toml` |
| `.ctxharness.yml` | `.github/ctxharness.yml` |
| `.ctxharness-ignore` | `.github/ctxharness-ignore` |

Before you upgrade, merge or close an open release pull request: it changes the manifest at the old path, and the runner works offline, so it cannot see the pull request and does not stop you. Point your own scripts and commands at the new paths, for example `betterleaks git --config .github/betterleaks.toml` and `plumber analyze --config .github/plumber.yaml`. The `release` version is read from the new manifest, so no version changes. With `seedReleaseConfig = false` the release-please files are yours: they stay at the root and the workflow keeps reading them there.

**The cargo-deny and shared hook files move under `.github/` ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md), [#388](https://github.com/pantheon-org/pantheon-scaffold/issues/388), breaking).** `deny.toml` becomes `.github/deny.toml` and `hk.shared.pkl` becomes `.github/hk.shared.pkl`. `upgrade` moves both with `git mv` and rewrites `import "hk.shared.pkl"` in your `hk.pkl`; the rest of that file is left as you wrote it. Commit the move. By hand, where you have them:

- A script or task of your own that runs `cargo deny` runs `cargo deny --config .github/deny.toml check`, because cargo-deny does not look there. The rendered `cargo-deny.sh` does.
- A Preset that names `deny.toml` or `hk.shared.pkl` uses the new path. Until it does, one that drops or edits the old name no longer applies.
- `deny.toml` you edited by hand is moved and then refused like any hand-edited owned file: move your change into a Preset, or render with `--force` to take the package's.

`hk.pkl`, `.rumdl.toml`, the mise files and `rust-toolchain.toml` stay at the root: hk would take `.github/` for the project root and check nothing, a bare `rumdl check` would silently use its default rules, and mise and rustup do not look in `.github/`.

**The contract is version 4, so that a release can move a rendered file ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md), breaking).** Nothing moves in this release. The runner and the package move together, as `upgrade` moves them; an older runner on this package stops with "the package needs a newer runner". From a release that does move a file, `check` exits 4 while a copy is left at the old path, and `render`, which `upgrade` runs, moves it with `git mv` from a clean git tree. Under `--strict`, a dry run of `render` with a file still at the old path exits 3, and `check` exits 4 either way. `upgrade --dry-run` now prints the file plan, moves included, and the pull request the `upgrade` workflow opens carries the render report and a link to these notes for each release it crosses; `upgrade` re-renders that workflow.

**The aislop gate runs the project's own action ([#817](https://github.com/pantheon-org/pantheon-scaffold/issues/817)).** `upgrade` re-renders `analysis.yml` (or `aislop.yml`) and `.plumber.yaml`; commit them.

- The job runs `scanaislop/aislop`, pinned by commit, in place of `setup-node` and `npx aislop@0.17.0`. This moves aislop from 0.17.0 to 0.25.1 and Node from 22 to 24, so the gate can fail on content that passed before. Run `npx aislop@0.25.1 ci .` first to see. aislop now fails with "not scored" when one of its engines cannot run, for example `golangci-lint` on a `.go` file that belongs to no Go module; add such a file to `exclude` in `.aislop/config.yml`.
- The action calls `actions/setup-node` by tag. A repository or organisation setting that requires every action to be pinned by commit refuses it; leave the builtin out with `without { "aislop" }` if you have that setting on.
- A Preset that sets `run` or `env` on the `aislop ci` step no longer fits a step that uses an action; change it or remove it.
- `check` also reports a workflow of your own that uses `scanaislop/aislop` as a duplicate of the builtin.

**The runner asks about adoption reports and says what is missing.** Nothing changes for a repository that leaves `telemetry` out, and it stays off. `upgrade` prints a `note:` until the config says `telemetry = true` or `telemetry = false`; `pantheon-scaffold telemetry` says what would be sent. See [workflow-layer.md](workflow-layer.md#the-telemetry-builtin).

**Every check reports the same way ([ADR-0070](adr/0070-sum-up-every-check-in-one-comment-from-a-workflow-run-workflow.md), breaking).** `upgrade` re-renders the reporting workflows; commit them.

- A new `checks-summary.yml` keeps one comment per pull request with the verdict of every check. It runs on `workflow_run`, so it starts once it is on `main`. Set `checksSummary = false` if the repository has its own report.
- After 0.10.0, `checks-summary.yml` no longer comments: it keeps a notice at the end of the description, only when a check needs action, and the tools stop posting their own comments. `upgrade` or `render` writes the new workflows; comments already on open pull requests stay.
- `scaffold-check` comments on a failed pull request and its job gains `pull-requests: write`.
- The scheduled `cargo-deny` run checks the advisories in a second job with `issues: write`, and opens or comments on one issue, `cargo-deny: new security advisories`. It no longer re-checks licences, bans and sources on the schedule; pull requests and pushes still do.
- The `agnix` comment is no longer attempted on a Dependabot pull request, whose token cannot write it.

A kept Preset of one of these files keeps the old shape until you drop it; `check` names a rendered file that differs.

**`analysis.yml` and `testing.yml` replace eight workflow files ([ADR-0048](adr/0048-render-the-analysis-and-testing-recipes-by-default.md), breaking).** `zizmor.yml`, `agnix.yml`, `aislop.yml`, `plumber.yml` and `agent-docs.yml` become the jobs of `analysis.yml`, and `rust-ci.yml`, `inline-scripts.yml` and `scaffold-check.yml` the jobs of `testing.yml`. Job ids and names do not change, so required status checks keep their names. `upgrade` writes the two files and deletes the ones it rendered before; commit that. Then:

- A separate file you edited by hand is kept, so its tool runs twice. `upgrade` and `check` name it. Move your change into a Preset and `git rm` the file, or list it in `duplicateIgnore`.
- A Preset that amends a moved workflow key stops evaluating and names the job to amend, for example `amendWorkflow(workflows, "testing", (w) -> w.amendJob("build-test", ...))` for `"rust-ci"`.
- To keep the old files, set `workflowLayout { ["analysis"] = "separate"; ["testing"] = "separate" }` before you upgrade.
- `alwaysRun` naming a moved workflow, such as `"rust-ci"`, now runs the whole merged workflow on every change.
- In `analysis.yml`, a push to `main` is no longer cancelled by a newer one, and only plumber runs on the schedule.

See [workflow-layer.md](workflow-layer.md#merged-workflows-recipes).

**`doctor` and `check-rulesets.sh` warn about a required check that no job produces.** A required status check in `.github/rulesets/*.json` that no job of any workflow under `.github/workflows/` reports (a job was removed or renamed) never reports, so every pull request waits for it. `doctor` now prints a `warning:` naming the check and the ruleset file, and the rulesets workflow prints the same `::warning::` on its next run on `main`. Neither changes an exit code. A job reports its `name`, or its id when it has none; a `${{ }}` expression in a name matches any text, a matrix job also reports `<name> (<values>)`, and a job that calls a reusable workflow reports `<name> / <job>`. A check whose `integration_id` names an App other than GitHub Actions is left out. If a check is reported by an App and the ruleset does not say which, set its `integration_id` in the ruleset file, or remove the check. The script also now reads every job of a workflow, not only the first, so its path-filter warning can name a required check it missed before. `upgrade` re-renders `.github/scripts/check-rulesets.sh` for a repository with `rulesets` on, and `check` exits 4 until it is committed. See [workflow-layer.md](workflow-layer.md#the-rulesets-builtin).

**The scaffold files move under `.scaffold/` ([ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md), breaking).** The config moves from `scaffold.pkl` to `.scaffold/config.pkl` (`.scaffold.pkl` at the root is also a valid place), the Presets from `presets/` to `.scaffold/presets/`, and the manifest from `.pkl-gen/manifest.json` to `.scaffold/manifest.json`. The new runner's `render`, which `upgrade` runs, moves them with `git mv` and rewrites the imports the move breaks. With the 0.10.0 runner that render is refused during `upgrade`, because the new pins are not committed yet; follow the steps below this paragraph ([#856](https://github.com/pantheon-org/pantheon-scaffold/issues/856)). From this release `check` exits 4 while any of the three old paths is still there, and `render` and `upgrade` print one warning line for each; under `--strict`, `render` exits 3 instead. If the tree had other uncommitted changes, or there is no git, nothing moved: commit, then run `mise x -- pantheon-scaffold render`. If an old path and its new place both exist, `render` refuses with exit 3 and names both: merge them by hand, then render. An import the rewrite cannot read is left as it is: fix it by hand if pkl reports it. The contract's `schemaVersion` is now 3, so the runner and the package move together, as `upgrade` moves them; an older runner on this package stops with "the package needs a newer runner". The rendered files no longer name `scaffold.pkl`: the `scaffold-check` workflow runs `check` and the runner finds the config, and most rendered files change their header line once. The repository that holds the package itself keeps its layout ([ADR-0064](adr/0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md)). To go back, revert the upgrade pull request, which puts back the old layout and the old pins together.

**Upgrading to 0.10.0 takes two commits by hand.** `mise x -- pantheon-scaffold upgrade 0.10.0` ends with exit 3, having moved only the pins. Go on from the repository root:

1. `git add -A && git commit -m "chore: move the scaffold pins to 0.10.0"`
2. `mise x -- pantheon-scaffold render`. It moves the files to `.scaffold/`, then exits 3 again, because the move is not committed.
3. `git add -A && git commit -m "chore: move the scaffold files to .scaffold/"`
4. `mise x -- pantheon-scaffold render`. It exits 0.
5. `git add -A && git commit -m "chore: render pantheon-scaffold 0.10.0"`, then `mise x -- pantheon-scaffold check`, which exits 0.

A later release does this in one run, also from 0.9.0, so you can go straight to it instead.

**The backlog page can gate on the native issue Status, and the `Readiness` field is deprecated (#757).** `backlogGate = "status"` replaces `backlogReadiness`, and the issue review moves a passing issue to the planned Status (`Todo` by default) instead of writing a field. While the config still sets `backlogReadiness` or `issueReview.fieldId`, `render` and `check` warn; `--strict` does not refuse them in this release and will in the next. To move: run `mise x -- pantheon-scaffold backlog migrate-status --from <field>` to see which issues would move, then again with `--apply` (it needs a token that can write the repository's issues, and a second run moves nothing); set `backlogGate = "status"` and remove `backlogReadiness` and `fieldId` from the scaffold config (`.scaffold/config.pkl`); render. A repository that sets neither option sees no change.

**`pr-issue.yml` no longer cancels a run on a bot's pull request.** Renovate opens a pull request and labels it at once, which started two runs; the older was cancelled, and Renovate does not automerge a commit that carries a cancelled check run. `cancel-in-progress` is now false for a pull request a bot opened and true for a person's, as before. Only a repository with `prIssue` on renders the workflow: `upgrade` re-renders it, and `check` exits 4 until it has.

**The Monday merge accepts a `node` release when `seedReleaseType = "node"`.** `release-automerge.yml` now passes the files of the `node` release type (`package.json`, `package-lock.json`, `npm-shrinkwrap.json`, `samples/package.json`, and `changelog.json` at the repository root) to its file gate when the config sets `seedReleaseType = "node"`, so a release pull request that bumps them is merged instead of refused with `release-type node is not one this check knows the files of`. A repository on `simple` or `rust` renders the same workflow as before. A repository that releases with its own `node` config adds `seedReleaseType = "node"` to the options of `scaffold.pkl` and renders; its kept `release-please-config.json` does not change. See [workflow-layer.md](workflow-layer.md).

**A secret scan that did not finish no longer says a secret was found.** When betterleaks fails to install or to run, the last error of `secret-scan.yml` now says that it did not finish and points at the log above; the rotate-or-allow-list message is printed for a finding only. `upgrade` re-renders the owned workflow and `check` exits 4 until the repository commits it. When the job passes or fails does not change, and this is not breaking.

**Workflow tool downloads are retried.** The install steps of `secret-scan.yml` (betterleaks, kingfisher) and `agnix.yml` now try a failed download three more times before failing, and name the HTTP status and URL when they give up. `upgrade` re-renders the two owned files and `check` exits 4 until the repository commits them. There is no option to set, and this is not breaking.

**`upgrade` and `init` check who made the release's attestation.** They used to accept a `checksums.txt` attested by any workflow of `pantheon-org/pantheon-scaffold`; now the attestation must come from `.github/workflows/release.yml`, run on GitHub-hosted runners for the tag of the version asked for. Every published release, v0.1.0 to v0.8.0, passes the stricter check, so nothing changes for a repository and there is nothing to do. A failure now reads like `attestation check failed for .../checksums.txt:` followed by what `gh` said, and means the file was not made by the release workflow on that tag: do not use that version. See [runner-upgrade.md](runner-upgrade.md).

**`check` warns when a workflow of your own runs a tool a Builtin also runs, and `check --strict` fails on it.** The contract now lists the tools each rendered Builtin runs (`builtinTools`, [ADR-0049](adr/0049-detect-per-repo-files-that-duplicate-a-builtin.md)), and `check` reads every workflow under `.github/workflows/` that the package does not render: its `uses:` actions, its `run:` steps, and the mise tasks and package scripts those call. A hand-kept workflow that runs aislop, ctxharness, zizmor or another Builtin's tool is a duplicate: `check` prints a `warning:` naming the file, the Builtins and the files they render, and under `--strict` exits 4. Keep the Builtin: move what only your workflow does into a Preset and `git rm` it. Or keep your workflow: add its path to `duplicateIgnore` in the options of `scaffold.pkl` (`"*"` keeps every one), and the check leaves it alone. The new contract needs the runner of the same release: an older runner refuses it with `unexpected builtinTools`. See [migrate.md](migrate.md#a-workflow-that-duplicates-a-builtin).

**Windows is an opt-in platform of the lock.** A release now carries `pantheon-scaffold-windows-x64.exe`, and `options.windows = true` adds `windows-x64` to the `lockfile_platforms` of the owned `.mise.toml`. It is off by default, so an upgrade changes nothing for a repository that does not opt in, and this is not breaking. To opt in, follow "Installing on Windows" in [runner-install.md](runner-install.md#installing-on-windows). `upgrade` then names every tool in `mise.lock` that has no Windows asset, and `check` keeps the platform list in step with the option.

**Building a Windows binary of your own release is opt-in.** `options.windowsBinary = true` adds `x86_64-pc-windows-msvc` to `dist-workspace.toml` with a `windows-latest` runner, so cargo-dist also builds a Windows `.zip`. It is off by default: an upgrade changes nothing for a repository that does not opt in, and this is not breaking. To opt in, set `windowsBinary = true` in `options` of `scaffold.pkl`, run `pantheon-scaffold render scaffold.pkl`, then `dist generate` to regenerate `.github/workflows/release.yml`, and commit both. The regenerated `release.yml` moves line numbers, so update the lines your `.github/zizmor.yml` and `.github/actionlint.yaml` ignores match on. Until `release.yml` is regenerated, `dist-check` fails and names the file. Success is a green `dist-check` and a Windows artifact in the next release pull request's dry run. The first release pull request after opting in is the first time the Windows build runs, so a build that only fails on Windows shows up there. Remove the option and run `dist generate` again to go back.

**The spike form names what a spike leaves behind.** `.github/ISSUE_TEMPLATE/spike.yml` changes only in its guidance text: the intro and the Scope description now say a spike ends in an ADR, a new issue for the work, both, or a recorded decision not to adopt, and closes once those exist and are linked. No field or validation changes, and existing issues are unaffected. `upgrade` re-renders the owned file and `check` exits 4 until the repository commits it. This is not breaking; see [issues.md](issues.md).

**Every pr-agent comment now says which model and provider wrote it.** `pr-agent.yml` sets `config.output_run_details` to `true`, so pr-agent adds an "Agent run details" block with the model that answered (and "(fallback)" when a fallback did) to each comment and to the pull request description. A new last step, `Report the model and provider that answered`, runs `.github/scripts/pr-agent-served-by.sh`: it adds a `Provider` line under the model line (`opencode.ai (primary)`, `gemini (fallback)`), writes the same sentence to the job summary, and raises a `::warning::` naming the primary and the model that served when a fallback wrote the answer. Run `render` after the upgrade: it writes the script and rewrites `pr-agent.yml`, and `check` fails while either differs from the render. Nothing else changes, and a repository that leaves the Builtin out (`options.without { "pr-agent" }`) or uses CodeRabbit gets neither. The provider is named from `prAgentProviders` (the host of an `apiBase`, else the litellm prefix of the model id), not read from the response, and the block is read in English, so a repository that sets `config.response_language` to another language gets the model line from pr-agent and no `Provider` line. See [workflow-layer.md](workflow-layer.md#built-in-phase-5).

**The OpenCode Go entry sends a session header.** OpenCode Go answers `Request is missing x-opencode-session` to a request without that header, so the default `prAgentProviders` entry now carries `extraHeaders`, and `pr-agent.yml` passes them as `LITELLM.EXTRA_HEADERS`. Run `render` after the upgrade; a repository that sets its own `prAgentProviders` is unchanged, and one that points an `apiBase` at OpenCode Go adds the same `extraHeaders` entry.

**The pr-agent model can be set from a variable.** `pr-agent.yml` now sets `config.model` to `${{ vars.PR_AGENT_MODEL || '<the rendered primary>' }}`. To change the model without a render, add an Actions variable named `PR_AGENT_MODEL` (Settings, Secrets and variables, Actions, Variables tab, or the same page of the organisation) with a litellm model id such as `openai/glm-5.4`; the key for that provider must be one of the secrets the workflow passes. With no variable nothing changes. The next `render` rewrites `pr-agent.yml`, and `check` fails while the file differs from the render.

**The pr-agent review now tries OpenCode Go first.** The default `prAgentProviders` list starts with two OpenCode Go models (`deepseek-v4.1-flash`, then `glm-5.4`) read from the repository secret `OPENCODE_API_KEY`, and keeps Gemini, Mistral and Cerebras as fallbacks, so a repository that sets none of the new secret still gets a review. After the upgrade the key-check step of `pr-agent.yml` prints a warning naming the secret while the primary one is unset; set it with `gh secret set OPENCODE_API_KEY`, or keep the old order with `prAgentProviders` in `scaffold.pkl`. The next `render` rewrites `pr-agent.yml`, and `check` fails while the file differs from the render.

**The manifest now records which Builtin renders each file.** After the upgrade the first `render` adds a `builtins` list to each entry of `.pkl-gen/manifest.json`; no file changes, and an older runner ignores the field. Until you render, `check` and `doctor` warn that the manifest does not record the Builtins, and `check --strict` fails. If you send adoption reports (`options.telemetry`), `builtins_rendered` is left out of the report until then. Run `mise x -- pantheon-scaffold render scaffold.pkl` (the upgrade already does) and commit the manifest ([ADR-0051](adr/0051-record-the-builtin-behind-each-file-in-the-manifest.md)).

**`release-bump` re-runs a cancelled check of its pull request once.** With `versionFile` set, `release-bump.yml` used to leave the bump pull request open as soon as any check was cancelled, even one cancelled by its own timeout while checking out. Now, once no check is pending and none failed, it re-runs the failed and cancelled jobs of each GitHub Actions run behind a cancelled check, once per run, and merges when they pass; a check cancelled again, a cancelled check that is not an Actions job, or a refused re-run still leaves the pull request open. The `bump` job gains `actions: write` and passes the workflow's own token to the script as `RERUN_TOKEN`, so the App needs no new permission. `upgrade` re-renders `release-bump.yml` and `release-bump.sh`, and `check` fails until it has ([ADR-0054](adr/0054-re-run-a-cancelled-bump-check-once-with-the-workflow-token.md)).
**In the release that runs Renovate in full mode, a repository on Renovate starts getting its update pull requests from the hosted app.** `.github/renovate.json5` now sets `"mode": "full"`, which overrides the silent mode the hosted Renovate app can run a repository in, where it looks up updates but opens no pull request and no issue. A repository that wants silent mode keeps it with a Preset that amends `"mode"` in `.github/renovate.json5` (`Presets.amendFile`, [presets.md](presets.md)). The same release adds `options.dependencyDashboard`: unset, it renders a pinned Dependency Dashboard labelled `dependencies`, and `upgrade` writes `dependencyDashboard = false` into an existing `scaffold.pkl` that leaves it unset and renders Renovate, so upgrading adds no dashboard on its own. For this release and the next, `render` and `upgrade` print a warning while the option is unset where Renovate renders; under `--strict` that warning is a refusal (exit 3) and nothing is written or changed. Set `dependencyDashboard = true` to keep the dashboard without a warning. The object form of `dependencyDashboard` needs Renovate 45 or later, which the hosted app runs; a self-hosted Renovate older than that rejects it. Repositories on Dependabot render nothing new ([ADR-0053](adr/0053-run-renovate-in-full-mode-and-pin-its-dashboard.md)).

**In the release that defaults `releaseAutomerge` to `always`, the Monday schedule merges the release pull request unless the config says otherwise.** The default is `"always"` now: `release-automerge.yml` merges the open release PR without a human, after its checks pass and the file guard allows it, so a release can publish on a Monday. A repository that wants the old manual behaviour sets `releaseAutomerge = "variable"` in `options` (and may switch the schedule on with the repository variable `RELEASE_AUTOMERGE_SCHEDULE = true`), and `upgrade` writes that line into an existing `scaffold.pkl` that leaves the option unset, so upgrading does not start merging releases on its own. **The current default is `"always"`, reversing the 0.4.0 note below**; a config that leaves the option unset renders the unconditional schedule. For the release that makes the change and the one after it, `render` and `upgrade` print a warning when a config leaves `releaseAutomerge` unset; under `--strict` that warning is echoed as a refusal (exit 3) and nothing is written or changed. Set `releaseAutomerge = "always"` to choose the default without a warning. A new repository from `init` or `migrate` leaves the option unset and gets `"always"`.

**A new Builtin, `pr-conflict-label`, labels pull requests that have a merge conflict.** GitHub's pull request list does not show conflicts, so the workflow adds a `conflict` label to every open pull request that cannot merge and removes it from one that can; `label:conflict` filters on it. It is on by default, uses the built-in `GITHUB_TOKEN` (no App, no secret) and adds `.github/workflows/pr-conflict-label.yml`, `.github/scripts/label-conflicts.sh` and a `conflict` line in `.github/labels.txt`. `upgrade` renders all three and `check` exits 4 until the repository commits them; the label is created by the next `Sync Labels` run on `main`. Add `without { "pr-conflict-label" }` to `options` to leave it out. This is not breaking. See [workflow-layer.md](workflow-layer.md#the-pr-conflict-label-builtin).

**In the release that makes acceptance criteria and conditions of satisfaction required, the bug and enhancement forms require them.** `.github/ISSUE_TEMPLATE/bug_report.yml` gains required `Acceptance criteria` and `Conditions of satisfaction` textareas; `.github/ISSUE_TEMPLATE/enhancement.yml` makes its `Acceptance criteria` field required and gains a required `Conditions of satisfaction` textarea. GitHub refuses to submit a new web-form bug or feature without them; existing issues and `gh`-filed bodies are unaffected, and no check is added to consumers. `upgrade` re-renders both owned files and `check` exits 4 until the repository commits them. This is not breaking; see [issues.md](issues.md).

**`migrate` moves a root `renovate.json5` into a Preset.** A repository whose own Renovate file sits at the root (or anywhere Renovate reads before `.github/renovate.json5`) used to stop `migrate` at the Renovate Builtin's refusal, and the move to a Preset was by hand. Now `migrate` reads the file, writes `presets/renovate.pkl` with its rules and settings, and with `--write` deletes the old file. Nothing to do for a repository already adopted. If you did the move by hand, your Preset keeps working. See [migrate.md](migrate.md#a-renovate-file-at-the-root-moved-into-a-preset).

**`init` and `migrate` leave out a Builtin when the repository already has its own tool for the job.** A repository with a markdownlint config no longer gets `rumdl` and `.rumdl.toml` beside it: the generated `scaffold.pkl` sets `markdownlint = true`, which has the scaffold run markdownlint-cli2 and leaves `rumdl` out, and `biome = true` for a repository with a `biome.json`. A repository adopted earlier that carries both gets a warning from `check` and `render`, and the fix is to add `markdownlint = true` to `options` and render; the render removes `.rumdl.toml`. See [migrate.md](migrate.md#tools-the-repository-already-uses).

**`init` and `migrate` detect the skill a repository ships, and `check`, `render` and `doctor` warn when it is not audited.** A `skills/<name>/SKILL.md` sets `skills = true` and `skillName = "<name>"` in the generated `scaffold.pkl`; a skill under `.agents/skills/` is reported and not audited. A repository adopted earlier with `skills = false` and a skill gets a warning that names the fix: add `skills = true` and `skillName = "<name>"` to `options` and render, which adds `audit-skill.yml`. The audit grades the skill, so its first run can fail below B. See [migrate.md](migrate.md#skills-the-repository-ships).

**In the release that ships the changed-path policy, the rendered workflows gain path gates and one new script (a breaking change to the workflow triggers).** Every repository gets `.github/scripts/changed-paths.sh` through `Builtins.baseFiles(options)`. The required checks `rust-ci.yml`, `cargo-deny.yml`, `zizmor.yml`, `agnix.yml`, `aislop.yml`, `plumber.yml`, `scaffold-check.yml` and `inline-scripts.yml` keep their pull-request trigger, gain a `changes` job that classifies the diff, and gate their jobs at the job level, so a documentation-only pull request skips compiling, scanning and rendering checks while every required check still reports `skipped` and does not block. The merged `analysis.yml` and `testing.yml` are gated the same way on the union of their present tools' path sets; `options.without` narrows the union. `commit-types.yml`, `audit-skill.yml`, `dist-check.yml` and `sync-labels.yml` stay path-filtered; `conventional-commits.yml`, `pr-issue.yml`, `no-cache-files.yml`, `actions-lock.yml`, `agent-docs.yml`, `secret-scan.yml`, `pr-agent.yml`, `mise-ci.yml` and `pages.yml` run on every change and say why in their header. `upgrade` re-renders every workflow and `check` exits 4 until the repository commits them. If a repository's ruleset requires a check whose workflow is path-filtered, `check-rulesets.sh` and `doctor` warn about it, naming the workflow file and the `options.alwaysRun` line that keeps it unfiltered (`options.alwaysRun { "rust-ci" }`, or `"analysis"`/`"testing"` for a merged recipe) so the pull request does not wait for a check that never reports. `Builtins.aislop`, `inlineScripts`, `scaffoldCheck`, `commitTypes`, `syncLabels` and `distCheck` now take `options` so they can honour `alwaysRun`; a `scaffold.pkl` or Preset that calls one of them by hand passes `options` (a repository that uses `standardWorkflows(options)` is not affected). See [workflow-layer.md](workflow-layer.md#changed-path-policy) and [ADR-0047](adr/0047-gate-required-checks-at-the-job-level-on-changed-paths.md).

**In the release that ships code-generated configs for the toolchain, rumdl, release, secrets, mise, agnix, cargo-deny, YAML/JSON tool configs, issue forms and hk, those files stop being templates and `Presets.amendContext` no longer works on them (a breaking change for Presets).** `rust-toolchain.toml`, `.rumdl.toml`, `dist-workspace.toml`, `.betterleaks.toml`, `mise.toml`, `.mise.toml`, `.agnix.toml`, `deny.toml`, `.github/actionlint.yaml`, `.coderabbit.yaml`, `.ctxharness.yml`, `.plumber.yaml`, `.github/zizmor.yml`, `.claude/settings.json`, the six `.github/ISSUE_TEMPLATE/*.yml` files, `.github/hk.shared.pkl` and `hk.pkl` are generated as `content` in their Builtins' Pkl code instead of Jinja templates rendered from a context. Their rendered bytes are unchanged, so no rendered file changes and a repository without a Preset has nothing to do. A Preset that called `Presets.amendContext` on one of them fails with `preset: file "..." is not a template, so it has no context. Change its content with amendFile, or replace the file.`, and `upgrade` stops on the error before writing anything; `render` and `check` refuse it too. Change such a Preset to `Presets.amendFile` ([presets.md](presets.md#the-helpers), which has an example); no other change is needed. See [issues.md](issues.md#changing-a-form), [tooling-layer.md](tooling-layer.md#wave-c-the-hook-steps) and [ADR-0043](adr/0043-generate-builtin-configs-from-pkl-code.md).

**From 0.2.0 there are three breaking changes**, listed here in the order you meet them: the config file is `scaffold.pkl`, `Builtins.toolingFiles` and `Builtins.workflowFiles` take `options`, and the contract is version 2. Go from 0.1.9 or earlier in one pull request, in this order: rename the file, change the two calls, then run `upgrade` with `--config scaffold.pkl`. Each change is described below.

**`Builtins.toolingFiles` and `Builtins.workflowFiles` take `options`.** `upgrade` moves the version, the checksum and the imports, but it does not rewrite the composition in your config, so when you go from 0.1.9 or earlier change `...Builtins.toolingFiles()` to `...Builtins.toolingFiles(options)` (and `workflowFiles` the same way, if you call it) by hand. pkl reports a call with a missing argument if you forget. The change makes `options.without` possible: see [Leaving builtins out](#leaving-builtins-out-optionswithout).

**The config file is `scaffold.pkl`, not `pantheon.pkl`.** The runner refuses the old name with one error, `pantheon.pkl was renamed to scaffold.pkl`, whether you pass it as the path, as `upgrade --config`, or leave it as the only config in the root that `init`, `migrate` and `upgrade` look in. Releases up to 0.1.9 accept only `pantheon.pkl`. The order that works: rename the file first (`git mv pantheon.pkl scaffold.pkl`), then run `mise x -- pantheon-scaffold upgrade <version> --config scaffold.pkl` with the runner you have now, which moves the pins and renders with the new one. Workflows rendered by an older package still say `check pantheon.pkl` and `upgrade --config pantheon.pkl`, so a repository's CI is red between the rename and the render that rewrites them: do both in one pull request.

**The contract is version 2.** A runner of 0.1.9 or earlier refuses a package of contract version 2 with `unsupported contract schemaVersion 2, this runner supports 1`, before it reads anything else, so `upgrade` run by that runner moves the pins and the final render is the one that needs the new runner. A runner of 0.2.0 or later, given a package with a higher version, says "the package needs a newer runner". `upgrade` moves the runner pin and the package together, and the first render is then byte for byte what the old one wrote, apart from the config name that the generated workflows mention. Many toml, yaml and json files a Builtin ships are templates, rendered by the runner from values the package passes in (`docs/templates-design.md`); the ones generated as `content` in Pkl are changed with `Presets.amendFile`. To change one value in a template file from a Preset, use `Presets.amendContext` (`docs/presets.md`) instead of editing the rendered text.

**From 0.3.0 the workflow classes live in plural modules.** A Preset or `scaffold.pkl` that names `Config.Step`, `Config.Job`, `Config.Workflow` or `Config.GenFile`, or a bare `new GenFile`, no longer resolves. Import the module (`import "PKG#/Steps.pkl"`) and write `Steps.Step`, `Jobs.Job`, `Workflows.Workflow` and `GenFiles.GenFile`. `Presets.amendJob`, `amendStep` and `insertStepsBefore` are methods now: `w.amendJob(key, change)`, `j.amendStep(name, change)` and `j.insertStepsBefore(name, steps)`. An unchanged config renders the same files as 0.2.0 (`docs/presets.md` has the new spellings).

**From 0.4.0 `release-automerge` is manual by default.** The Monday merge of the release pull request used to run unconditionally. It now runs only when the repository variable `RELEASE_AUTOMERGE_SCHEDULE` is `true` (Settings, Secrets and variables, Actions, Variables); a scheduled run with the variable off writes a notice to the run summary and merges nothing. A repository that relied on the Monday merge sets the variable once, or sets `options.releaseAutomerge = "always"` in `scaffold.pkl` to render today's unconditional schedule again. Without either, releases stop merging on their own and pile up. **The current default is `"always"` again** (see the first entry under Upgrading): an existing config is pinned by `upgrade` to `"variable"`, and a config that sets neither value gets the unconditional schedule and a warning. The same upgrade seeds `release-please-config.json` and `.release-please-manifest.json` where they do not exist (an existing file is never replaced; `options.seedReleaseConfig = false` leaves them alone) and renders `release-please.yml` with a header that says how the release is made.

**From 0.13.3 a repository's own workflows get GitHub Actions updates.** With `dependabotGithubActions = "auto"`, a repository that renders none of the reasons listed for the option, but has a workflow file of its own, had the updates turned off, so the action pins in that file stopped moving. The runner now lists the workflow files the scaffold did not write, and `auto` turns the updates on for them. The first `render` or `upgrade` with the new runner changes `.github/renovate.json5` or `dependabot.yml`, warns which workflows caused it, and `check` exits 4 until the change is committed. `render --strict` refuses until the config sets the option. To keep the old behaviour set `dependabotGithubActions = "off"`; to accept the new one without the warning set `"on"`. A repository with no workflow of its own renders as before. An older runner does not list the files, so it renders as before.

**From 0.4.1 `dependabot.yml` may lose its github-actions entry.** A repository with no `binary`, no `compositeAction`, a release shape other than `draft` and nothing left out with `without` renders every workflow itself, so the entry's `exclude-paths` covered all of them and Dependabot failed every week with `dependency_file_not_found`. `upgrade` re-renders `dependabot.yml` once without that entry (a repository that has not upgraded yet gets no `check` drift from this; one that upgrades sees the one-time diff and exit 4 until it commits it). The header of the file says so. Two consequences: the action pins of those workflows move only with scaffold releases (security fixes for actions included), and a repository that adds a workflow of its own later gets the entry back from the next render (from 0.13.3; before that it sets `options.dependabotGithubActions = "on"`).

**From 0.4.2 `.plumber.yaml` trusts one more action.** Plumber reported ISSUE-713, "action comes from an unauthorized source", for `jdx/mise-action` (used by `scaffold-check.yml`, `dist-check.yml` and `upgrade.yml`) on every repository that renders the `plumber` Builtin. The `trustedGithubActions` list gains one line, `jdx/mise-action`, trusted by name; the SHA pin stays enforced by `actionsMustBePinnedByCommitSha` and `Pins.pkl`. `upgrade` re-renders the file with that one-line diff, and `check` exits 4 until the repository commits it (a repository that has not upgraded sees no drift). A Preset that replaces the list keeps the alerts and gets no diff.

**Going from 0.4.x.** A repository on 0.4.x needs three settings before `upgrade`, and a few edits after it: follow [Upgrading from 0.4.x](#upgrading-from-04x).

**From 0.5.0 `rust-ci.yml` gains a step and `.plumber.yaml` trusts one more action.** `rust-ci` had no cache, so every run compiled every dependency from cold. It now has a `Cache cargo` step after the toolchain install, `Swatinem/rust-cache` pinned by commit in `Pins.pkl`, so `update-pins` keeps it current; nothing else in the job changes and the step needs no option. Plumber blocks an action that is not on its list, so the `trustedGithubActions` list of a Rust repository gains one line, `Swatinem/rust-cache` (a repository that is not Rust renders no `rust-ci` and gets no new line). `upgrade` re-renders both files, and `check` exits 4 until the repository commits them. A repository that leaves `rust-ci` out with `without` still gets the one `.plumber.yaml` line, and no workflow change. A Preset that replaces the trusted list keeps its own list and must add the action, or Plumber reports ISSUE-713 on the first run that uses it. The cache key holds the runner OS, so a repository that builds on several platforms needs no change.

**From 0.5.0 `conventional-commits.yml` starts on `pull_request`.** GitHub blocks `pull_request_target` on public repositories by default, in brownouts from November 2026 and for good from 2 December 2026, and the title check needs no token, so the option `conventionalCommitsEvent` now defaults to `pull_request`. A repository that wants the old trigger sets `conventionalCommitsEvent = "pull_request_target"` and, as GitHub asks, allows that event in an Actions event policy. The check keeps its job name. A `pull_request` run uses the workflow file of the pull request branch, not the base branch's. If your `scaffold.pkl` calls `Builtins.conventionalCommits()` itself, it must now pass the options: `Builtins.conventionalCommits(options)`. The next `scaffold-check` run shows the changed workflow, and `render` writes it.

**From 0.5.0 pr-agent replaces CodeRabbit by default, and a repository that already has a `.coderabbit.yaml` keeps it.** The default `reviewBot = "auto"` renders pr-agent (`pr-agent.yml` and `.pr_agent.toml`) and no `.coderabbit.yaml`, unless the runner finds a `.coderabbit.yaml` at the repository root, and then it keeps rendering CodeRabbit. A repository that wants to stay on CodeRabbit whatever the file does sets `reviewBot = "coderabbit"`; one that wants to move to pr-agent sets `reviewBot = "pr-agent"`, and the next `render` deletes the `.coderabbit.yaml` it wrote. The CodeRabbit app keeps its access until an owner [removes it](feature-toggles.md#removing-the-coderabbit-apps-access). pr-agent needs a provider key as a repository secret before it does anything: with none, the workflow posts a notice and stops. `init` and `migrate` have no review-bot flag, so a new repository gets `auto`, and `migrate` leaves a repository that has a `.coderabbit.yaml` on CodeRabbit.

**From 0.5.0 `typescript` is the default and a Rust repository names its ecosystem.** A `scaffold.pkl` with `toolchain` but no `ecosystem` is refused: `options.toolchain is set but options.ecosystem is "typescript"`. Add `ecosystem = "rust"` beside `toolchain`; the files of that repository are then what they were before. A repository that wants the Rust Builtins out sets `binary` and `skills` explicitly if it still needs them, because outside Rust they now default off. `python` and `go` reserve the value and render the same set as `typescript` for now. `init` and `migrate` infer `rust` from `--toolchain`, so the older commands keep working; a bare `init` now starts a `typescript` project.

**From 0.5.0 `mise.toml` becomes a seed and `.mise.toml` is a new owned file.** The first render writes `.mise.toml` with the scaffold pins, the lockfile settings, `HK_MISE` and the hooks, and reports `seed-kept mise.toml`: your `mise.toml` is not overwritten and becomes yours. Move the tools it alone needs into `mise.toml`, and delete the scaffold pins, `[settings]`, `HK_MISE`, the hooks and the generated tasks from it, because `.mise.toml` now owns them and wins a conflict. A `.mise/conf.d/repo.toml` from the old layout is kept as a seed but is no longer rendered: move its tools into `mise.toml` and delete it. The runner pin moves to `.mise.toml`, and `upgrade` edits that file from then on. Run `mise lock` once after the move and commit `mise.lock`.

**From 0.5.0 `Builtins.plumber` takes `options`.** A `scaffold.pkl` or Preset that calls `Builtins.plumber()` by hand now calls `Builtins.plumber(options)`; one that uses `standardWorkflows(options)` is not affected. The rendered `plumber.yml` is byte for byte the same until you set `options.plumberMinPoints`.

**In the release that ships `plumberComments`, `plumber.yml` gains steps and permissions and two scripts appear.** The option is on by default: the `plumber` job now holds `issues: write` and `pull-requests: write`, runs five more steps after the Critical gate, and `Builtins.toolingFiles(options)` renders `.github/scripts/plumber-file-issues.sh` and `.github/scripts/plumber-assemble-comment.sh`. `upgrade` writes them and `check` exits 4 until the repository commits them. A repository that calls `Builtins.toolingFiles(options)` gets the scripts; one that spreads only `standardFiles` has the workflow call scripts it does not have, so add the `toolingFiles` spread or set `plumberComments = false`. A repository that wants the Security tab only sets `options.plumberComments = false` and the render is what it was, byte for byte. The first push to `main` after the upgrade files the rolling issue if Plumber reports a High, Medium or Low finding.

**In the release that ships the `secrets` Builtin, a workflow, two scripts and a seed appear.** Every repository gets `.github/workflows/secret-scan.yml` (betterleaks on pull requests and pushes to `main`, with a `## Secret scan` pull request comment; kingfisher on pushes to `main`, weekly and by hand), `.github/scripts/betterleaks-scan.sh` and `.github/scripts/betterleaks-assemble-comment.sh` through `Builtins.toolingFiles(options)`, and a seeded `.betterleaks.toml`. `upgrade` writes them and `check` exits 4 until the repository commits them. A repository that spreads only `standardFiles` has the workflow call scripts it does not have, so add the `toolingFiles` spread, or leave the builtin out with `without { "secrets" }`. The first pull request scans only its own commits; the first weekly or manual run scans the whole history, so allow-list a known false positive in `.betterleaks.toml` before it, or expect it to fail once. To make `betterleaks` a required check, add it to the ruleset after it has reported once. See [workflow-layer.md](workflow-layer.md#the-secrets-builtin).

**In the release that ships the `ctxharness` Builtin, a workflow, a script and two seeds appear.** Every repository gets `.github/workflows/agent-docs.yml`, an advisory report of agent-doc drift with an `## Agent docs` pull request comment, `.github/scripts/ctxharness-report.sh` through `Builtins.toolingFiles(options)`, and the seeded `.ctxharness.yml` and `.ctxharness-ignore`. `upgrade` writes them and `check` exits 4 until the repository commits them. A repository that spreads only `standardFiles` has the workflow call a script it does not have, so add the `toolingFiles` spread, or leave the builtin out with `without { "ctxharness" }`. The job never fails the build. A repository that kept its own `ai-hygiene.yml` can delete it, and move its `.ctxharness.yml` assertions into the seed; list in `.ctxharness-ignore` each name the first report flags that is not a path. See [workflow-layer.md](workflow-layer.md#the-ctxharness-builtin).

**In the release that ships `ctxharnessIssues`, `agent-docs.yml` gains a step and a permission and one script appears.** The option is on by default: the `ctxharness` job now holds `issues: write`, runs a `File issues for agent-doc drift` step after the check, and `Builtins.toolingFiles(options)` renders `.github/scripts/ctxharness-file-issues.sh`. `upgrade` writes them and `check` exits 4 until the repository commits them. A repository that spreads only `standardFiles` has the workflow call a script it does not have, so add the `toolingFiles` spread or set `ctxharnessIssues = false`. The step is `continue-on-error`, so ctxharness still never fails a build. The first push to `main` after the upgrade opens an issue for each kind of drift that the report finds, and closes it once the drift is gone; a pull request from a fork or from Dependabot files nothing. A repository that wants the report only in the job summary and the pull request comment sets `options.ctxharnessIssues = false`, and the render is what it was, byte for byte. See [workflow-layer.md](workflow-layer.md#the-drift-issues).

**In the release that ships the `scorecard` Builtin, a workflow appears and `.plumber.yaml` gains a line.** Every repository gets `.github/workflows/scorecard.yml`, OpenSSF Scorecard on a push to `main` and weekly, with its findings in the Security tab, and `.plumber.yaml` trusts `ossf/scorecard-action`. `upgrade` writes them and `check` exits 4 until the repository commits them. It never runs on a pull request and never blocks. A private repository sets `scorecardPublish = false`, because the Scorecard API takes results from a public repository only; a public one can add the badge `[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/<owner>/<repo>/badge)](https://scorecard.dev/viewer/?uri=github.com/<owner>/<repo>)` to its README once the first run has published. Leave the builtin out with `without { "scorecard" }`. See [workflow-layer.md](workflow-layer.md#the-scorecard-builtin).

**In the release that ships the `issue-forms` Builtin, six files appear under `.github/ISSUE_TEMPLATE/` and `labels.txt` gains two lines.** Every repository gets `config.yml` and the bug, enhancement, spike, documentation and question forms through `Builtins.workflowFiles(options)`. `config.yml` leaves the blank issue off unless `options.blankIssues = true`, so **Issues**, **New issue** offers the forms and no blank issue. `.github/labels.txt` gains `documentation` and `question`, the labels of two forms, so the first `Sync Labels` run after the upgrade creates them; a form whose label is missing still opens, without the label. `upgrade` writes all of it and `check` exits 4 until the repository commits the files. A repository that names its parts sets `options.issueComponents` and every form gains an **Affected part** dropdown; empty (the default) renders no dropdown. Leave the builtin out with `without { "issue-forms" }` to keep the web UI as it was. Issue forms apply to the web UI only: `gh issue create` and the API bypass them, so agent-filed issues follow [the `issue` skill](../.agents/skills/issue/SKILL.md). See [issues.md](issues.md) and [workflow-layer.md](workflow-layer.md#the-issue-forms-builtin).

**In the release that ships native issue types and fields, `labels.txt` loses the ten labels they replace and every form sets its type.** `upgrade` writes the new `.github/labels.txt` and a `.github/labels.retired.txt`, and `check` exits 4 until the repository commits them. The first `Sync Labels` run deletes the ten retired labels — `bug`, `enhancement`, `documentation`, `question`, `priority: now|next|later` and `effort: small|half-day|days` — so the type and the fields are the only place those facts live. Each form now sets `type:` instead of `labels:`: `Bug` and `Feature` exist in every account and `Task` is the catch-all, but `Spike`, `Documentation` and `Question` are account settings, and `Dashboard` is a fourth account type with no form for generated pages the backlog leaves out. A repository whose account does not define the form types opens those forms with no type, and gets a warning rather than a type; [`.github/issue-types/`](../.github/issue-types/README.md) declares the seven and applies them by hand or with `.github/scripts/apply-issue-types.sh`, which needs a token with `admin:org`. A consumer's own backlog tooling that reads `priority:` or `effort:` labels must read the issue fields over GraphQL instead; `gh issue list --json` cannot see them. See [ADR-0028](adr/0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md).

**In the release that ships the template check, `pr-issue.yml` gains two steps and a script appears, for a repository with `prIssue` on.** The `Pull Request Issue` job now reads the `no-issue-needed` label in a step of its own and runs `.github/scripts/check-pr-template.sh` after the issue check, which fails a description that drops a `##` heading of `.github/pull_request_template.md`, reorders them, or leaves a section empty (comments and the issue line do not count). `upgrade` writes both files and `check` exits 4 until the repository commits them; a repository with `prIssue` off gets nothing. Open pull requests with thin descriptions fail the next time their check runs. To move without a red queue: set `options.prTemplate = "warn"` in the upgrade pull request, fix the descriptions the warnings name (an edit re-runs the check), then remove the setting so it enforces. `prTemplate = "off"` keeps the job as it was. A repository without a template is warned, not failed. See [workflow-layer.md](workflow-layer.md#the-template-check-enforce-warn-off).

**In the release that ships the Refs rule (a breaking change), the issue step of `pr-issue.yml` reads issue types, for a repository with `prIssue` on.** The `Pull Request Issue` job gains `issues: read`, and its issue step gains `PR_ISSUE_REFS_MODE`, `GH_TOKEN` and `REPO`; `.github/scripts/check-pr-issue.sh` now fails a `Refs #N` when #N is not a Feature and the description has no non-empty `Remaining:` line, and `.github/pull_request_template.md` starts its issue line with `Closes #`. `upgrade` writes the three files and `check` exits 4 until the repository commits them; a repository with `prIssue` off gets only the template line. An open pull request that says `Refs` for a Task fails the next time its check runs, and the annotation says what to change: `Closes #N` when it finishes the issue, or a `Remaining:` line naming the criteria left. To move without a red queue, as for the template check: set `options.prIssueRefs = "warn"` in the upgrade pull request, edit the descriptions the warnings name (an edit re-runs the check), then remove the setting so it enforces. `prIssueRefs = "off"` keeps the step as it was. An issue with no type, as in a personal account, is warned about and passes. See [workflow-layer.md](workflow-layer.md#the-refs-rule-enforce-warn-off) and [ADR-0058](adr/0058-accept-refs-only-on-a-feature-or-with-the-remaining-criteria-listed.md).

**In the release that ships `cancelOnFailure`, a workflow whose jobs run side by side gains one watcher job per job.** The merged `analysis` and `testing` workflows, `mise-ci.yml` with two tasks or more, and any multi-job workflow of your own in `workflows` get a `<job>-cancel-run` job beside each job; it is skipped while the job passes and cancels the run when it fails. `upgrade` writes them and `check` exits 4 until the repository commits them. Each watcher holds `actions: write`, the only new permission, on a job that checks out nothing. A watcher is not a required check, so a ruleset needs no change. A fork's pull request has a read-only token, so there the watcher warns and the run goes on. To keep the old behaviour, set `options.cancelOnFailure = false`, or `cancelOnFailure = false` on one workflow; a job of your own already called `<job>-cancel-run` fails the render until it is renamed or its workflow opts out. See [workflow-layer.md](workflow-layer.md#cancelling-the-run-when-a-job-fails).

**In the release that ships the `no-cache-files` Builtin (a breaking change), a workflow and a script appear, and a repository that tracks a cache folder goes red.** Every repository gets `.github/workflows/no-cache-files.yml`, whose `No Cache Files` job fails when a tracked file sits under a cache or dependency folder (`target`, `node_modules`, `dist`, `.venv`, `.cache`, `.pkl-gen/cache` and the rest of the list for your ecosystem, in [workflow-layer.md](workflow-layer.md#the-no-cache-files-builtin)), `.github/scripts/check-no-cache-files.sh` through `Builtins.toolingFiles(options)`, and a `no-cache-files` step in the pre-commit hook of `.github/hk.shared.pkl`. `upgrade` writes them and `check` exits 4 until the repository commits them. Before it writes, the render at the end of `upgrade` prints one line per tracked cache folder, and `doctor` prints the same:

```text
warning: node_modules/ is tracked by git, and the no-cache-files check fails on it: a tool writes it, so it must not be committed. Fix: git rm -r --cached node_modules && echo 'node_modules/' >> .gitignore, then commit (docs/adopting.md#upgrading)
```

The render still succeeds; the warning is a heads-up for the pull request the upgrade goes into, whose `No Cache Files` job would fail. The weekly `upgrade-scaffold.yml` prints it in its run log. After the upgrade, `mise x -- pantheon-scaffold doctor` lists the same folders again (an older runner does not know the check). To keep the upgrade pull request green, for each folder named run the two commands it gives from the repository root, for example `git rm -r --cached node_modules` (this removes the folder from git, not from your disk) and `echo 'node_modules/' >> .gitignore`, then commit both in the upgrade pull request. Success is `doctor` printing no `warning:` line, and `bash .github/scripts/check-no-cache-files.sh --tracked` exiting 0 after the render. A folder you commit on purpose, such as the `dist/` of a JavaScript action, is the one case to keep: leave the builtin out with `options { without { "no-cache-files" } }` in `scaffold.pkl`, and the next render deletes the workflow and the script. A repository that spreads only `standardFiles` has the workflow call a script it does not have, so add the `toolingFiles` spread, or leave the builtin out. To make `No Cache Files` a required check, add it to the ruleset after it has reported once.

**In the release that ships the `branch-skew` Builtin, a script appears and a push can be refused.** Every repository gets `.github/scripts/check-branch-skew.sh` through `Builtins.toolingFiles(options)`, and a `branch-skew` step in the pre-push hook of `.github/hk.shared.pkl`. `upgrade` writes both and `check` exits 4 until the repository commits them. From then on, `git push` from a branch fails when `origin/main` changed a file the branch also changes, because CI tests the branch merged with `main` and the hook's checks ran on a tree CI never sees. The refusal names the files and the fix:

```text
check-branch-skew: origin/main changed files that feat/12-thing also changes:

  src/lib.rs

The hook's checks ran on a tree CI will never test: CI tests this branch merged with main. Merge main, resolve,
run the checks again, then push:

  git merge origin/main
```

Run `git merge origin/main` from the repository root, resolve any conflict, run your checks again, and push. Success is the step printing `already contains origin/main`. Nothing changes offline, on `main`, or for a branch that already contains `origin/main`. A repository that spreads only `standardFiles` gets a hook step that calls a script it does not have: add the `toolingFiles` spread, or leave the builtin out with `options { without { "branch-skew" } }` in `scaffold.pkl`, which removes the script and the step on the next render. A repository whose `hk.pkl` does not import `.github/hk.shared.pkl` gets the script and no step; add `["branch-skew"] { check = "bash .github/scripts/check-branch-skew.sh" }` to its pre-push steps to use it. See [workflow-layer.md](workflow-layer.md#the-branch-skew-builtin).

Releases before 0.1.5 had two `upgrade` bugs, and they are on the known-bad list. If you are on 0.1.3 or earlier, the old runner moves only the `amends` line: edit the `Builtins.pkl` import to the new version by hand before the first `upgrade`. If you are on 0.1.2, 0.1.3 or 0.1.4, the render at the end of `upgrade` is refused for `mise.toml` (exit 3), because the old runner did not record its pin edit: read the refusal, check that the only difference is the runner pin, and run `render --force`.

**In the release that ships the main `ci` gate for `release-automerge`, `release-automerge.sh` and `release-automerge.yml` change.** The script refuses to merge the release pull request while the latest `ci` push run for the latest `main` commit is not completed successfully, and fails closed when `ci.yml` exists but has no run for that commit. The workflow grants the workflow token `actions: read` for it. A repository without a `ci.yml` workflow gets a notice in the run summary and skips the gate. `upgrade` re-renders both owned files and `check` exits 4 until the repository commits them; a repository that leaves `release-automerge` out gets nothing. A repository with a green `ci` on `main` sees no behaviour change; one whose `ci` is red stops auto-merging until it is fixed. See [workflow-layer.md](workflow-layer.md#wave-a-the-workflows-that-are-identical-in-all-four-repositories).

**In the release that ships the Renovate fixture exclusions, `.github/renovate.json5` turns Renovate off for archived material and test fixtures.** The rendered file gains a disabled package rule for `archive/**`, `**/fixtures/**`, `**/__fixtures__/**` and `**/testdata/**`, so Renovate stops updating manifests and workflows in test fixtures and archived material. `upgrade` re-renders the file and `check` exits 4 until the repository commits it; a repository that does not use Renovate gets nothing. A repository with other fixture folders adds them with a Preset that amends `.github/renovate.json5` ([presets.md](presets.md)); this repository's own paths are in `presets/renovate.pkl`.

**In the release that ships the release dry run, a repository with a binary gains `.github/workflows/release-dry-run.yml`, and its release pull request can fail on a build that never ran before.** `options.releaseDryRun` follows `binary`, so every repository with a binary gets the workflow on `upgrade`; `check` exits 4 until the repository commits it. On the release-please pull request (a head branch starting `release-please--`), and on no other pull request, a `plan` job runs `dist plan` and a build job builds each artifact it lists, on the runner the release uses, with `dist build --artifacts=local`. It publishes, attests and tags nothing, holds `contents: read` and no secret, and it takes the target list from `dist-workspace.toml`, so a target you add there is built with no change to the workflow. An ordinary pull request starts the workflow and skips both jobs. The first release pull request after the upgrade is the first time that build runs on a pull request, so a target that only builds on a tag shows up there instead of after the tag. What it needs: the `dist` profile in `Cargo.toml` that `dist init` adds, and a `dist-workspace.toml` in step with `release.yml`, which `dist-check.yml` already enforces. Success is the `Build ...` jobs of the release pull request all green. If one is red, open its log: a missing `cargo-zigbuild` or `dist` profile is named there, and the fix is the same as for a failing tag build. To leave the workflow out, set `releaseDryRun = false` in `options` of `scaffold.pkl`, and the next render deletes it; to leave it out with every cargo-dist file, set `binary = false`. See [workflow-layer.md](workflow-layer.md#the-release-dry-run) and [ADR-0056](adr/0056-dry-run-the-release-build-on-the-release-pull-request-in-every-repository-with-a-binary.md).

**In the release that ships the `agent-policy` Builtin, nothing changes until you opt in.** Set `agentPolicy = true` in `options` and render. Read `.scaffold/agent-policy.conf` and remove the paths and rules that would flag your ordinary work. Merge that pull request (it is not checked: the gate runs from the default branch), let `sync-labels` create `agent-policy-approved` (or create it by hand), confirm that the next pull request gets the `Agent Policy` status, and only then require it in the ruleset. To turn it off set `agentPolicy = false`, render, delete the policy file and remove the required check. See [workflow-layer.md](workflow-layer.md#the-agent-policy-builtin).

**In the release that ships the `/approve` command, nothing changes until you opt in ([#1083](https://github.com/pantheon-org/pantheon-scaffold/issues/1083)).** Set `agentPolicyCommand = true` beside `agentPolicy = true` in `options`, render and merge the pull request; the command works once the workflow is on the default branch. It needs the secret of `appPrivateKeySecret` and a `*` line in `CODEOWNERS`. To turn it off set `agentPolicyCommand = false` and render. See [workflow-layer.md](workflow-layer.md#the-agent-policy-builtin).

**In the release that ships #874, a repository with `issueReview` set gets `.github/scripts/issue-review-model.sh`.** `.github/workflows/repo-issue-review.yml` calls it to run the model. When every model refuses because of a usage limit, the run now ends green with a notice and the issue stays as filed, where it was red before; any other failure is still red. `upgrade` renders both files and `check` exits 4 until the repository commits them. A repository without `issueReview` sees no change. See [workflow-layer.md](workflow-layer.md#the-issue-review-builtin).

**In the release that ships the `codeql` Builtin, nothing changes until you opt in.** Set `codeql = true` in `options` and render to get `.github/workflows/codeql.yml` for a TypeScript, Python or Go repository. Before you do, check that code scanning is available: it is free on a public repository and needs GitHub Advanced Security on a private one, where the upload fails without it. Run `render`, commit the workflow, let it run once on `main`, and only then add a `code_scanning` rule to the ruleset to require it. To turn it off again set `codeql = false` and render. See [workflow-layer.md](workflow-layer.md#the-codeql-builtin).

**In the release that ships the betterleaks pre-commit step, `.github/hk.shared.pkl` gains a `betterleaks` step and `.mise.toml` pins `betterleaks` (a breaking change for a repository that keeps the `secrets` Builtin).** The step runs `betterleaks git --pre-commit --staged --redact --no-banner` on the staged diff (with `--config .betterleaks.toml` when that file exists), so a credential is caught before it is committed; a finding fails the commit. A machine without `betterleaks` is not blocked: the step prints `betterleaks is not installed, so the secret scan was skipped. Install it with: mise install` and passes. `upgrade` rewrites both owned files and `check` exits 4 until the repository commits them. Then run `mise install` to install the tool and record it in `mise.lock`. A false positive is allow-listed in `.betterleaks.toml`. To keep the CI scan and drop the local one, or to drop betterleaks altogether, set `secretScanners = new Listing { "kingfisher" }`, which also removes the betterleaks job, its scripts and the seed; to drop the whole scan, use `without { "secrets" }`. The default of `secretScanners` is both scanners, so a repository that sets nothing keeps `secret-scan.yml` byte for byte. See [workflow-layer.md](workflow-layer.md#the-secrets-builtin).

**In the release that ships #705, `.gitignore` gains four lines.** Every ecosystem's `.gitignore` ignores `.env`, `.env.keys` (the private keys of dotenvx), `*.local` and `hk.local.pkl` (hk's local override of `hk.pkl`). `upgrade` renders them; commit the change. A repository that kept its whole `.gitignore` as a Preset (`migrate --keep`) gets none of them: add the ones it wants to its Preset. One that amends the file with `Presets.amendFile` gets them and can drop the lines it now duplicates. An ignore rule does not untrack a file that is already committed and does not stop `git add -f`. `*.local` also matches `.env.local` and a `.local/` folder, and `.env` matches at any depth. A repository that commits an encrypted `.env`, as dotenvx allows, adds it with `git add -f` or puts `!.env` in an `amendFile` Preset.

**In the release that ships #704, `.plumber.yaml` gains two controls.** Every repository gets `containerImageMustNotUseForbiddenTags` (a container image on a mutable tag such as `latest`) and `pipelineMustNotUseDockerInDocker` (a Docker-in-Docker service). `check` reports `.plumber.yaml` as drifted until `render` writes it. At Plumber v0.7.37 their findings are Medium and High, so they never block under the default gate; with `plumberMinPoints` set they lower the score and can block. With `plumberComments` on, they appear in the rolling findings issue and the pull request comment. A third control, `securityJobsMustNotBeWeakened`, is Critical and stays off unless you set `plumberSecurityJobs = true`. A repository that kept its own `.plumber.yaml` as a Preset is not affected; before dropping that Preset, set `plumberSecurityJobs = true` if the file turned that control on.

**In the release that ships #754 (a breaking change), `.rumdl.toml` and `.github/renovate.json5` stop leaving out `archive/**`.** The package assumes no archive folder ([ADR-0063](adr/0063-retire-archive-and-cite-its-evidence-from-docs-evidence.md)). After the upgrade, rumdl lints the Markdown under an `archive/` folder, so `rumdl check .` and the hook can fail on findings there. Renovate also opens update pull requests for the manifests under it, which matters if the folder holds vendored code. A repository with no `archive/` folder sees no difference. `upgrade` re-renders both owned files and `check` exits 4 until the repository commits them. To keep the old behaviour, add a Preset that puts the entry back in both files, list it in `presets { }` and apply it to `files` (`PKG` is the package address of your `scaffold.pkl`, as in [presets.md](presets.md)):

```pkl
// presets/keep-archive.pkl
import "PKG#/GenFiles.pkl"
import "PKG#/Presets.pkl"

function apply(files: Mapping<String, GenFiles.GenFile>): Mapping<String, GenFiles.GenFile> =
  let (rumdl = Presets.amendFile(files, ".rumdl.toml", (f) -> (f) { content = f.content.replaceFirst("  \"CHANGELOG.md\",\n", "  \"CHANGELOG.md\",\n  \"archive/**\",\n") }))
    Presets.amendFile(rumdl, ".github/renovate.json5", (f) -> (f) { content = f.content.replaceFirst("        \"**/fixtures/**\",\n", "        \"archive/**\",\n        \"**/fixtures/**\",\n") })
```

Leave out the `.github/renovate.json5` part if the repository uses Dependabot. Success is `check` exiting 0 with `archive/**` back in both files.

### Upgrading from 0.4.x

Use this when your runner pin is `0.4.something` and sits in `mise.toml`. You can go straight to the newest release; the steps in between are not needed. The commands below write it as `NEWVERSION`.

These steps were run on a copy of `pantheon-agentic-harness-dev-kit` at 0.4.2, going to 0.13.0, with the release served from a local mirror and the attestation check replaced by a stub. So the download and the attestation were not exercised, and no GitHub Actions run was made.

Start in a clean checkout, on a new branch, with the old runner still installed (`mise x -- pantheon-scaffold --version` prints `0.4.` something).

1. **Add three settings** to `options` in `scaffold.pkl`, then commit. The 0.4 runner reads the new release before it moves a pin, and it cannot evaluate the parts that work these out by themselves.

   ```pkl
   ecosystem = "rust"          // or "typescript"; a repository with a `toolchain` is "rust"
   reviewBot = "coderabbit"    // keeps an existing .coderabbit.yaml; without that file use "pr-agent"
   updater = "dependabot"      // or "renovate"
   ```

   If a setting is missing, `upgrade` changes nothing and fails: `options.toolchain is set but options.ecosystem is "typescript"` means `ecosystem`, `Refusing to read resource prop:scaffold.coderabbitYaml` means `reviewBot`, and `prop:scaffold.renovateConfig` means `updater`.

2. **Run `mise x -- pantheon-scaffold upgrade NEWVERSION`.** It moves the pins and runs the new runner to render. With 0.13.0 the render refuses with exit 3 because the pin it just moved leaves `mise.toml` modified ([#1036](https://github.com/pantheon-org/pantheon-scaffold/issues/1036)); the pins stay moved. A release with that fix renders in one go.

3. **If the render was refused,** commit what `upgrade` changed (`git commit -am "chore: move the scaffold pins"`), then run `mise x -- pantheon-scaffold render scaffold.pkl`. Success is exit 0 with a `written` count. The config moves to `.scaffold/config.pkl`, and `deny.toml`, the release-please files and other tool configs move under `.github/`.

4. **Commit everything,** new files included (`git add -A`).

5. **Trim `mise.toml`.** Delete the `[tools]`, `[settings]`, `[env]` and `[hooks]` tables, which `.mise.toml` now owns. First copy any tool or setting of your own into `.mise/conf.d/`. Keep your `[tasks.*]`.

6. **Delete `.mise/conf.d/repo.toml`** if it lists no tool of your own: `git rm .mise/conf.d/repo.toml`.

7. **Replace `hk.pkl`** with the seeded one, as [One-off: `hk.pkl`](#one-off-hkpkl) says.

8. **Run `mise lock`,** then `mise x -- pantheon-scaffold check`, with no file name, because the config has moved. Success is exit 0. Commit, and open one pull request.

Also update your own documentation where it names `mise.toml` for tool versions, or the old workflow files (`rust-ci.yml` is now `ci-testing.yml`, `cargo-deny.yml` is `scan-cargo-deny.yml`). The weekly upgrade workflow cannot do this upgrade: its run fails and opens no pull request.

## Releasing with release-please

`release-please.yml` (or the name in `options.releaseWorkflowName`) keeps one release pull request up to date; what happens after you merge it depends on `options.releaseShape`.

| Shape | Who makes the GitHub Release | What the repository provides |
|---|---|---|
| `cargo-dist` (the default with `binary`) | cargo-dist, from its generated `release.yml`; release-please only opens the release pull request, and `tag-release.sh` tags the merged version and labels that pull request `autorelease: tagged` | `release-please-config.json` with `skip-github-release` |
| `published` (the default without `binary`) | release-please, as a published release | nothing more |
| `draft` | release-please makes the tag and a **draft** release; your own release workflow publishes the draft | a release workflow, named as below |

The `draft` shape renders `.github/scripts/publish-release.sh` and nothing that calls it, because how a repository builds its assets is its own. The contract for your release workflow: it runs on the tag push `v[0-9]*` that release-please's App token makes, builds and attests the assets into one folder (`DIST_DIR`, default `dist`), and then runs `bash .github/scripts/publish-release.sh` with `GH_TOKEN` (`contents: write`), `GH_REPO` and `TAG` in its environment and optionally `RELEASE_NOTES` for the text above the changelog. The script uploads the assets to the draft and publishes it as a pre-release; with no draft it creates the pre-release; with a published release it stops. The config needs `draft`, `force-tag-creation` and `include-component-in-tag: false`, which the seeded file has. `options.versionFile` adds `release-bump.yml`, which waits for a workflow whose `name:` is `release`; it needs the version in exactly one line `version = "x.y.z"` and the comment `x-release-please-version` on that line for release-please.

Seeded files are starters. Change them freely; the runner never rewrites a seed you edited, and replaces an unedited one only in the case of [ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md).

## Rolling back

Run these from the repository root, with an older release that exists (for example `0.4.2`); `check` exiting 0 is the success check.

```sh
mise x -- pantheon-scaffold upgrade OLDVERSION --force   # moves the pins; its render is refused, exit 3
mise x -- pantheon-scaffold render scaffold.pkl --force  # renders the older package
mise x -- pantheon-scaffold check scaffold.pkl
```

Going back across the release that moved the scaffold files under `.scaffold/` is different: revert the upgrade pull request instead, because an older runner cannot read `.scaffold/config.pkl`, and the revert puts back the old layout with the old pins.

Going back across 0.4.0 does not remove what the upgrade wrote: the seeded release-please files stay (delete them by hand if you do not want them), and the older `release-automerge.yml` returns with its unconditional Monday schedule.

Rolling back is two steps on purpose: the runner refuses to render an older package than the one that last rendered, and `upgrade` does not pass `--force` on, because that would also overwrite hand edits. A release that turns out to be bad is superseded by the next patch version and listed in `known-bad.json`. It is never deleted or re-published.

Going back across 0.2.0, to 0.1.9 or earlier, also undoes its three breaking changes. This order was proven on the published releases (0.2.0 back to 0.1.9):

1. Take `options` out of the `toolingFiles` and `workflowFiles` calls (`Builtins.toolingFiles(options)` becomes `Builtins.toolingFiles()`), and keep the file name `scaffold.pkl` for now.
2. Run `mise x -- pantheon-scaffold upgrade <older> --force`. It moves the pins and puts the older package in the `amends` line. Exit 3 is expected: the render it ends with is refused.
3. Rename the file back: `git mv scaffold.pkl pantheon.pkl`.
4. Run `mise install` so the older runner is installed, then that runner's `render pantheon.pkl --force` and `check pantheon.pkl`.

The older runner does not know contract version 2, so it needs the older package that step 2 put in place.

## Leaving: `detach`

Run these from the repository root. Success is each command exiting 0 and the commit holding the removed files; `git status` is then clean.

```sh
mise x -- pantheon-scaffold detach --dry-run
mise x -- pantheon-scaffold detach
git add -A && git commit -m "chore: detach from pantheon-scaffold"
```

It deletes the manifest and the runner's folders under `.pkl-gen/`, deletes the owned files the package marked for removal on detach (the consumer upgrade workflow), and keeps every other file as a plain file. A later render adopts files that still match. To undo a detach, `git revert` the commit: the manifest comes back, `check` passes and a render writes nothing.

## Tokens and secrets

Most rendered workflows use no secret: they use the built-in `GITHUB_TOKEN` with the permissions they declare. The ones that mint a short-lived token from a GitHub App are `pr-auto-rebase.yml`, `release-automerge.yml`, `release-please.yml`, `release-bump.yml` (when `versionFile` is set) and the consumer `repo-upgrade-scaffold.yml`, so that the tag, the pull requests and the merges they make start other workflows (a tag pushed with `GITHUB_TOKEN` would not start `release.yml`).

| For every workflow that mints the App token | You need |
|---|---|
| A GitHub App installed on the repository, with contents, pull-requests and workflows write | the App's private key, available to the repository as the secret `GH_APP_PRIVATE_KEY` |

**The App is an option.** The default is the organisation's `pantheon-ai-bot` App. A repository outside that organisation, or one with its own App,
points the workflows at it in `scaffold.pkl`:

| Option | Default | What it sets |
|---|---|---|
| `appName` | `pantheon-ai-bot` | The App's name in the mint step's name, in the header of each workflow that uses the token, and in the upgrade pull request's commit identity |
| `appClientId` | the org App's client id | The public client id the mint step passes, while `appClientIdSecret` is unset |
| `appClientIdSecret` | unset | The name of the secret that holds the client id. When set, the mint step reads it from there and `appClientId` is not written to the files |
| `appPrivateKeySecret` | `GH_APP_PRIVATE_KEY` | The name of the secret that holds the private key |
| `appCredentials` | `required` | `optional` adds the "not configured" guard below |

Without the key, a `required` job stops at the token step before it does anything. A repository whose App or secrets do not exist yet sets
`appCredentials = "optional"`: a job-level `env` value tests the secrets, because a step `if:` cannot read `secrets`, a first step says the App is not
configured, and every later step runs only when both exist, so the run ends green until they are set.

### Setting up the App and its secret

Do this when the organisation's `pantheon-ai-bot` App is not available to the repository (a repository outside the organisation, or one with
its own App). You need **admin** access to the repository and access to the App settings. If your organisation forbids creating Apps, ask an
organisation owner.

1. Create the App. Open [the GitHub Apps settings page](https://github.com/settings/apps) (for an organisation-owned App, open the
   organisation's **Settings** → **Developer settings** → **GitHub Apps** instead) and click **New GitHub App**. Give it a name, put the
   repository URL in **Homepage URL**, and turn **Webhook** off. Under **Permissions** → **Repository permissions**, set **Contents** to
   **Read and write**, **Pull requests** to **Read and write**, and **Workflows** to **Read and write** (without **Workflows**, a job
   that pushes a change to a workflow file is refused). Click **Create GitHub App**.
2. Generate a private key. On the App's page, scroll to **Private keys** and click **Generate a private key**. A `.pem` file downloads;
   GitHub does not show it again, so keep it until step 4 finishes.
3. Install the App on the repository. In the App's left sidebar, click **Install App**, choose the account that owns the repository, choose
   **Only select repositories**, pick the repository, and click **Install**.
4. Store the private key. Open the repository, then **Settings** → **Secrets and variables** → **Actions** → **New repository secret**.
   Name it `GH_APP_PRIVATE_KEY` and paste the whole contents of the `.pem` file, including the `-----BEGIN` and `-----END` lines. Click
   **Add secret**.

The client id is public. The default is the organisation App's, in `scaffold.pkl` as `appClientId`; a repository with its own App sets
`appName` and `appClientId`, or keeps the id in a secret and sets `appClientIdSecret` (the option table above).

Check it: open **Actions**, click **Auto-rebase PR branches** in the left sidebar, click **Run workflow**, and open the run. The step
named `Mint pantheon-ai-bot token` (or `Mint <your appName> token` if you changed `appName`) must succeed. A 401 or `Bad credentials`
there means the private key or the client id is wrong; a 404 on the repository means the App is not installed on it. A missing secret is
why a workflow stops at that step.

The private key does not expire. If it leaks, on the App page click **Revoke** beside the key, generate a new one, and replace the
secret's value; the workflows read the secret on their next run.

```pkl
options {
  appName = "all-lights-green"
  appClientIdSecret = "RELEASE_APP_CLIENT_ID"
  appPrivateKeySecret = "RELEASE_APP_PRIVATE_KEY"
  appCredentials = "optional"
}
```

`release.yml` itself is written by `cargo-dist`, not by the package, and has its own permissions. `release-dist-check.yml` only checks that it is current.

### Reading the live rulesets

`options.rulesets` renders a check that compares the files under `.github/rulesets/` with the live repository rulesets
([workflow-layer.md](workflow-layer.md#the-rulesets-builtin)). The REST rulesets endpoints need **Administration: read**, which the
default `GITHUB_TOKEN` cannot have and which a workflow's `permissions:` cannot grant, so the check reads a fine-grained personal access
token from the repository secret `RULESET_READ_TOKEN`.

The token is read by one job, on a `push` to `main`, the weekly schedule and a manual run, and by nothing else. It is read-only, it
gives no write access, and the workflow prints it nowhere. The workflow never runs on a pull request, so a pull request from a fork never
sees it and cannot change the comparison. Leaving the secret unset is supported: the job validates the files, says once that the live
comparison was skipped, and stays green.

#### 1. Create the token

You need an account that can read the repository's settings: for a repository in an organisation, a member with access to the
repository. Some organisations restrict fine-grained tokens or require an owner to approve them; if the form below is unavailable, ask an
organisation owner.

1. Sign in to GitHub and open your profile menu (your picture, top right), then **Settings**.
2. In the left sidebar, scroll to the bottom and click **Developer settings**.
3. Click **Personal access tokens**, then **Fine-grained tokens**, then **Generate new token**.
4. Fill in the form:
   - **Token name**: `scaffold rulesets read`, or any name you will recognise in six months.
   - **Expiration**: 30, 60 or 90 days, or a custom date. An expired token stops the live comparison; the workflow then warns and stays
     green. Choose the longest lifetime your policy allows and note the date somewhere you will see it.
   - **Resource owner**: the user or organisation that owns the repository. For an organisation, its policy must allow fine-grained
     tokens.
   - **Repository access**: **Only select repositories**, then choose the repository (for this repository,
     `pantheon-org/pantheon-scaffold`).
   - **Permissions**, then **Repository permissions**, find **Administration** and set it to **Read-only**. Add nothing else. Do not use
     **Organization permissions** for this: the rulesets API checks the repository permission.
5. Click **Generate token** and copy the value (it starts with `github_pat_`). GitHub shows it once, so store it somewhere safe until the
   next step finishes; if you lose it, generate a new token and repeat from step 4.

#### 2. Store it as the repository secret

1. Open the repository on GitHub and click **Settings** on the repository's own toolbar, not in your account settings.
2. In the left sidebar, under "Security", click **Secrets and variables**, then **Actions**.
3. Check that you are on the **Secrets** tab (not **Variables**), under **Repository secrets** (not an environment's secrets).
4. Click **New repository secret**.
5. Set **Name** to exactly `RULESET_READ_TOKEN`. The workflow reads that name; any other name is the same as no secret.
6. Paste the token into **Secret** and click **Add secret**. The value cannot be read back afterwards; to change it, replace the secret
   with a new token.

#### 3. Check that it works

1. Open the **Actions** tab and click **Repository rulesets** in the left sidebar.
2. Click **Run workflow**, leave the branch as `main`, and click **Run workflow**.
3. Open the run and its `rulesets` job. A working token prints a notice such as
   `2 ruleset file(s) checked: 2 match the live rulesets, 0 differ, 0 are not applied, 0 are not a ruleset`, and the run's summary has a
   row for each file under `.github/rulesets/`.
4. If the log says `cannot check the live rulesets: the RULESET_READ_TOKEN secret is not set`, the secret is missing or its name is not
   exactly `RULESET_READ_TOKEN`.

#### 4. When the comparison stops working

The job never fails the run: a problem is a `::warning::` line and a row in the step summary, and the rest of the check still runs. The
common causes:

- **The token expired.** Create a new token as in step 1 and replace the secret's value as in step 2. Nothing else changes.
- **`gh api ... failed` with a 403 or a 404.** The token lacks **Administration: read**, is scoped to another repository, or belongs to
  an account that cannot read this one. Edit the token's permissions and repository access, or create a new token.
- **The organisation does not allow fine-grained tokens.** Ask an organisation owner to allow them or to create the token for the
  repository.
- **No secret at all.** That is supported: the files are validated and the live comparison is skipped with one warning.

## What the package does not do

- It does not watch the repository's security settings. `settings check` compares them when a person runs it, `settings apply` turns on only the four it knows, and neither turns one off. Dependabot security updates and code scanning are not among them.
- It does not write `release.yml` (it checks it, with `binary`).
- It does not manage your source, your `Cargo.toml` or your branch rules. `options.rulesets` compares the files you keep under
  `.github/rulesets/` with the live rulesets and only warns: applying a ruleset stays a change in the repository's settings.
- It does not give you a second reviewer. Security approval of the release workflow is not obtained, and the Phase 7 sign-off is not independent: [proof-report-0.1.3.md](evidence.md#release-proof), [security-dossier-0.1.5.md](evidence.md#release-proof).
- It has no runner for Intel Macs, Windows or musl Linux.

## Every claim, and where it is shown

A claim in this guide, and the test or the proof line that shows it. A path is a file in this repository. "Report" is [proof-report-0.1.3.md](evidence.md#release-proof), with the wave named.

| Claim | Shown by |
|---|---|
| mise installs the runner with checksums and provenance enforced, and a mismatch fails | `release.yml` job "Verify the published release" (three platforms); Report, wave B (real releases installed with checksums and provenance enforced) |
| Without `lockfile_platforms` the lock names a wrong file for a platform with no runner, and `upgrade` refuses it | `crates/scaffold-core/src/lockcheck.rs`, `crates/scaffold-core/src/upgrade.rs` (lock cases), [runner-install.md](runner-install.md) |
| The package is loaded through its URI and checksum | `crates/scaffold-package-tests/tests/package_uri.rs`; Report, wave A |
| The first render refuses existing files that differ, and `--force` takes the package's | `crates/scaffold-core/src/apply.rs` (its first-adoption tests); Report, wave A ("the first render without `--force`") |
| Owned, seeded and external files behave as the table says | `crates/scaffold-core/src/apply.rs`, [runner-safety.md](runner-safety.md) |
| A repeat render writes 0 files, and `check` passes after a render | `crates/scaffold-core/src/check.rs`, `crates/scaffold-core/src/apply.rs` (`a_second_run_changes_nothing`); Report, wave D (benefit test: "check", "second render") |
| `check` writes nothing and exits 4 on drift; it runs on pull requests in CI | `crates/scaffold-core/src/check.rs`, `crates/scaffold-package-tests/tests/consumer_check.rs`, [check-in-ci.md](check-in-ci.md) |
| Workflows keep their triggers, permissions and `run:` scripts when re-rendered | `crates/scaffold-core/src/equality.rs` (its tests), `crates/scaffold-package-tests/tests/workflows_a.rs`, `crates/scaffold-package-tests/tests/workflows_b.rs`, `crates/scaffold-package-tests/tests/workflows_c.rs`; Report, wave A (zero uncategorised differences) |
| Each option adds and removes exactly the files listed | `crates/scaffold-package-tests/tests/phase5_toggles.rs`, [feature-toggles.md](feature-toggles.md); Report, wave A (the four repositories cover the variants) |
| A toggle that needs a name stops with an error naming the option | `crates/scaffold-package-tests/tests/phase5_toggles.rs` |
| The render changes a real repository only in the ways listed | Report, wave A (every difference categorised, none uncategorised) and the sample check ([sample-check-0.1.5.md](evidence.md#release-proof), 19 of 19 confirmed) |
| The first-time setup works as written: install, checksum, `scaffold.pkl`, dry run, render, `check`, a second render that writes 0 files, and the rendered tree builds and passes its tests | Report, Phase 8 wave E (every step of this guide run on a scratch clone of `pantheon-adr`: 188 tests passed, 0 failed), [`archive/proof/scripts/proof-adoption.ts`](evidence.md#release-proof) |
| `mise.toml` changes by about ten lines added and four removed | [`archive/proof/scripts/proof-categories.ts`](evidence.md#release-proof) (the rule), Report, wave A |
| The `hk.pkl` migration keeps the hook results | `crates/scaffold-package-tests/tests/hk.rs`, `crates/scaffold-package-tests/tests/tooling.rs`; Report, wave A (`hk check --all` the same before and after) |
| `rumdl` findings exist before and after, unchanged by the render (except MD041 on the pull request template, from 0.1.9) | Report, wave A (findings per repository) |
| The runner deletes only from a clean tracked tree, and only tracked files | `crates/scaffold-core/src/guard.rs`, [runner-safety.md](runner-safety.md) |
| `upgrade` verifies the attestation, moves the amends line, every import and the pin, and puts everything back if mise fails | `crates/scaffold-core/src/upgrade.rs`, `crates/scaffold-cli/tests/upgrade.rs`; Report, wave B and wave D |
| `upgrade` of a repository that renders `mise.toml` succeeds without `--force` | `crates/scaffold-core/src/upgrade.rs` (its `mise.toml` and manifest cases); Report, wave D (0.1.3 to 0.1.5, exit 0, both clones) |
| Rolling back is two steps and ends byte for byte at the old render | Report, wave B ("pin-back"), [runner-upgrade.md](runner-upgrade.md) |
| `settings check` never reports a match it could not verify, and `settings apply` changes nothing without `--write` and turns nothing off | `crates/scaffold-core/src/settings/tests.rs`, `crates/scaffold-cli/tests/settings.rs` (against a fake `gh`; not run against GitHub in CI) |
| `detach` keeps every file, and a `git revert` restores the management | `crates/scaffold-core/src/detach.rs`; Report, wave B ("detach, then a git revert") |
| A known-bad version produces a warning, and a refusal with `--strict` | `crates/scaffold-core/src/knownbad.rs` and `crates/scaffold-core/src/preflight.rs` (their tests), [runner-lifecycle.md](runner-lifecycle.md) |
| Releases 0.1.0 to 0.1.4, and 0.5.0, are on the known-bad list | `known-bad.json`, which `crates/scaffold-core/src/knownbad.rs` compiles in as the bundled list |
| Three workflows need the App key secret; the others use only `GITHUB_TOKEN` | [security-dossier-0.1.5.md](evidence.md#release-proof) (the workflow table); Report, wave C (the three fail closed with a bad key) |
| `release.yml` is not rendered; `release-dist-check.yml` checks it | `crates/scaffold-package-tests/tests/phase5_dist.rs`, [feature-toggles.md](feature-toggles.md) (wave D) |
| A release is built, attested and verified on three platforms before it is published | `crates/scaffold-package-tests/tests/release_workflow.rs`, [release-process.md](release-process.md) |
| A pre-release is promoted only after its guards pass, and the guards are tested | `crates/scaffold-release/src/promote.rs` (its tests in `promote/tests.rs`), `crates/scaffold-package-tests/tests/promote_workflow.rs`, the dry run of the promote workflow on v0.1.5 (Actions run 42625442636) |
