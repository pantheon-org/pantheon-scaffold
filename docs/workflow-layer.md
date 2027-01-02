# The workflow layer

Workflows the four Rust repositories share, rendered from typed pkl by the builtins in `pkl/Builtins/`. Phase 4 of the plan. This page grows wave by wave: wave A is here.

## Where the builtins live

`pkl/Builtins.pkl` is the API: every function a repository's scaffold config calls (`standardWorkflows`, `standardFiles`, `rustCi`, `plumber` and the rest) is defined there, and each is one line that calls into a folder.

| Path | What it holds |
|---|---|
| `pkl/Builtins/<name>/Builtin.pkl` | One builtin: its workflow function (`workflow`) and the slices of the file aggregators it feeds (`baseFiles`, `toolingFiles`, `workflowFiles`, `analysisFiles`, `verbatimFiles`, `parameterisedFiles`), or `files` for a builtin that renders only files (`mise`, `hk`). |
| `pkl/Builtins/<name>/assets/` | The verbatim files and templates that builtin reads, found with `read("assets/...")` from its own module. Each asset has exactly one copy. |
| `pkl/Builtins/<name>/tests/` | The builtin's own tests: the bats tests of the Shell scripts it ships (`tests/shell/README.md`) and the black-box Cucumber features that cover it alone, discovered by `crates/scaffold-features`. Neither renders into a consumer repository, and `pkl/PklProject` excludes every `tests/` folder from the package zip. Features shared by several builtins live in `features/`. |
| `pkl/Builtins/Shared.pkl` | The steps and values several builtins use (`checkout`, `mainTriggers`, `mintToken` and others), Internal: not part of the API, and not for Presets. |
| `pkl/Presence.pkl` | The `Present` class, which says which builtins are present: the registry of builtin names, the table of hard requirements behind `options.without`, the tool owners, and the `present` and `tools` mappings a template reads. A class-as-a-function whose input is `without`. |
| `pkl/Steps.pkl`, `pkl/Jobs.pkl`, `pkl/Workflows.pkl`, `pkl/GenFiles.pkl` | One module each, named in the plural and holding the singular class (`Steps.Step`, `Jobs.Job`, `Workflows.Workflow`, `GenFiles.GenFile`), as a class-as-a-function: the typed keys are the inputs, `fixed` properties and methods are the outputs (`rendered`, `pins`, `amendStep`, `amendJob`, `entry`, `withContext`). `import "Steps.pkl"` and `new Steps.Step { }`. |

The folder is named after the builtin's key in `standardWorkflows` (`rust-ci`, `conventional-commits`), or after the tool for a builtin that renders only files (`rumdl`, `claude-settings`, `gitignore`). The aggregators in `Builtins.pkl` spread each folder's slice in a fixed order, which is the order the files and keys render in. `options.without` leaves builtins out: each aggregator builds a `Present` value from it and skips a builtin that is left out ([adopting.md](adopting.md#leaving-builtins-out-optionswithout)). A module never calls back into `Builtins.pkl`: when a builtin needs something from another (`dependabot` and `renovate` need the workflow names), the facade passes it in as an argument.

## File names and workflow names

`pkl/WorkflowNames.pkl` is the one table of the file and `name:` of every workflow ([ADR-0084](adr/0084-group-the-workflow-files-and-names-by-purpose.md)). Both start with one of five groups, so the folder and the Actions sidebar sort by purpose: `ci-rust.yml` is `CI: Rust`, `scan-cargo-deny.yml` is `Scan: cargo-deny`. The groups are `CI`, `PR`, `Release`, `Scan` and `Repo`; `release.yml` keeps its name. The key of a workflow (`workflows["rust-ci"]`) and its job names did not change. A new workflow needs an entry in the table, and its Builtin sets `name` and `packageKey` from it. A workflow of the repository's own keeps its key as its file name.

## Changed-path policy

Every rendered workflow either has a changed-path policy or says in its header why it runs on every change ([ADR-0047](adr/0047-gate-required-checks-at-the-job-level-on-changed-paths.md)). The rule that makes the difference is required status checks: a workflow skipped by `on.pull_request.paths` creates no check run, so a required check whose workflow is filtered never reports and the pull request waits forever. A job skipped by a job-level `if:` still reports `skipped` and does not block.

| How it is gated | Workflows | What runs |
|---|---|---|
| Job-level classifier | `rust-ci` (`rust`, `deps`), `cargo-deny` (`rust`, `deps`), `zizmor` (`workflows`), `agnix` (`skills`), `aislop` (`code`), `plumber` (`workflows`), `scaffold-check` (`code`), `inline-scripts` (`workflows`) | The workflow keeps its pull-request trigger. Its `changes` job runs `.github/scripts/changed-paths.sh` on the diff, and each tool job has `needs: changes` and an `if:` over its categories; an existing `if:` is kept in brackets. The job still reports when skipped, so it can be a required check |
| Workflow `paths` filter | `commit-types`, `audit-skill`, `dist-check`, `sync-labels` | The workflow itself runs only for its paths; none of these is meant to be a required check |
| Every change, stated in the header | `conventional-commits`, `pr-issue`, `no-cache-files`, `conflict-markers`, `file-size`, `shell-scripts`, `agent-policy`, `actions-lock`, `agent-docs`, `secret-scan`, `pr-agent`, `mise-ci`, `pages` | The header says why the check must see every change (the diff does not narrow it, any file can carry a secret, a cache folder or a conflict marker, the description is the check, or the package cannot know the inputs) |

The classifier writes the categories `docs`, `code`, `rust`, `pkl`, `workflows`, `skills`, `deps`, `release` and `scripts` to `$GITHUB_OUTPUT`, plus this repository's own outputs (`package`, `features`, `baseline`, `binary`, `consumer`, `not_doing`, `cli_reference`, `mutation`). A documentation-only diff (`**/*.md`, `docs/**` and the files that only describe the project) sets `docs` and leaves `code` and every area category false, so it runs the title check and documentation checks and nothing that compiles, scans or renders. A change to `.github/workflows/`, `.github/scripts/` or `.github/actions/` turns every category on, so the pipeline proves itself. `docs`, `code` and the area categories are computed from the files git reports against the pull request base or push `before`; an empty or all-zero base reads every tracked file.

This repository is the exception for its own `ci-testing.yml`: `presets/rust-ci.pkl` adds `docs` to that workflow's categories, so `Build, test, lint`, `Inline Scripts` and `Scaffold check` run on a documentation-only change too. Its tests read `AGENTS.md`, the agent rules and skills, and pages and data under `docs/`, so such a change can break them. A consumer's workflow skips these jobs as described above.

A merged recipe (`analysis`, `testing`) has one `changes` job gated on the union of the path sets of its present jobs; leaving a job out with `options.without` narrows the union. `options.alwaysRun` names workflow keys (by file name without `.yml`) whose policy is turned off: a gated workflow loses its `changes` job and job `if:`, a path-filtered workflow loses its `paths`, and a merged recipe is named `analysis` or `testing` rather than a tool inside it. A name that is not path-gated, or one listed twice, stops the render with an error. The script is rendered through `Builtins.baseFiles(options)` as `.github/scripts/changed-paths.sh`.

`check` keeps the rendered workflows on these triggers and gates. `crates/scaffold-package-tests/tests/workflow_path_policy.rs` renders every workflow and asserts that each pull-request workflow has one of the three policies, that none of the required workflows uses `on.pull_request.paths`, that each gated job uses its tool's categories, that `alwaysRun` removes the policy and that a merged recipe unions and narrows its categories. `tests/shell/changed-paths.bats` has a scratch-repository case for each category, and `features/path-policy.feature` covers a documentation-only and a pkl-only change and the opt-out through the runner. The `rulesets` script and `doctor` warn about any required context in `.github/rulesets/*.json` whose workflow is path-filtered, naming the workflow file and the `options.alwaysRun` line that fixes it ([`.github/rulesets/README.md`](../.github/rulesets/README.md)).

## Wave A: the workflows that are identical in all four repositories

| Builtin | Renders | Config file it uses |
|---|---|---|
| `Builtins.plumber(options)` | `.github/workflows/scan-plumber.yml` | `.github/plumber.yaml` |
| `Builtins.syncLabels(options)` | `.github/workflows/repo-sync-labels.yml` | `.github/labels.txt`, `.github/labels.retired.txt` |
| `Builtins.prAutoRebase(options)` | `.github/workflows/pr-auto-rebase.yml` | none |
| `Builtins.prConflictLabel()` | `.github/workflows/pr-conflict-label.yml` | `.github/labels.txt` gains the `conflict` line ([below](#the-pr-conflict-label-builtin)) |
| `Builtins.releaseAutomerge(options)` | `.github/workflows/release-automerge.yml` | `.github/release-please-config.json`, read to decide which files a release pull request may change ([release-process.md](release-process.md)) |
| `Builtins.commitTypes(options)` | `.github/workflows/ci-commit-types.yml` | `.github/commit-types.txt` |
| `Builtins.conventionalCommits(options)` | `.github/workflows/pr-conventional-commits.yml` | none |

In `pr-conventional-commits.yml` a newer run cancels an older one on a person's pull request, whose title may have changed, but never on a bot's. release-please pushes its branch and edits the description at once, which starts two runs; a cancelled run stays on the commit, and GitHub counts it for the required check when its check suite is the newer one, so a release pull request with a valid title was blocked (#1155). This is a deliberate difference from the `pantheon-adr` workflow, and [`pr-issue`](#the-pr-issue-builtin) has the same condition.

`Builtins.releaseAutomerge` also brings `release-command.yml` (the `/pause`, `/resume` and `/release` comments on the release pull request) and `release-hold.yml` (the `Release hold` check), described in [release-process.md](release-process.md) ([ADR-0092](adr/0092-hold-and-force-a-release-from-comments-on-the-release-pull-request.md)).

`release-automerge.sh` also refuses to merge the release pull request while the latest push run of a CI workflow for the latest `main` commit is not completed successfully (#523, [#1062](https://github.com/pantheon-org/pantheon-scaffold/issues/1062)). The CI workflows are the repository's own `ci.yml` and the build and test workflows the package renders: `ci-testing.yml`, or `ci-rust.yml` and `ci-inline-scripts.yml` in the split layout, `ci-mise.yml` and `ci-bdd.yml`. Only those on that commit are read, and each of them has to be green; a run in which no job ran does not count. A repository with none of them gets a notice in the run summary that names the files it looked for, and skips that gate. The script reads the file list, Actions runs and commits with the workflow token, which the job grants `actions: read`.

It merges a release pull request only when every file it changes is a release file: the manifest, each package's changelog and `extra-files`, the `version-file` of a `simple` package, and the files of the package's release type that the workflow passes in `RELEASE_TYPE_FILES`. The workflow passes `rust` (`Cargo.toml`, `Cargo.lock`) for the Rust ecosystem (#348) and `node` (`package.json`, `package-lock.json`, `npm-shrinkwrap.json` and `samples/package.json` in the package, `changelog.json` at the repository root: the files release-please 17's node strategy writes when they exist) when `options.seedReleaseType` is `node` (#657), and nothing else. A repository on another type, or on `node` without that option, has its Monday merge refused, naming the type; a repository that keeps its own `node` config sets `seedReleaseType = "node"` to get the files (the kept seed itself does not change).

`Builtins.workflowFiles(options)` renders the four config files, `.github/labels.retired.txt` and `.github/pull_request_template.md`, byte for byte from `pantheon-adr` at `1e2fd46` apart from the labels documented below and the template's issue line (`Closes #` with a comment naming [the Refs rule](#the-refs-rule-enforce-warn-off), where `pantheon-adr` has `Refs #`), and the `issue-forms` builtin's five forms plus `config.yml` (see [the issue-forms Builtin](#the-issue-forms-builtin)). A repository that is not Rust gets generic variants of `.github/pull_request_template.md`, `.github/labels.txt` and `.github/plumber.yaml` instead: they carry no cargo command, `rust` label, cargo-dist or rustup source. The scripts these workflows call stay in `Builtins.toolingFiles()` (phase 3).

## The pr-conflict-label Builtin

GitHub's pull request list does not show a merge conflict, and its search has no filter for one, so a person had to open each pull request to learn it could not merge. `pr-auto-rebase` rebases the branches that are only behind `main`; a pull request it cannot rebase is the conflicting one, and that showed only as a warning inside a run. `Builtins.prConflictLabel()` renders `.github/workflows/pr-conflict-label.yml` and `.github/scripts/label-conflicts.sh`, and `sync-labels` creates the `conflict` label from `.github/labels.txt`.

- It runs on a push to `main` (a merge is what creates a conflict), on `pull_request` `opened`, `reopened` and `synchronize` (a push to the branch is what resolves one) and on `workflow_dispatch`.
- For each open pull request the script reads `mergeable` from the REST API: `false` adds the label, `true` removes it, and `null` (GitHub has not computed it yet) is asked again up to `RETRIES` times (6), `RETRY_SLEEP` seconds apart (5), then left as it is.
- It uses the built-in `GITHUB_TOKEN` with `issues: write` and `pull-requests: write`, so no App is needed. A pull request from a fork has a read-only token and is skipped.
- The list filter is `label:conflict` in the pull request search. It does not rebase, comment or block a merge.

Every Builtin is on by default, so `render` and `upgrade` add the three files to a consumer, `check` keeps them, and `options.without { "pr-conflict-label" }` leaves them out, `labels.txt` line included.

## The mise-ci Builtin

`rust-ci` runs cargo, so a repository whose gates are mise tasks had no CI Builtin. `Builtins.miseCi(options)` is the counterpart for any language: it renders `.github/workflows/ci-mise.yml`, one job for each entry of `options.miseTasks`, and the job id and name are the task name, so a ruleset can require each check by name.

| Option | What it does |
|---|---|
| `miseTasks` | The tasks, in order. Each is a `name` plus `token` (pass `github.token` as `GH_TOKEN`, for a task such as plumber) and `pullRequest` (run on pull requests only, as `mise run <task> "origin/<base>"`, for mutation testing). |
| `miseInstallTask` | The task each job runs before its own task (`mise run <install>`). Null, no install step. |
| `miseFetchDepth` | The checkout's commit count. 0 takes the whole history, for a task that reads it (`git describe`); a `pullRequest` task always takes the whole history. |

Each job trusts the repository for mise (`MISE_TRUSTED_CONFIG_PATHS`), installs the pinned tools with `mise-action` at the version in `Tools.pkl`, and passes `GITHUB_TOKEN` to the action, so mise's downloads do not hit the anonymous rate limit. The job token reaches a task only when the task flags `token`. A task name is also a GitHub job id, so it is checked at render time (letters, digits, `-` and `_`, starting with a letter or `_`), and `options.miseTasks` set while `"mise-ci"` is left out with `options.without` is an error.

The builtin renders nothing until `miseTasks` lists a task. It is not part of the merged `testing` recipe: its jobs come from the repository's own tasks, while the recipe merges the checks every repository has. A Rust repository can keep `rust-ci` and add `mise-ci` beside it.

Checked by `crates/scaffold-package-tests/tests/mise_ci.rs` (the workflow's jobs, names, token, base-ref path, install step, pins and option errors, and `actionlint`) and `pkl/Builtins/mise-ci/tests/mise-ci.feature` (the same through the runner).

## The Plumber score gate

By default only a Critical finding blocks a pull request: the Plumber action runs with `soft-fail` and `continue-on-error`, which switch off its own score gate and keep a transient scan error from failing the job, and a second step reads `results.json` and fails on a Critical finding. `options.plumberMinPoints` (null by default) is for a repository that wants a score under a minimum to block as well. It takes a whole number from 0 to 100 and turns the action's own gate back on: the step gets `min-points` and `soft-fail: 'false'`, and loses `continue-on-error`, because that would hide the failure of the gate it switches on. The Critical step stays, since a Critical finding can leave the score above a minimum below 100.

Two things follow from it, and the header of `scan-plumber.yml` says both: a transient scan error now fails the job too (the action's runtime errors fail even with the score gate satisfied), and `Builtins.plumber` takes `options`, so a `scaffold.pkl` that calls `Builtins.plumber()` by hand calls `Builtins.plumber(options)`. The job id, job name and permissions are the same either way, so the required status check keeps its name, and the merged `analysis` layout carries the gate too. A minimum outside 0 to 100, or one set while `options.without` leaves out `plumber`, stops the render with an error that names the option.

Checked by `crates/scaffold-package-tests/tests/plumber_gate.rs` (the default is unchanged, the step with the gate on, the Critical step, the header, the unchanged job, the ends of the range, the merged layout, the option errors and `actionlint`) and by `pkl/Builtins/plumber/tests/plumber-gate.feature`.

## The Plumber findings issue and comment

The gate blocks only a Critical finding, and the rest stays in the Security tab as Code Scanning alerts, which nobody opens during a review. `options.plumberComments` (`true` by default) shows those findings in two more places, as `tekhne` did before the Builtin was ported. The severity model is unchanged: nothing here blocks, and every new step is `continue-on-error`.

| Where | When | What |
|---|---|---|
| One rolling issue, `Plumber findings (High, Medium, Low)` | a push to `main` and the weekly schedule, both of which scan the state of `main`; never a pull request, so concurrent pull requests do not fight over one issue | a table of the High, Medium and Low controls with their counts. Refreshed when the body changed, closed when no such finding is left |
| One comment, `## Plumber`, per pull request, only with `checksSummary = false` (otherwise the same text goes to the job summary, see [the checks notice](#the-reporting-recipe)) | a pull request from the same repository, not from Dependabot | the counts by severity, whether a Critical finding blocks, and the controls (at most 25). Found by its author (`github-actions[bot]`) and heading, and updated in place by the pinned `find-comment` and `create-or-update-comment` actions |
| A notice | a pull request from a fork or from Dependabot, whose `GITHUB_TOKEN` is read-only | the job says why there is no comment; the findings are in the Security tab |

The steps run after a failed Critical gate (`!cancelled()`), which is when the comment matters most. The job gains `issues: write` and `pull-requests: write` and renders two scripts through `Builtins.toolingFiles(options)`, because the `run:` limit is 15 lines ([ci-scripts.md](../.agents/rules/ci-scripts.md)): `.github/scripts/plumber-file-issues.sh` and `.github/scripts/plumber-assemble-comment.sh`. `plumberComments = false` renders neither, and the job is what it was.

The scripts are new code, not a copy of the `skill-quality-auditor` ones; where those had a gap, they do this instead:

- A missing or unreadable `results.json` is a warning and a clean exit, as the Critical gate treats it. Nothing is filed or closed on a transient scan error, and the comment says that there is no report instead of keeping the findings of an earlier run.
- The issue is found by its exact title, a marker in its body and a bot author, from `gh issue list --state all`, never by search (which lags, does not index HTML comments reliably and can be hijacked by a person who types the title). The comment is found by author and heading, so a comment that quotes the heading cannot be taken over.
- A manual close is respected. The marker holds a fingerprint of the set of controls (severity and code, not the counts). A person closes the issue and the next run leaves it closed while the controls are the same; a new control files a new issue. An issue the script closed is marked `none` first, so findings that come back always get a new one.
- Only controls whose code is a plain identifier reach a table cell, so a `|`, a mention or markup in a report cannot break the table or notify anyone. The issue lists at most 200 controls and the comment 25.
- Dependabot and fork pull requests get a notice instead of a 403 under `always()`.

What the scripts read from `results.json` is `.plumberScore.counts` (`critical`, `high`, `medium`, `low`) and `.plumberScore.codeLosses` (`code`, `severity`, `count`), the same fields the Critical gate reads. The report has no per-finding file or line that the scripts rely on, so the issue and the comment name the control and link to the Code Scanning alerts for the location. The format of the report is not documented by Plumber, so re-check these fields when `Pins.plumber` moves.

Checked by `crates/scaffold-package-tests/tests/plumber_comments.rs` (the job, the steps and their guards, the option off, the merged layout, the 15-line limit, `actionlint`, and both scripts run against a fake `gh`) and by `pkl/Builtins/plumber/tests/plumber-comments.feature`. The fixtures that are compared with the pantheon-adr files set `plumberComments = false`.

## The Plumber controls

`.github/plumber.yaml` has no `extends: plumber:default`, so Plumber reads it as the whole configuration and skips any control it does not list. Besides the controls ported from `tekhne`, it lists two for every repository and a third on request (#704). The severities are Plumber's, at the pinned v0.7.37; reread them when `Pins.plumber` moves.

| Control | Finding | Severity | Blocks under the default gate | Blocks under `plumberMinPoints` |
|---|---|---|---|---|
| `containerImageMustNotUseForbiddenTags` | ISSUE-102: a container image on `latest`, `dev`, `development`, `staging`, `main` or `master` | Medium | no | can, by lowering the score |
| `pipelineMustNotUseDockerInDocker` | ISSUE-412 and ISSUE-413: a Docker-in-Docker service, and one with an insecure daemon | High | no | can, by lowering the score |
| `securityJobsMustNotBeWeakened`, only with `options.plumberSecurityJobs` | ISSUE-410: a security job allowed to fail | Critical | yes | yes |

`containerImagesMustBePinnedByDigest` stays `false`: Plumber's reference turns it on, which flags every image not pinned by digest (ISSUE-103, High). The forbidden tags and the security-job patterns are Plumber's own reference values, in `pkl/Values.pkl`.

On GitHub, Plumber maps only a job-level `continue-on-error: true` onto ISSUE-410; it reads no `when` or `rules` there. It checks the job's `<workflow>/<job id>` name against the patterns (`*scan*`, `*-audit`, `*codeql*` and the rest), so `secret-scan/betterleaks` is a security job. No workflow this package renders has a job-level `continue-on-error`, and a step-level one does not count. A repository's own workflow can have one, which is why `plumberSecurityJobs` is `false` by default: turning it on can block pull requests at once. With it on, a later job-level `continue-on-error` on a security-named job blocks too. To undo it, set the option to `false` and render. This repository turns it on. Setting it while `options.without` leaves out `plumber` stops the render with an error that names the option.

Checked by `crates/scaffold-package-tests/tests/plumber_controls.rs` (the default blocks for both ecosystems, the option, the option with the score gate, and the option errors) and by `pkl/Builtins/plumber/tests/plumber-security-jobs.feature`.

## The pages Builtin

`Builtins.pages(options)` renders `.github/workflows/repo-pages.yml` for a repository that builds a static site and publishes it to GitHub Pages. It renders nothing until `options.pages` is set to a `Pages` value, or `options.astroSite` is set ([site.md](site.md)).

| Option | Default | What it does |
|---|---|---|
| `buildTask` | `"build"`, or `"site:build"` with `astroSite` | the mise task that builds the site (`mise run <buildTask>`). Set it and the site is your own: the two defaults below are then the ones without `astroSite`. |
| `installTask` | unset, or `"site:install"` with `astroSite` | the mise task run before the build (`mise run <installTask>`), for the dependencies the build needs. Unset, no install step. |
| `artifactPath` | `"public"`, or `"site/dist"` with `astroSite` | the folder the build writes, handed to `upload-pages-artifact` as `path`. The rendered `.gitignore` ignores it, unless the ecosystem's list already does (`dist/`). |
| `deploy` | `"dispatch"` | `"dispatch"`: deploy only when the workflow is started by hand on `main`; `"push"`: deploy on every push to `main`. With `"push"`, a run started by hand builds the site and does not publish it. |
| `needs` | empty | the job ids of the same workflow that the build waits for. Empty, the build waits for nothing. |

The workflow runs on every pull request, every push to `main`, and by hand. The build job checks out the whole history, installs the pinned tools with `mise-action` at the version in `Tools.pkl`, runs the install task when it is set, then the build task. It configures and uploads the site only when the deploy runs, so a pull request builds without touching Pages storage. The deploy job needs the build, and only it holds `pages: write` and `id-token: write`, behind the `github-pages` environment whose `url` is the deployment step's `page_url`.

`needs` names jobs in the same workflow. A job another workflow file renders is not in `repo-pages.yml`, so a repository that wants the site built only after its gates adds a gate job to `repo-pages.yml` with a [Preset](presets.md) and lists its id here. The workflow key is `pages`, and `options.without` leaves the builtin out; a `pages` value with `"pages"` left out is an error, as it is for `miseTasks` and `mise-ci`.

Three pins are new in `Pins.pkl`: `actions/configure-pages` v6.0.0, `actions/upload-pages-artifact` v5.0.0 and `actions/deploy-pages` v5.0.1, each the commit of a release tag, so `update-pins` keeps them current.

Checked by `crates/scaffold-package-tests/tests/pages.rs` (the workflow's jobs, triggers, deploy conditions, permissions, environment, artifact path, `needs`, pins and option errors, and `actionlint`) and `pkl/Builtins/pages/tests/pages.feature` (the same through the runner).

## The astro-site Builtin

`options.astroSite` (unset by default) renders a documentation site built from the repository's own Markdown: six files in `site/`, three mise tasks, and the `pages` workflow above set to build and publish it. Every pull request then builds the site, so a broken link fails before a merge. [site.md](site.md) says how to switch it on, publish it and change it. `options.without` with `"astro-site"` while the option is set is an error; leaving out `"pages"` keeps the site and renders no workflow.

## The rulesets Builtin

The rulesets are kept as importable files under `.github/rulesets/` and applied by hand ([README](../.github/rulesets/README.md)); nothing notices when one is not imported or when the live ruleset stops matching its file. `options.rulesets` (`false` by default) renders `.github/workflows/repo-rulesets.yml` and `.github/scripts/check-rulesets.sh`, which compares every `*.json` in that folder with the live rulesets and warns about each difference. A consumer that does not opt in gets no workflow, no script and no new secret.

| Part | What it does |
|---|---|
| Triggers | a push to `main`, a weekly `schedule`, and `workflow_dispatch`; never a pull request, because the live ruleset is the state of the default branch |
| Comparison | by name, then `target`, `enforcement`, the set of rule types, and the required status check contexts. `bypass_actors` is not compared: an App's actor id belongs to one installation, so the file cannot carry it (the tag ruleset documents adding `pantheon-ai-bot` by hand) |
| Output | one `::warning::` per difference plus a row of the step summary; on a match, a notice saying how many rulesets match. It also warns for every required context in the files whose workflow under `.github/workflows/` is path-filtered on pull requests, naming the workflow file and the `options.alwaysRun` line that keeps it unfiltered ([Changed-path policy](#changed-path-policy)), and for every required context that no job of any workflow produces (a job removed or renamed), naming the context and the ruleset file. A job produces its `name`, or its id when unnamed; a `${{ }}` expression in a name matches any text; a matrix job also produces `<name> (<values>)`; a job that calls a reusable workflow produces `<name> / <job>`; a context whose `integration_id` is an App other than GitHub Actions (`15368`) is left out. The workflow runs on `main`, so this warning comes after a merge; `doctor` gives the same warning before a pull request. The job stays green either way, as `PR Agent` does: a red check would block a merge for a repository setting that only an owner can change |
| Missing token | one warning that the live comparison was skipped, and every file still parsed and validated |

The REST rulesets endpoints need the fine-grained **Administration: read** permission, which the default `GITHUB_TOKEN` cannot have and which `permissions:` cannot grant. The check reads the token in the `RULESET_READ_TOKEN` secret; a repository that opts in creates it ([adopting.md](adopting.md#reading-the-live-rulesets)). The files stay the repository's own: the package does not render them, because the required check names and the bypass actor differ per repository.

Checked by `crates/scaffold-package-tests/tests/rulesets.rs` (the workflow, the script rendered executable and byte for byte from its asset, the option error, `actionlint`, and the script against a fake `gh`: a match, each compared field, a missing ruleset, no token, an invalid file and a required check whose workflow is path-filtered), `pkl/Builtins/rulesets/tests/check-rulesets.bats` (also every job of a workflow, and the produced-by-no-job cases), `pkl/Builtins/rulesets/tests/rulesets.feature` and the `required_checks` unit tests of `scaffold-core` for the same two warnings in `doctor`.

## The pr-issue Builtin

Every pull request names the issue it serves ([pull-requests.md](../.agents/rules/pull-requests.md)). GitHub has no ruleset rule for a
linked issue, so there is no setting to tick: the gate is a job that fails, and the repository requires it by name in
`.github/rulesets/protect-main.json` as `Pull Request Issue`. `options.prIssue` (`false` by default) renders it. The same job checks that
the description fills in the pull request template, unless `options.prTemplate` is `off`, and that a `Refs #N` names an issue that work can remain on (`options.prIssueRefs`).

| Part | What it does |
|---|---|
| `.github/workflows/pr-issue.yml` | the gate. It runs on every pull request, with no branch or path filter, so a required check always reports. `check-pr-issue.sh` reads the description and fails when it names no issue. A newer run cancels an older one on a person's pull request, whose description may have changed, but never on a bot's: a bot opens and labels a pull request at once, a cancelled run stays on the commit, and Renovate automerges only when every check run passed, was skipped or is neutral (#716) |
| The description, not `closingIssuesReferences` | GitHub's linked issues hold only the closing keywords (`Closes`, `Fixes`, `Resolves`). `Refs #N` is a mention: it appears in the timeline and links, but it closes nothing and GitHub does not record it as a link. The rule allows `Refs #N` on a pull request that is one part of an issue, so the description itself is what the gate reads |
| `.github/scripts/check-pr-issue.sh` | what counts: a closing keyword or `Refs`, an optional colon, an optional `OWNER/REPO` prefix, then `#N`. HTML comments are ignored, so the template's commented examples never count, and a reference to the pull request's own number is not an issue it serves. A `Refs #N` to this repository is then checked by type ([the Refs rule](#the-refs-rule-enforce-warn-off)); whether a closing reference names the right issue is the reviewer's business |
| `.github/scripts/check-branch-issue.sh` | the local half, run by the `hk` pre-push hook. The branch is `<type>/<issue>-<slug>` (`feat/312-require-an-issue`), and the type list is a copy of `.github/commit-types.txt`; a test fails when the two drift. `main`, a detached HEAD, `dependabot/*`, `renovate/*` and `release-please--*` are exempt |
| `.github/scripts/check-pr-template.sh` | the second step of the same job, so no new required check. It reads the level-two headings of the repository's own `.github/pull_request_template.md` (`## What`, `## Why`, `## Notes` in the package's template) and fails when one is missing from the description, comes out of the template's order, or has nothing written under it. HTML comments do not count, nor does an issue line such as `Closes #12` or the template's bare `Refs #`, so a section that holds only its guidance comment is empty; a section that still holds exactly the text the template wrote outside a comment fails too. Extra sections and deeper headings are allowed. The step runs even when the issue step failed (`if: !cancelled()`), so one run reports both |
| Exemptions in the gate | a pull request whose author's user type is `Bot` (Dependabot, release-please, the release App's own pull requests have no issue to name) and one carrying the `no-issue-needed` label. A first step reads the labels from the API once and hands the result to both checks, so the two share one rule; the workflow also runs on `labeled` and `unlabeled`, so adding the label takes effect without a re-run |

### The template check: enforce, warn, off

`options.prTemplate` decides what the template step does, and is read only when `prIssue` is on; any other value with `prIssue` off stops
the render with an error that names both options.

| Value | What a consumer gets |
|---|---|
| `"enforce"` (default) | the step and `check-pr-template.sh`. A finding is an `::error::` annotation and fails `Pull Request Issue` |
| `"warn"` | the same step, with `PR_TEMPLATE_MODE: warn`. The same findings are `::warning::` annotations, and the step passes |
| `"off"` | neither the step nor the script: the job is what it was before the template check |

A repository with no `.github/pull_request_template.md`, or a template with no `##` heading outside a comment, has nothing to compare: the
step passes with a warning that says how to add one, so turning `prIssue` on never fails a repository for a template it lacks. Because the
headings come from the template on the pull request's merge commit, a repository that edits its template changes what the gate asks, and
the change is visible in the same diff.

Moving a repository onto it: the upgrade that brings the step in fails every open pull request whose description is thin the next time its
check runs. Set `prTemplate = "warn"` for that upgrade, read the warnings on the open pull requests (or run the script locally with
`PR_BODY="$(gh pr view N --json body -q .body)" bash .github/scripts/check-pr-template.sh`), edit their descriptions (an edit re-runs the
check), then remove the setting so it enforces. [adopting.md](adopting.md#upgrading) has the upgrade note.

### The Refs rule: enforce, warn, off

`Refs #N` says the pull request leaves work on the issue, so the issue stays open when it merges. That is right for a Feature, which
several pull requests finish, and for a pull request that lists what it leaves; for a Task it is how an issue stays open after its work
merged. `check-pr-issue.sh` therefore accepts `Refs #N`, after the description names an issue at all, only when:

- #N is a `Feature`, read from `repos/OWNER/REPO/issues/N` with `gh api` (the job holds `issues: read`); or
- the description has a non-empty `Remaining:` line outside a comment, naming the criteria left for a later pull request.

A number that a closing keyword names too counts as closing and is not looked up, and so is the pull request's own number. At most ten
issues are looked up; the rest are named in a notice. An issue with no type (a personal account, an organisation without a `Feature` type,
a number that is a pull request) is a warning and passes. `Refs OWNER/REPO#N` is a notice and is not checked, because the job's token reads
only this repository. A number that does not exist fails in every mode; any other lookup error exits 2, so a broken token is not read as a
pass. The same `Remaining:` rule decides the backlog's possibly shipped list ([The backlog-issue Builtin](#the-backlog-issue-builtin)).

`options.prIssueRefs` decides what a miss does, and is read only when `prIssue` is on; any other value with `prIssue` off stops the render
with an error that names both options.

| Value | What a consumer gets |
|---|---|
| `"enforce"` (default) | `PR_ISSUE_REFS_MODE: enforce`, `GH_TOKEN` and `REPO` on the issue step, and `issues: read`. A miss is an `::error::` annotation that names the fix and fails `Pull Request Issue` |
| `"warn"` | the same, with `PR_ISSUE_REFS_MODE: warn`. A miss is a `::warning::` annotation, and the step passes |
| `"off"` | `PR_ISSUE_REFS_MODE: off`, no token, no lookup and no `issues: read`: every `Refs` passes, as before the rule |

Editing the description runs the check again; changing an issue's type does not, so re-run the job after retyping an issue. Moving a
repository onto it works as for the template check: set `prIssueRefs = "warn"` for the upgrade, change the open pull requests the warnings
name (`Closes #N`, or a `Remaining:` line), then remove the setting. [ADR-0058](adr/0058-accept-refs-only-on-a-feature-or-with-the-remaining-criteria-listed.md)
records the decision.

The two halves cover different moments. A git hook runs before a pull request exists, so it can only see the branch; the workflow sees the
description, and is the one GitHub can require. Together they make the issue exist before the code does. The branch half reaches a consumer
through `.github/hk.shared.pkl`, which the `hk` Builtin renders, and it is gated on the same option.

The `no-issue-needed` label is not in `.github/labels.txt`, which is `pantheon-adr`'s file apart from the two kind labels the issue type replaced: create it once under **Issues** →
**Labels** → **New label**, as `docs-not-needed` was created for the docs check. An import of a ruleset is create-only, so a repository that
already applies `protect-main.json` adds the check by editing the applied ruleset ([rulesets/README.md](../.github/rulesets/README.md#update-an-applied-ruleset)).

Not covered, and accepted: a link made by hand from the pull request's sidebar fires no `pull_request` event, so the check does not run
again and stays red until the description is edited or the job is re-run. The rule says the reference goes in the description, which is the
one form the gate can see.

Checked by `crates/scaffold-package-tests/tests/pr_issue.rs` (the default renders nothing, the option renders the workflow and the three
scripts executable and byte for byte from their assets, the trigger types and the absent filters, the job name, the one label lookup, the
values passed through `env:`, the template step's `if`, each `prTemplate` value, each `prIssueRefs` value with its environment and permission, the `hk` step in `prePush` and not `preCommit`, the
branch types against `commit-types.txt`, the three option errors and `actionlint`), `pkl/Builtins/pr-issue/tests/check-pr-issue.bats`,
`pkl/Builtins/pr-issue/tests/check-pr-template.bats` and `pkl/Builtins/pr-issue/tests/check-branch-issue.bats` and `pkl/Builtins/pr-issue/tests/pr-issue.feature`.

## The actions-lock Builtin

[`gh actions-lock`](https://github.com/github/gh-actions-lock) records every action the workflows use, transitive ones included, in
`.github/workflows/actions.lock`, each locked to a commit it verified upstream. Every upgrade and every pin pull request changes `uses:`
lines, so a repository that keeps the lock would fail its verify check after each one until someone regenerated the lock by hand.
`options.actionsLock` (`false` by default) renders both halves.

| Part | What it does |
|---|---|
| `.github/workflows/ci-actions-lock.yml` | job `Verify actions.lock`, on every pull request to `main` and every push to `main`, with no path filter so it can be required. It runs the action `github/gh-actions-lock` with its default `--verify` and the job's token. The action downloads the CLI release its tag names and checks it against the checksums it carries |
| The `Regenerate actions.lock` step of `repo-upgrade-scaffold.yml` | after `pantheon-scaffold upgrade` and before the commit, the same action runs with `args: --no-narrow` and the App token, so the upgrade pull request carries the lock its own verify job expects |
| The pin | `ghActionsLock` in `pkl/Pins.pkl`, on the `verify/vX.Y.Z` tag. The plain `vX.Y.Z` tag of the action runs the previous CLI release, so the verify tag is the one to pin. `scaffold-release update-pins` reads the release after the last `/` and moves the pin to the tag with the same prefix of the latest release |

`--no-narrow` matters. A fix run of `gh actions-lock` rewrites a `uses:` line that pins a full commit to the tag that commit belongs to
(`action@<sha> # v7.0.1` becomes `action@v7.0.1`), and `pantheon-scaffold check` then reports every rendered workflow as drift.
With `--no-narrow` the line stays as the scaffold rendered it, and the lock keys its entry by the commit, which `gh actions-lock`
accepts: a `uses:` line with a full commit needs an entry keyed by that commit. This was read from the source of `gh actions-lock`
v0.5.1 (`internal/pin/plan.go`, `internal/resolve/reverse_lookup.go`); the CLI was not run against a rendered repository, because it
needs GitHub's GraphQL API.

The lock itself is the repository's, not the package's: the scaffold neither renders it nor lists it in the manifest. A repository that
turns the option on creates it once, and regenerates it after a render by hand ([adopting.md](adopting.md#locking-the-actions)). The
regeneration is not part of `render`: it reads every action repository over the network with a token, and `render` needs neither.

Checked by `crates/scaffold-package-tests/tests/actions_lock.rs` (the default renders nothing, the pin is the `verify/` tag, the job,
triggers and permissions, the upgrade step between the render and the commit with `--no-narrow`, the option error and `actionlint`), the
`update_pins` tests of `scaffold-release` for the prefixed tag, and `pkl/Builtins/actions-lock/tests/actions-lock.feature`.

## The backlog-issue Builtin

The backlog order (priority, then effort, then age) comes from each open issue's native type and its `Priority` and `Effort` issue
fields ([triage.md](../.agents/rules/triage.md)). `pantheon-scaffold backlog render` prints it as one Markdown page; this Builtin keeps the
same page in the body of one pinned issue, so it can be read on GitHub without a checkout ([ADR-0035](adr/0035-publish-the-backlog-order-to-one-pinned-issue.md)).
`options.backlogIssue` (`false` by default) renders it, because it writes to the tracker.

| Part | What it does |
|---|---|
| `.github/workflows/repo-backlog-issue.yml` | job `Publish the backlog issue`, on every `issues` event that can move the order (`opened`, `edited`, `closed`, `reopened`, `deleted`, `transferred`, `labeled`, `unlabeled`, `typed`, `untyped`), when an `Issue review` run completes where `options.issueReview` is set (a `workflow_run` trigger, since the review's Status write with the workflow token starts no other workflow; it carries a `zizmor: ignore[dangerous-triggers]` comment with the reason, #757), nightly at 03:23 UTC and by hand. It installs the pinned tools with mise and runs `pantheon-scaffold backlog publish` with the job's token. The job holds `contents: read`, `issues: write` and `pull-requests: read`, and no `contents: write`, so the page is never a commit. A concurrency group cancels the runs in progress, so a burst of edits ends in one write, and the job skips the `edited` event of the backlog issue itself |
| `needs-human` in `.github/labels.txt` | the label that moves an issue to the page's "Needs a person" section, created by `sync-labels` |
| `pantheon-scaffold backlog publish` | reads every issue over GraphQL (`gh api graphql`), renders the page and writes it into the oldest open issue whose body starts with `<!-- pantheon-scaffold:backlog -->`. It writes nothing when the body is already the page, edits it when it is not, and creates the issue (titled `Backlog`) when there is none. An issue that is not pinned is pinned; a pin GitHub refuses (three issues are already pinned) is a warning, and the page is still written. It then gives each open Renovate Dependency Dashboard of another type the issue type `Dashboard`, because Renovate cannot set one: it reads the repository's issue types first and sends nothing where there is no `Dashboard` type, sends only the type (`PATCH` with `type=Dashboard`, never a body), and warns, without failing, when GitHub refuses the change or drops it (GitHub ignores a type change from a token without push access, and the job's token has `contents: read`). `--dry-run` prints the page and says what it would do, including which dashboard it would type. `render` and `publish` take `--issues <file>`, a saved GraphQL payload, in place of the live read; it names the branches too when its `data.repository.refs.nodes` array does (the live read lists `refs/heads/` with another query), and the `timelineItems` and `subIssuesSummary` fields of a node when it has them. The Type and Effort cells are pill images, one SVG per value in [`docs/assets/pills/`](assets/pills), linked by their `raw.githubusercontent.com` URL on `main` (a consumer's page loads them from this repository); an unset value shows `—` and a value the field no longer offers shows as plain text. The runner and release commands are listed in the [CLI reference](cli-reference.md#pantheon-scaffold-backlog) and the [release reference](release-reference.md#scaffold-release-backlog) |

Each open issue sits in one section, the first that applies: **Missing a field** (no type, no `Priority` or no `Effort`), **Needs a
person** (the `needs-human` label), **Blocked** (an open issue in its `blockedBy`), **In progress** (an open pull request that closes it or whose description says `Refs #N` for it, or a remote branch named `<type>/<issue>-<slug>` for it, with the type from `.github/commit-types.txt`; `main`, bot branches and any other name are ignored),
**Possibly shipped** (nothing above claims it and it looks finished: a merged pull request of this repository said `Refs #N` for an issue that is not a `Feature` and its description lists no `Remaining:` work, every `## Acceptance criteria` checkbox is ticked with at least one box, or a `Feature` has sub-issues and none is open), and otherwise a table under its priority. The page shows "Possibly shipped" after "Needs a person", so the candidates to close come first; it closes and labels nothing, and `scaffold-release backlog check` prints the same list without failing. A pull request counts only when its description names the issue as `Refs #N` or with a closing keyword: a changelog mention (release-please's release pull request) names nothing, HTML comments and fenced code are ignored, and `OWNER/REPO#N` is another repository's issue. A second query reads, for open issues only, the newest 50 cross-references and the sub-issue counts, so closed issues cost nothing; `--issues <file>` reads the same fields from a node when they are there. Within a section the order is priority, then effort, then the oldest first. The page reads no
clock, so the same tracker renders the same page, and the issue changes only when the order does.

A pull request opening or merging, a field edited on its own, and a Status a person changes by hand send no `issues` event, so those reach the page at the nightly run. A Status the issue review sets reaches it when the review completes.

`render` and `publish` (and `scaffold-release backlog render` and `check`) take `--gate status`, which gates the ranked tables on the
issue's native Status ([#757](https://github.com/pantheon-org/pantheon-scaffold/issues/757)). An issue that no section above claims is
ranked only when its Status is in the `planned` or `started` category (`Todo`, `In progress` or `In review` by default); otherwise,
including an issue with no Status, it is listed under **Needs review**, after "Possibly shipped" and before the priorities, and the
summary line counts it. The category key decides, not the status name, so a renamed status still gates, and an issue field that
happens to be named `Status` is not read. Without the flag the page is unchanged. Under the flag every command warns, without
failing, when no issue carries a Status (statuses not enabled for the repository would otherwise leave every open issue waiting),
and `scaffold-release backlog check` fails on a category key other than `backlog`, `planned`, `started`, `completed`,
`not_planned` or `duplicate`.

`--readiness <field>` is the earlier gate on a single-select issue field
([#684](https://github.com/pantheon-org/pantheon-scaffold/issues/684)), deprecated in favour of `--gate status`; the two flags
cannot be given together. Under it an issue is ranked only when the field reads `Ready`, every command warns when no issue carries
a value for the field (a workflow token cannot list the owner's fields to check the name), and `scaffold-release backlog check`
fails on a value other than `Backlog` or `Ready`.

`backlog migrate-status --from <field>` moves a repository from the field gate to the Status gate. Each open work issue whose
field reads `Ready` and whose Status is in the `backlog` category, or unset, moves to the repository's first status in the
`planned` category (`Todo` by default); an issue at any other Status keeps it, so a second run moves nothing. Without `--apply` it
only lists what it would move, one line per issue with its previous and new status. A refused write stops the run with exit 1,
after the issues already moved; running it again moves the rest. It needs a token that can write the repository's issues.

Non-work issues are left out of the page and the check: any issue of type `Dashboard`, which includes the published Backlog issue
and Renovate's pinned Dependency Dashboard, with the published page's body marker and Renovate's fixed title together with its
dashboard body signature kept as fallbacks for older payloads. A repository without the
`Priority` and `Effort` fields gets every work issue under "Missing a field". An issue body holds at most 65,536
characters, and `publish` fails rather than cut the page. The runner that runs the job is the one the repository's mise pins, which
`upgrade` moves with the package. This repository turns the option on and builds the runner from its own checkout
(`presets/backlog-issue.pkl`); its own `scaffold-release backlog check` leaves every non-work issue out.

Checked by `crates/scaffold-core/src/backlog/tests.rs` (the sections, the order, the payload, the "Possibly shipped" rules in `backlog/tests/shipped.rs`, the readiness gate in `backlog/tests/readiness.rs`, and `publish` against a stand-in `gh`:
create and pin, edit, nothing to write, a refused pin, the oldest page issue, `--dry-run`, a page too long, and the dashboard type:
set, already set or closed, no such type, refused, dropped or unreadable),
`crates/scaffold-package-tests/tests/backlog_issue.rs` (the default renders nothing, the triggers, the permissions, the step, the marker
and the label shared with the runner, the option error and `actionlint`) and `pkl/Builtins/backlog-issue/tests/backlog-issue.feature`.

## The issue-review Builtin

`options.issueReview` (null by default) reviews an issue when it is opened or reopened, or by hand with the `issue` input, and moves a
passing issue to the planned native Status, which `backlog publish --gate status` reads
([#684](https://github.com/pantheon-org/pantheon-scaffold/issues/684), [#757](https://github.com/pantheon-org/pantheon-scaffold/issues/757),
[ADR-0060](adr/0060-review-new-issues-and-rank-only-issues-a-review-marked-ready.md)). Set it with
`issueReview = new IssueReview { model = "opencode-go/<model>" }`. The engine is the `opencode run` CLI (`engine = "opencode"`, the only
value today). `fallbackModel` (null by default) names a second model that is run once, with the same key, when the run of `model`
fails, for example `opencode/deepseek-v4.1-flash-free`, a free model of OpenCode Zen, for a Go plan whose limit is used up
([#839](https://github.com/pantheon-org/pantheon-scaffold/issues/839)). The fallback's provider receives the same issue text. When every model refuses
because of a usage limit (opencode's error line says `usage limit reached`), the run ends green with a `::notice::` and a job summary line that
name each model's limit, no verdict is applied and the issue stays as filed
([#874](https://github.com/pantheon-org/pantheon-scaffold/issues/874)); review it by hand once the limit resets. Any other failure of a
model, a rate limit included, ends the run red. `secret` and `env` name the provider key and default to the one the PR Agent workflow reads. `fieldId` is deprecated: the
numeric id of the organisation's single-select `Readiness` field with the options `Backlog` and `Ready`, which the review also writes while
it is set, for a repository still gated on that field (an organisation owner reads it with `gh api orgs/<org>/issue-fields`).
`render` and `check` warn while it is set.

| File | What it does |
|---|---|
| `.github/workflows/repo-issue-review.yml` | job `review` (`contents: read`, `issues: read`): checks out without credentials, posts a notice and stops when the key is not set, runs `issue-review-prompt.sh`, installs the pinned opencode release after checking its SHA-256, and runs `issue-review-model.sh`, which runs the model from an empty folder with `HOME` there, a config that denies every permission and loads no plugin, and only the provider key in that step's environment. The verdict goes to job `apply` (`contents: read`, `issues: write`, no secret) as a base64 job output |
| `.github/scripts/issue-review-prompt.sh` | gathers the checklist, the issue, the comments of people with write access to the repository (any other comment is left out and counted), each `path:line` the issue cites from the checkout (a path that leaves it is named, never read), the issues it links and the branches named for it, into one prompt. A bot's issue, a `Dashboard`, the published backlog page and Renovate's dashboard are skipped; an issue with no type fails |
| `.github/scripts/issue-review-model.sh` | runs `model`, then `fallbackModel` once when that run fails, and outputs the verdict of the run that succeeded. When every model refuses with a usage limit it outputs none and ends green with a notice; any other failure ends red |
| `.github/scripts/issue-review-apply.sh` | reads the verdict's JSON object from the model's output, checks its shape and refuses one that looks like it holds a key, all before any write. On a pass from an author with write access to the repository (admin, maintain or write), read from the collaborator permission API rather than the author association, which a workflow token reports wrongly for a private organisation member, it moves the issue's native Status from the `backlog` category, or from no Status, to the repository's first status in the `planned` category (`Todo` by default) over GraphQL ([#757](https://github.com/pantheon-org/pantheon-scaffold/issues/757)). It never lowers a Status and never writes one on a fail; a Status it cannot read or set, or a repository with no `planned` status, is a warning, and the comment and label are still written. With `FIELD_ID` set (deprecated) it also sets `Readiness` over REST: `Ready` on such a pass, `Backlog` otherwise. It posts one comment marked `<!-- pantheon-scaffold:issue-review -->`, edited in place on a rerun, built from the verdict's fields only (mentions stripped, cells capped), and adds `needs-human` on a failing review. A passing rerun removes `needs-human` only when the review's own earlier comment recorded a fail, so a label a person added stays |
| `.github/issue-review-checklist.md` | the checks the model answers: shape, evidence, scope, decision, dependencies, duplication and consumer impact |

The review is decision support: a person makes the final call and can change the Status at any time. The option also adds `needs-human` to
`.github/labels.txt`. `options.issueReview` with `issue-review` in `options.without` is an error that names both, and so is
`options.backlogGate` or `options.backlogReadiness` without `options.backlogIssue`, or the two gates together.

Checked by `crates/scaffold-package-tests/tests/issue_review.rs` (nothing by default, the files verbatim, the triggers, the permissions of each
job, the model step's environment and config, the pins, the names shared with the runner, the readiness flag, the option errors and
`actionlint`), the bats tests in `pkl/Builtins/issue-review/tests/` and `pkl/Builtins/issue-review/tests/issue-review.feature`.

## The bdd Builtin

Runs an issue's acceptance criteria as Gherkin scenarios, so a reviewer reads the scenarios and goes into the implementation only when one
fails ([ADR-0057](adr/0057-run-acceptance-criteria-as-gherkin-scenarios-in-an-opt-in-bdd-builtin.md), #663). `options.bdd` (`false` by
default) renders it for `ecosystem = "typescript"` and `"rust"`; `python` and `go` are refused until their runner lands. Setting it
while `options.without` leaves out `bdd`, `mise`, or (in Rust) `rust-toolchain` is an error. While the option is off the builtin is
left out, like `biome`, so nothing below renders.

| Part | What it does |
|---|---|
| `features/README.md`, `features/example.feature` | seeds, written once: how to turn an issue's criteria into scenarios, that the `bdd` check must be required to block a merge, which lock files to commit, and one example scenario. A file the repository already has is kept |
| TypeScript: `features/step_definitions/example.steps.cjs`; `node` and `npm:@cucumber/cucumber` in `.mise.toml` | the example's steps, CommonJS because cucumber-js is installed by mise outside `node_modules`, and the two pins (`Tools.node`, `Tools.cucumberJs`). The owned `node` pin wins over a `node` in the repository's `mise.toml`. Commit `mise.lock` and the npm backend's `.mise/locks/`, written with the mise version CI uses |
| Rust: `features/Cargo.toml`, `features/tests/bdd.rs`; `features/Cargo.lock` external | a standalone crate with an empty `[workspace]` table, so it never joins the repository's workspace, `cucumber` and `tokio` pinned exactly (`Tools.cucumberRs`, `Tools.tokio`), and one test target that fails on a step with no definition. Its lock is written by the first run; commit it |
| `[tasks."test:bdd"]` in `.mise.toml` | runs the scenarios: `cucumber-js` with `NODE_PATH` set to mise's copy, or `cargo test --manifest-path features/Cargo.toml --test bdd`. The first task in the owned file; a `test:bdd` in `mise.toml` loses to it |
| `.github/workflows/ci-bdd.yml` | one job, `bdd`, built like the mise-ci job (mise-action with the job token, the install task when `options.miseInstallTask` is set, a trusted checkout), that runs `mise run test:bdd` on every change. Make `bdd` a required check for a failing scenario to block a merge |
| The issue forms | the Acceptance criteria field of the bug and enhancement forms asks for each criterion as a Given/When/Then scenario written as a `- [ ]` checkbox item, so the backlog check still counts it |

The seeds are the costly part to get wrong: a consumer receives them once. The `bdd examples` job of this repository's `ci.yml` renders a
consumer for each ecosystem and runs its seeded example with `.github/scripts/run-bdd-examples.sh`: it must pass as rendered and fail
once its expected result is changed. Known gaps: no updater watches `features/Cargo.toml`, and `rust-ci` does not lint the `features/`
crate.

Checked by `crates/scaffold-package-tests/tests/bdd.rs` (the default renders nothing, both ecosystems' seeds, pins, task and workflow, the
issue forms, and every option error), `pkl/Builtins/bdd/tests/bdd.feature` (the option on and off, and a kept `features/` file) and
`tests/shell/run-bdd-examples.bats`.

## The rust-idioms Builtin

An idiomatic Rust rulebook for the agents and reviewers of a Rust repository, distilled in our own words from the resources
[mre/idiomatic-rust](https://github.com/mre/idiomatic-rust) lists: the Rust API Guidelines, Rust Design Patterns, Elements of Rust and
Canonical's Rust Best Practices ([ADR-0038](adr/0038-ship-an-idiomatic-rust-rulebook-as-an-opt-in-builtin.md)). `options.rustIdioms`
(`false` by default) renders it; it is a Rust option, so setting it with `ecosystem = "typescript"` is an error, and so is setting it while
`options.without` leaves `rust-idioms` out.

| Part | What it does |
|---|---|
| `.agents/rules/rust.md` | the rule, twelve numbered rules with the source of each, as an owned file: `check` fails when it is edited by hand. `AGENTS.md`, Claude Code (through a `.claude/rules` symlink) and OpenCode (through `opencode.jsonc`) read the folder; a repository that has neither links the file from its agent instructions |
| The `rust-ci` Clippy step | gains `-W` for each lint the rule names beyond `clippy::all` (`RustIdioms.lints`: the four numeric `cast_*` lints, `manual_let_else`, `undocumented_unsafe_blocks`, `wildcard_imports` and `missing_debug_implementations`), before `-D warnings`, so CI fails on them. With `options.without { "rust-ci" }` the rule is still written and the lints are the repository's to run |

The rule's Enforcement section shows the same lints as a `[workspace.lints]` block for `Cargo.toml`, which the package does not own: copy
it, so a local `cargo clippy` gives the answer CI gives. It also names the two documentation lints of Rule 2 (`missing_errors_doc` and
`missing_panics_doc`). This repository turns the option on and all ten lints on in its own `Cargo.toml`; the Builtin does not add the
two documentation lints to the Clippy step yet, because an opted-in repository would fail until every public function documents its errors
and panics, which needs a consumer warning and migration path.

Checked by `crates/scaffold-package-tests/tests/rust_idioms.rs` (the default renders nothing, the owned rule, the lints on the Clippy step
with and without `--all-features`, the rule naming every lint, this repository's `Cargo.toml` including the two documentation lints, and
both option errors).

## The scaffold-first Builtin

An agent that does not know what the scaffold offers builds it again ([issue #1106](https://github.com/pantheon-org/pantheon-scaffold/issues/1106)). `options.scaffoldFirst` (`false` by default) renders one short rule, `.agents/rules/scaffold-first.md`: run [`pantheon-scaffold builtins`](builtins.md) before adding CI, tooling or scripts, switch the Builtin on when there is one, and propose it when there is not. It is an owned file, so `check` fails when it is edited by hand. Setting it while `options.without` names `scaffold-first` is an error.

The rule names no harness, and the scaffold does not edit your agent instructions. Point each harness you use at the file:

| Harness | How it reads the rule |
|---|---|
| Any that reads `AGENTS.md` | Name the file in `AGENTS.md` and say to read it before adding CI, tooling or scripts. A plain link is followed only when the agent opens it. |
| Claude Code | Make `.claude/rules` a symlink to `../.agents/rules`. Files there with no `paths` frontmatter load at launch, and symlinks are supported ([memory](https://code.claude.com/docs/en/memory), verified 2026-12-29). Or import it in `CLAUDE.md` with `@.agents/rules/scaffold-first.md`. |
| OpenCode | Add `.agents/rules/*.md` to `instructions` in the OpenCode configuration, which takes files and globs ([rules](https://opencode.ai/docs/rules/), verified 2026-12-29). |

A harness treats such a text as context, not as a gate, so an agent can still miss it. `options.localFiles` is the gate: with it on, `check` fails on a workflow, script or action of your own that has no reason ([adopting.md](adopting.md#local-files)).

Checked by `crates/scaffold-package-tests/tests/scaffold_first.rs` and `pkl/Builtins/scaffold-first/tests/scaffold-first.feature`.

## The rust-unused-deps Builtin

`options.rustUnusedDeps` (`false` by default) fails CI on an unused Rust dependency (#424,
[ADR-0105](adr/0105-check-unused-rust-dependencies-with-cargo-shear.md)). The `build-test` job of the Rust workflow installs
[cargo-shear](https://github.com/Boshen/cargo-shear) from [the CI tool lock](#the-ci-tool-lock) and runs
`cargo-shear --deny-warnings --locked` before Clippy. The job fails and names each:

- dependency that no code uses, and unused `[workspace.dependencies]` entry;
- dependency in the wrong table, such as one only tests use that is not a dev-dependency;
- source file that no module links, and empty source file.

cargo-shear reads the sources without building them, so it does not see a dependency that only a macro uses. Record such a
dependency in the manifest, with a comment saying why:

```toml
[workspace.metadata.cargo-shear]
ignored = ["crate-name"] # used only inside a macro
```

`ignored-paths` in the same table takes the globs of files that are unlinked on purpose. The same keys work under
`[package.metadata.cargo-shear]`. To fix findings locally, run `cargo shear --fix` with the version in `pkl/Tools.pkl` and
read the diff.

Setting the option with another ecosystem is an error, and so is setting it while `options.without` leaves
`rust-unused-deps` or `rust-ci` out. This repository turns it on in `.scaffold.pkl`. Checked by
`crates/scaffold-package-tests/tests/rust_unused_deps.rs`.

## The rust-nextest Builtin

`options.rustNextest` (`false` by default) runs the tests of the Rust workflow with
[cargo-nextest](https://nexte.st/), which stops a hung test and names it (#507,
[ADR-0073](adr/0073-adopt-cargo-nextest-here-and-offer-it-in-rust-ci.md)). The `build-test` job installs it from
[the CI tool lock](#the-ci-tool-lock), and the Test step becomes `.github/scripts/cargo-nextest.sh`, which runs
`cargo nextest run` and then `cargo test --doc`, because nextest runs no doctests. The feature flags stay as they were, and
with `options.mittsCi` both runs go through Mitts.

`.github/nextest.toml` is written once and is then yours. It stops a test after three periods of 60 seconds. nextest reads
it only when told to, so run it by hand as `cargo nextest run --config-file .github/nextest.toml`.

Three things differ from `cargo test`:

- Each test runs in its own process. Tests that share a folder or a port need a
  [test group](https://nexte.st/docs/configuration/test-groups/) in `.github/nextest.toml`.
- A test target with `harness = false` must answer `--list --format terse`
  ([custom test harnesses](https://nexte.st/docs/design/custom-test-harnesses/)). cucumber does not, so the job fails and
  says so. Either change the harness or leave the option off.
- The script fails while `.config/nextest.toml` exists, because nextest would no longer read it. Move its settings into
  `.github/nextest.toml`.

A workspace with no tests, or with no library and so no doctests, passes. Setting the option with another ecosystem is an
error, and so is setting it while `options.without` leaves `rust-nextest` or `rust-ci` out. This repository turns it on in
`.scaffold.pkl`. Checked by `crates/scaffold-package-tests/tests/rust_nextest.rs` and
`pkl/Builtins/rust-nextest/tests/cargo-nextest.bats`.

## The rust-complexity Builtin

`options.rustComplexity` (`false` by default) bounds the size and nesting of Rust functions with clippy's own complexity
lints, rather than adding the `complexity` crate to every repository (#291). It is a Rust option, so setting it with another
ecosystem is an error, and so is setting it while `options.without` leaves `rust-complexity` out.

| Part | What it does |
|---|---|
| `clippy.toml` | an owned file, rendered by `Builtins.toolingFiles(options)` when the option is on: `cognitive-complexity-threshold = 15`, `too-many-lines-threshold = 100`, `too-many-arguments-threshold = 7` and `type-complexity-threshold = 250` |
| The `rust-ci` Clippy step | gains `-W clippy::cognitive_complexity -W clippy::too_many_lines -W clippy::too_many_arguments -W clippy::type_complexity` before `-D warnings`, after the `rust-idioms` flags when both are on |
| The `hk` pre-push clippy step | gains the same four flags before `-D warnings`, with `--all-features` when `options.features = "all"` |

The decision came from measurements on `main`: clippy's default cognitive threshold of 25 found no function, and threshold
15 found four functions over the limit; `clippy::too_many_lines` at 100 found eight functions (six in production code and
two tests), while `clippy::too_many_arguments` and `clippy::type_complexity` at their defaults found none. The starting
state is adoption, not a list of allows: those functions were split into focused helpers, and tests keep the same limits
as production code. A ratchet was not needed. The `complexity` crate would add a dependency, a binary or example that
parses the sources rather than riding `cargo clippy`, and a pin, and its full report would still be advisory beside the
lint gate; it was rejected. No tool or dependency is added, so there is no ADR.

This repository turns the option on in `.scaffold.pkl`, adds the four lints to `[workspace.lints.clippy]` in `Cargo.toml`
so a plain `cargo clippy` agrees with the hook and CI, and runs the same flags in its hand-written `hk.pkl` pre-push
step. The rendered `.github/workflows/ci-rust.yml` carries them in the Clippy step.

Checked by `crates/scaffold-package-tests/tests/rust_complexity.rs` (the default renders nothing, the owned `clippy.toml`
and its thresholds, the flags on both Clippy steps with and without `--all-features` and beside `rust-idioms`, this
repository's `Cargo.toml`, `scaffold.pkl`, `hk.pkl` and `clippy.toml`, and both option errors).

## The scorecard Builtin

`Builtins.scorecard(options)` renders `.github/workflows/scan-scorecard.yml` for every repository, of any ecosystem, so each one gets a scored, public view of its supply-chain posture from [OpenSSF Scorecard](https://github.com/ossf/scorecard): token permissions, pinned dependencies, branch protection, code review, security policy and maintenance, among others ([issue #229](https://github.com/pantheon-org/pantheon-scaffold/issues/229)). It reports and never blocks: the score describes the repository, not a diff, so it runs on a push to `main` and weekly (Monday 04:29 UTC), never on a pull request, and it is not a required check.

Its one job, `Scorecard analysis`, checks out without credentials, runs the pinned `ossf/scorecard-action` and uploads `results.sarif` to code scanning with the pinned `github/codeql-action/upload-sarif`, even when the scan failed (`always()`), so the findings show in the Security tab. Both actions are in `pkl/Pins.pkl`, so `update-pins` keeps them current, and `ossf/scorecard-action` is a trusted action of `.github/plumber.yaml`.

| `options.scorecardPublish` | What the job does |
|---|---|
| `true` (the default) | Publishes the results to the Scorecard API (`publish_results: true`), which is what the badge `https://api.scorecard.dev/projects/github.com/<owner>/<repo>/badge` reads. The API signs the results with the job's OIDC token, so the job holds `security-events: write` and `id-token: write` and nothing else |
| `false` | For a private repository, whose results the API does not take. Nothing is published, the score shows in the Security tab only, and the job reads the repository with its own token: `security-events: write`, `contents: read` and `actions: read` |

The package cannot see whether a repository is public, so the default is the public case. The workflow grants nothing at workflow level (`permissions: {}`). That shape is what the Scorecard API asks of a workflow whose results it accepts: no write permission and no `env` or `defaults` at workflow level, `id-token: write` on the Scorecard job only, an Ubuntu runner, no container or services, and only approved actions in that job (`actions/checkout`, `github/codeql-action/upload-sarif` and `ossf/scorecard-action` here). The API rejects results from a workflow that breaks one of them, and the action reports a rejection as a warning, not a failure, so the test asserts each rule.

The SAST check scores low here: the package runs no SAST for Rust and does not offer CodeQL for it (`no-codeql-opt-in-for-rust`, [not-doing.md](not-doing.md); the opt-in [codeql Builtin](#the-codeql-builtin) covers the other ecosystems). That is a known cost of the score, not a reason to reopen the decision. This repository is to scan its own Rust code weekly ([ADR-0079](adr/0079-scan-this-repositorys-rust-weekly-with-codeql.md)); the workflow is [issue #889](https://github.com/pantheon-org/pantheon-scaffold/issues/889). The workflow key is `scorecard`, and `without { "scorecard" }` leaves the builtin out. It is not part of the `analysis` recipe: a merged workflow would share its triggers and its workflow-level permissions with the other jobs, and the Scorecard API restrictions apply to the whole workflow.

Checked by `crates/scaffold-package-tests/tests/scorecard.rs` (every ecosystem renders it, `without` removes it, the triggers, the permissions with and without publishing, the Scorecard API restrictions, the pins and `actionlint`).

## The agent-policy Builtin

`options.agentPolicy = true` gates a pull request on what its diff touches ([issue #506](https://github.com/pantheon-org/pantheon-scaffold/issues/506), [ADR-0077](adr/0077-judge-pull-requests-from-the-default-branch-on-workflow-run.md)). It is off by default. It renders:

| File | What it is |
|---|---|
| `.github/workflows/pr-agent-policy-trigger.yml` | runs on the pull request and does nothing, so that the gate has something to follow |
| `.github/workflows/pr-agent-policy.yml` | the gate, on `workflow_run`: it posts the `Agent Policy` commit status, the name a ruleset requires |
| `.github/scripts/agent-policy-gate.sh` | the exemption, the approval label, the status and the fetch of the pull request's commits |
| `.github/scripts/check-agent-policy.sh` | reads the diff against the policy: exit 0 clean, 1 flagged, 3 could not judge |
| `.scaffold/agent-policy.conf` | the policy, written once and yours to edit; its comments list every key |

`options.agentPolicyCommand` adds two more files, described under **Approving from a comment** below.

**Which pull requests.** All of them, whatever the branch is called, except one that an app opened and wrote every commit of (Renovate, the release App). A person's or an agent's commit on an app's pull request brings it back under the check.

**What is flagged.** A changed file that matches a `path` of the policy (workflows, agent instructions, dependency and build files); an added line with a URL, a process spawn, a network call, `unsafe`, a long encoded string or a secret read; a zero-width or bidirectional character in a line or a file name; a symlink, a new executable bit, a binary file or a submodule; and a diff over `max-lines` or `max-files`. `skip` globs (Markdown and lock files) are not read for the added-line rules, except the invisible characters. `off <rule>` turns a rule off. The line rules are patterns, not a parser: they point a person at a line and do not prove anything about it.

**The scaffold config ([#959](https://github.com/pantheon-org/pantheon-scaffold/issues/959)).** The seeded policy flags all three places a config may live: `scaffold.pkl`, `.scaffold.pkl` and `.scaffold/config.pkl`. A policy written before `.scaffold.pkl` was added to it does not list that one, and the render never writes over it. While the repository's config is one the policy does not flag, `check`, `render` and `doctor` warn and name the line to add, and `check --strict` fails.

**Approving.** Read the summary page of the run the status links to (the gate writes no pull request comment), then add the `agent-policy-approved` label (`sync-labels` creates it; the policy can name another). The label stays when it was added after GitHub first saw the head, or when the pull request changes what it changed when the label was last accepted (a rebase that leaves every changed file as it was). Otherwise the gate removes it: after a push that changes the diff, or a change of base branch.

**Approving from a comment (`options.agentPolicyCommand`, [#1083](https://github.com/pantheon-org/pantheon-scaffold/issues/1083), [ADR-0098](adr/0098-approve-a-flagged-pull-request-from-a-code-owners-comment.md)).** The GitHub mobile app makes adding a label awkward, so a code owner can comment `/approve` instead. It is off by default and needs `agentPolicy`. It renders `.github/workflows/pr-agent-policy-command.yml` and `.github/scripts/agent-policy-approve.sh`, and needs the App of `options.appName`: a label added with the workflow's own token would not start the check. To use it:

1. Read what was flagged: on the pull request, open the `Agent Policy` status's **Details** link.
2. Write a new comment on the pull request whose first line is exactly `/approve`. Editing an old comment does nothing.
3. A reply says `Approved by @you`, and the `Agent Policy` status turns green shortly after.

A reply starting `Not approved:` names the cause:

| It says | What to do |
|---|---|
| `is not a code owner` | The login must be on the last `*` line of `CODEOWNERS` on the default branch. A team named there is not expanded |
| `posted through the <name> app` | The comment came from a GitHub App, such as an agent's. Write it yourself on github.com or in the GitHub mobile app |
| `the branch changed after your comment` | Read the new diff and comment again |
| `cannot tell when ... arrived` | Comment again in a minute |

No reply at all means the workflow did not run it: the option is not yet on the default branch, or the commenter is not an owner, member or collaborator. A program that holds a person's own token writes comments that look like the person's, as it can already add the label.

**Why a pull request cannot weaken it.** `workflow_run` reads the gate from the default branch, and the gate checks that branch out, so the scripts and the policy are its own. The pull request's commits are fetched and diffed, never checked out or run. The trigger is read from the pull request, so the gate takes nothing from it but the head it was requested for; a pull request that stops it from running gets no status. It does not start on `pull_request_target`, which GitHub blocks on public repositories by default.

**What it does not do.** The label does not prove that a person looked: anyone who can label can add it, an agent acting with a person's token included. Nor does the status prove that the gate posted it: a workflow with `statuses: write` can post one with the same name, so it informs a reviewer and is no barrier against someone who can push. It runs once both workflows are on the default branch: confirm that a pull request has the status before you require it. It warns, in the job log, when no `path` of the policy matches any file of the default branch.

Checked by `crates/scaffold-package-tests/tests/agent_policy.rs` (the files, the trigger, the permissions, the option's error and `actionlint`) and the bats tests in `pkl/Builtins/agent-policy/tests/`.

## The codeql Builtin

`options.codeql = true` renders `.github/workflows/scan-codeql.yml`, GitHub CodeQL code scanning of the repository's own language ([issue #212](https://github.com/pantheon-org/pantheon-scaffold/issues/212)). It is off by default, so a consumer that does not opt in gets nothing. The language follows `options.ecosystem`: `typescript` scans `javascript-typescript` and `python` scans `python`, both with `build-mode: none`; `go` scans `go` with `build-mode: autobuild` after an `actions/setup-go` step that reads `go.mod`, because CodeQL supports `autobuild` and `manual` for Go and not `none`. `rust` is an error, because the package does not offer CodeQL for it (`no-codeql-opt-in-for-rust`, [not-doing.md](not-doing.md)); the error text still gives the old reason, that CodeQL has no Rust support, until [issue #890](https://github.com/pantheon-org/pantheon-scaffold/issues/890) corrects it. So is `codeql = true` while `without` leaves out `codeql`.

One `analyze` job runs on every pull request, every push to `main` and weekly (for advisories published since), with no path filter and the same language everywhere. That is deliberate: the `main` ruleset's `code_scanning` merge protection requires each pull request's analyses to match the configurations present on `main`, so a skipped run blocks the pull request with "configurations not found". The workflow reads `contents`; the job adds `security-events: write` and `actions: read`. `github/codeql-action/init` and `analyze` and `actions/setup-go` are pinned in `pkl/Pins.pkl`, so `update-pins` keeps them current.

CodeQL needs code scanning: free on a public repository, GitHub Advanced Security on a private one, where the upload fails without it. The job's first step warns about that on a private repository, and names the way out (`codeql = false`). To make the analysis a required check, add a `code_scanning` rule to the ruleset only after one run on `main` has reported.

Checked by `crates/scaffold-package-tests/tests/codeql.rs` (nothing renders by default, each language and build mode, the triggers with no path filter, the permissions, the private-repository warning, `actionlint`, and the Rust and left-out errors).

## The secrets Builtin

`Builtins.secretScan()` renders `.github/workflows/scan-secrets.yml` for every repository, of any ecosystem, so a credential that reaches a commit through `--no-verify`, the web editor or a bot is found before the pull request merges ([issue #240](https://github.com/pantheon-org/pantheon-scaffold/issues/240)). It has two jobs, because the two scanners do different work:

| Job | When | What it does |
|---|---|---|
| `betterleaks`, the gate | every pull request and push to `main`; the weekly schedule and a manual run | Scans the commits the pull request or push adds (`BASE..HEAD`), and falls back to every commit reachable from the head when the base is empty, all zeros (a new branch) or not in the clone (a force push). The schedule and a manual run scan the whole history. Any finding fails the job. Offline and fast |
| `kingfisher`, the audit | a push to `main`, the weekly schedule and a manual run; never a pull request | Scans the whole history and checks each finding against its provider's API. A secret that is still live fails the job (exit 205); other findings are a warning (exit 200). It stays off pull requests because a full-history scan grows with the repository, and validation sends every candidate credential to its provider |

On a pull request from the same repository, not from Dependabot, the `betterleaks` job writes one `## Secret scan` report, to the job summary, or with `checksSummary = false` as a comment: PASS, FAIL with a table of rule, file, line and commit (at most 50 rows), or ERROR when betterleaks did not finish. It is found by its author and heading and updated in place by the pinned `find-comment` and `create-or-update-comment` actions, as the Plumber and agnix comments are. A pull request from a fork or from Dependabot has a read-only token, so it gets a notice instead. The comment steps run before the gate fails the job (`!cancelled()`). The gate's error asks for a rotation only when the outcome is `leaks`; when the install or the scan did not finish, it says so and points at the log above ([#710](https://github.com/pantheon-org/pantheon-scaffold/issues/710)). The job holds `pull-requests: write`; `kingfisher` reads contents only.

Neither scanner runs through a third-party action: each pinned release is downloaded from its public URL and checked against a SHA-256 in `pkl/Tools.pkl` (`betterleaks`, `betterleaksSha256`, `kingfisher`, `kingfisherSha256`; bump the version and its digest together and update their verified dates). A download that fails is tried three more times, waiting 1, 2 and 4 seconds, so a passing 504 from GitHub Releases does not fail the job; a lasting failure names the HTTP status and the URL, and the digest is checked on whatever was downloaded ([#514](https://github.com/pantheon-org/pantheon-scaffold/issues/514)). `scan-agnix.yml` installs agnix the same way, from the same lines (`downloadLines` in `pkl/Builtins/Shared.pkl`), tested by `tests/shell/tool-download.bats`. Both checkouts fetch the whole history and keep no credentials. Findings are redacted in the log, the JSON report and the comment, and the comment never reads the secret or the matched text.

`Builtins.toolingFiles(options)` renders the two scripts the `betterleaks` job runs, because the `run:` limit is 15 lines ([ci-scripts.md](../.agents/rules/ci-scripts.md)): `.github/scripts/betterleaks-scan.sh` (the range, the run, and `outcome` as `clean`, `leaks` or `error`) and `.github/scripts/betterleaks-assemble-comment.sh`. `Builtins.standardFiles(options)` seeds `.github/betterleaks.toml`, which extends betterleaks' built-in rules and holds the repository's allow-list; the scan passes it with `--config`, since betterleaks does not load it from the target on its own. The workflow key is `secret-scan`, and `options.without` leaves the builtin out.

`options.secretScanners` (both by default) says which scanners are on. Leaving `betterleaks` out removes its job, its two scripts, the `.github/betterleaks.toml` seed, the hook step and the pin; leaving `kingfisher` out removes only its job. An empty list, a repeat, or a list while `without` leaves out `secrets` is a render error ([adopting.md](adopting.md#the-options)).

The gate also runs locally. While `betterleaks` is on, the owned `.github/hk.shared.pkl` has a `betterleaks` pre-commit step (`betterleaks git --pre-commit --staged --redact --no-banner`, with `--config .github/betterleaks.toml` when the seed exists) and `.mise.toml` pins the same `Tools.betterleaks` the workflow downloads. The step checks `command -v betterleaks` first: on a machine without it the commit passes, after saying the scan was skipped and that `mise install` installs it, so the hook warns and does not block. The CI job is the backstop for a commit made with `--no-verify`, in the web editor or by a bot.

Checked by `crates/scaffold-package-tests/tests/secrets.rs` (the files, the hook step, the pin, the scanner option, triggers, permissions, pins, comment guards, the kingfisher conditions and `actionlint`) and `pkl/Builtins/secrets/tests/betterleaks-scan.bats` and `pkl/Builtins/secrets/tests/betterleaks-assemble-comment.bats` (the scripts, with betterleaks stubbed).

## The ctxharness Builtin

The `ctxharness` job is in `scan-analysis.yml` ([Merged workflows](#merged-workflows-recipes)), or in `.github/workflows/ci-agent-docs.yml` (`Builtins.agentDocs()`) with the `separate` layout, for every repository, so a path the agent docs (`AGENTS.md`, `CLAUDE.md`) name that was renamed or deleted is reported on the pull request that moved it ([issue #239](https://github.com/pantheon-org/pantheon-scaffold/issues/239)). It replaces the hand-kept `ai-hygiene.yml` copies of four consumers with one rendered file. It is advisory: neither of its jobs fails the build or is a required check. The `ctxharness` job runs on every pull request and push to `main`, and runs [ctxharness](https://ctxharness.bruniaux.com) twice through `.github/scripts/ctxharness-report.sh`:

| Step | What it checks |
|---|---|
| `ctxharness scan` | Every path that each agent doc that exists names between backticks exists. The doc is scanned as a copy, in a folder of the checkout that is removed at the end, with each name listed in `.github/ctxharness-ignore` un-backticked first, because scan reads globs, file extensions and gitignored folders as paths and has no ignore option of its own |
| `ctxharness run` | The assertions in `.github/ctxharness.yml`, when it exists. The seed has one, a token budget per agent doc; add one for a claim scan cannot check, such as a version |

The script writes the report, `PASS`, `DRIFT` or `SKIPPED` with both outputs in collapsed blocks, to the job summary, and, only with `checksSummary = false`, on a pull request from the same repository, not from Dependabot, to one comment found by its hidden `<!-- ctxharness-report -->` marker and updated in place by the pinned `find-comment` and `create-or-update-comment` actions, as the secret scan comment is. Both comment steps continue on error, so a failed API call loses only the comment. A pull request from a fork or from Dependabot has a read-only token, so it gets a notice instead. The `ctxharness` job reads contents only. The comment and the drift issues are written by a second job, `ctxharness-report`, which holds `pull-requests: write` (only with `checksSummary = false`) and, with `options.ctxharnessIssues`, `issues: write` ([The ctxharness lockfile](#the-ci-tool-lock)). With neither to write, there is no second job.

### The drift issues

The comment goes when the pull request merges, so with `options.ctxharnessIssues` (`true` by default, [#529](https://github.com/pantheon-org/pantheon-scaffold/issues/529)) the job also keeps tracked issues for drift, the way `agnix` and `plumber` do. `ctxharness-report.sh` leaves a status (`drift`, `pass` or `unchecked`) and the log of each kind of finding in `ctxharness-state/` (`CTXHARNESS_STATE_DIR`), and the `File issues for agent-doc drift` step of `ctxharness-report` runs `.github/scripts/ctxharness-file-issues.sh` on them. There is one issue per kind, not one per run: `ctxharness scan: paths the agent docs name` and `ctxharness run: assertions in the config`, each of the issue type `Bug` and found by a hidden `<!-- ctxharness-drift: scan -->` or `run` marker in its body, or by its title when it was filed by hand.

| Run | Drift | No drift |
|---|---|---|
| A push to `main` | opens a missing issue; rewrites an issue whose log changed | closes the issue with a comment |
| A pull request from this repository | opens a missing issue; never edits one | closes nothing: the branch has not fixed `main` yet |
| A pull request from a fork or from Dependabot | files nothing: the token is read-only, and the notice step says so | files nothing |

A kind that was not checked (no agent doc, no `.github/ctxharness.yml`) is `unchecked` and closes nothing, so a broken run cannot close an issue. The body is deterministic, with no run link or pull request in it, so an unchanged log is not rewritten. The step is `continue-on-error`: an API failure, or a stored body that is not what was sent, fails the step and never the build, so ctxharness stays advisory. `ctxharnessIssues = false` renders the workflow and files as they were before: no `issues: write`, no step and no second script. The shared comment-and-issue recipe for all four reporting tools is [#530](https://github.com/pantheon-org/pantheon-scaffold/issues/530).

### The ctxharness files

`Builtins.toolingFiles(options)` renders the scripts; `Builtins.standardFiles(options)` seeds `.github/ctxharness.yml` and `.github/ctxharness-ignore`, which belong to the repository. With the `separate` layout the workflow key is `agent-docs`, and `without { "ctxharness" }` leaves the builtin out. The aislop gate stays as it is, blocking and with no comment: thoroc chose to keep aislop out of this report.

Checked by `crates/scaffold-package-tests/tests/ctxharness.rs` (the files, triggers, permissions, the pin, the comment guards, that nothing can fail the job, and `actionlint`), `ctxharness_lockfile.rs` (the mise install from the shared lock and the job that may not write) and `pkl/Builtins/ctxharness/tests/ctxharness-report.bats` (the script, with ctxharness stubbed) and `ctxharness-file-issues.bats` (the issue script against a fake `gh`: one issue per kind, a pull request never edits or closes, `main` refreshes and closes, the read-back and the duplicate rule).

Each workflow is compared with the pinned `pantheon-adr` copy under the P.1 rule, job ids and job names are compared (the required status checks depend on them), and `actionlint` runs over the render.

### What the typed model gained

- `Step.continue-on-error`, used by the Plumber action step.
- `Job.environment`, the deployment environment of a job (`name`, and `url` when it deploys). The pages deploy job uses it for `github-pages`.
- `Options.pages` (the `Pages` class), the site the pages builtin builds and deploys: the mise tasks, the artifact folder, the deploy mode and the jobs the build waits for.
- `Workflow.onComment`, a comment on the `on:` line. `pr-conventional-commits.yml` needs it when `options.conventionalCommitsEvent` is `pull_request_target`: `on: # zizmor: ignore[dangerous-triggers] ...` is a comment that zizmor itself reads. With the default, `pull_request`, there is no comment. The renderer fails if the comment is set and there is no `on:` line to put it on.
- `Options.appClientId`, the client id of the GitHub App that `pr-auto-rebase` and `release-automerge` mint their token from. A public identifier, not a secret. The default is the org's `pantheon-ai-bot` App, as the four repositories use it today. Since issue #183 it sits with `appName` (the App's name in the mint step, the headers and the upgrade commit identity), `appClientIdSecret` (read the client id from a secret instead), `appPrivateKeySecret` (the private key's secret name) and `appCredentials = "optional"` (the "not configured" guard): see [adopting.md](adopting.md#tokens-and-secrets).
- Two pins in `Pins.pkl`: `actions/create-github-app-token` v3.3.0 and `getplumber/plumber` v0.7.16, each the commit of a release tag (checked against GitHub).

### Comments that a tool acts on

P.1 ignores comments, so a render that dropped `# zizmor: ignore[...]` would pass P.1 and then fail zizmor in the real repository. `compare_directives` in `crates/scaffold-core/src/equality.rs` compares those comments as a second check next to P.1, and every wave A workflow passes both. A `zizmor` comment inside a `run:` script is part of the script and is covered by the byte comparison. Other comments (explanations, section labels) are lost in the render, which P.1 allows. The top comment block of each workflow is kept as the `header`.

### Rendered text differs from the files in two harmless ways

`YamlRenderer` writes the key `on` quoted (`'on':`), because `on` is a YAML 1.1 boolean, and it drops the comments that sit between keys. Both parse to the same data, and GitHub accepts the quoted key.

### The GitHub App already exists

`pr-auto-rebase.yml` and `release-automerge.yml` already mint a token from a GitHub App, `pantheon-ai-bot` (the client id is in the workflow). So an App exists in the organisation. Whether it is the App the plan's P.4 asks for is for the owner to decide.

### Not in wave A

`.github/actionlint.yaml` is in three of the four repositories but not the library repository. It only ignores findings in the `cargo-dist`-generated `release.yml`, so it belongs with the `binary` toggle (phase 5).

A note in the `scan-plumber.yml` header: since 0.1.4 it ends with "Generated by pantheon-scaffold from pantheon.pkl: change it there, not in this file." It is the one canonical change of the Phase 7 benefit test (task 7.6): it is in no repository's copy, reaches all four as a comment-only difference, and is the only workflow with it.

## The no-cache-files Builtin

A folder that a tool writes (a build, a package manager, a test runner, the scaffold's own package cache) must not be committed: once it is, it stays in the history for good. `.gitignore` stops the usual accident, but not `git add -f`, a commit from the web editor or a bot ([issue #209](https://github.com/pantheon-org/pantheon-scaffold/issues/209)). The builtin is on for every repository, and runs one script in three places, so they give the same answer:

| Where | What it runs |
|---|---|
| `.github/workflows/ci-no-cache-files.yml`, job `No Cache Files` | `bash .github/scripts/check-no-cache-files.sh --tracked` on every pull request to `main` and every push to `main`. No path filter, so it always reports a conclusion and can be required. Offline, no build, five minutes at most |
| The `no-cache-files` step of the `hk` pre-commit hook (`.github/hk.shared.pkl`) | the same script on the staged files. A deletion being committed is not checked, so removing a cache folder is always allowed |
| `render` (and `upgrade`, which ends in one) and `doctor` | the runner reads the folder list from the script's `cache_dirs` line in the contract, lists what git tracks, and prints one `warning:` per tracked cache folder, with the fix, before anything is written. It never changes an exit code ([doctor.md](doctor.md#what-it-reports)) |

The script matches whole folder names at any depth (`target/` and `crates/a/target/`, not `target.md` or `my.cache/`), and a name with a slash matches only those folders in that order. It names the outermost match once, and prints `git rm -r --cached <folder>` and the `.gitignore` line that fix it.

The list follows `options.ecosystem`, and matches the folders the `gitignore` builtin ignores (it also ignores a few files, such as `.env`, which are not caches):

| Ecosystem | Folders |
|---|---|
| `rust` | `target`, `mutants.out`, `mutants.out.old` |
| `typescript` | `node_modules`, `dist`, `coverage` |
| `python` | `__pycache__`, `.venv`, `.pytest_cache`, `dist` |
| `go` | `dist` |
| every ecosystem | `.cache`, `.pkl-gen/cache`, `.rumdl_cache` |

A repository that commits one of these on purpose (a JavaScript action that ships `dist/`) leaves the builtin out with `without { "no-cache-files" }`, or replaces the list in a Preset: the script is a template whose one value is `cacheDirs`, the folders separated by spaces, so `Presets.amendContext(files, ".github/scripts/check-no-cache-files.sh", new Mapping { ["cacheDirs"] = "node_modules .cache" })` changes it. The runner's warning reads the rendered script, so it follows the Preset too. The workflow key is `no-cache-files`. `Builtins.toolingFiles(options)` renders the script, so a repository that spreads only `standardFiles` gets a workflow that calls a script it does not have: add the `toolingFiles` spread, or leave the builtin out. Ported from `pantheon-org/tekhne` at c8416e9. [ADR-0032](adr/0032-warn-about-a-tracked-cache-folder-from-the-rendered-script.md) records why the runner reads the list from the script.

Checked by `crates/scaffold-package-tests/tests/no_cache_files.rs` (the files, the folder list of each ecosystem, `without`, the job and its triggers, `actionlint`), `pkl/Builtins/no-cache-files/tests/check-no-cache-files.bats` (the script), the `cache_folders` unit tests of `scaffold-core` (the list, the matching, the warning) and `pkl/Builtins/no-cache-files/tests/no-cache-files.feature` (`render` and `doctor` on a repository that tracks a cache folder).

## The conflict-markers Builtin

A conflict resolved by hand can leave a merge-conflict marker behind in a file that no other check parses (Markdown, a seed file, a comment), and it then lands with every check green ([issue #675](https://github.com/pantheon-org/pantheon-scaffold/issues/675)). `options.conflictMarkers = true` renders one script that runs in two places:

| Where | What it runs |
|---|---|
| `.github/workflows/ci-conflict-markers.yml`, job `Conflict Markers` | `bash .github/scripts/check-conflict-markers.sh --tracked` on every pull request to `main` and every push to `main`. No path filter, so it always reports a conclusion and can be required. Offline, no build, five minutes at most |
| The `conflict-markers` step of the `hk` pre-commit hook (`.github/hk.shared.pkl`) | the same script on the staged files, after `--`. It reads the staged text (`git grep --cached`), not the working tree, so a marker fixed on disk but not staged still fails and a deleted file has nothing to check |

A marker is a line that starts with seven `<` or seven `>` followed by a space or the end of the line, or a line of exactly seven `=`: the regular expression `^(<{7}( |$)|>{7}( |$)|={7}$)`, from `Nitjsefnie/Overflow` (MIT). The script lists each `path:line` and how to fix it. It exits 0 when clean, 1 on a marker, 2 on a usage error and 3 when `git` could not search, so a search that did not run is never read as a clean tree.

It is off by default because of what the expression cannot tell apart:

- a Markdown heading underlined with exactly seven `=` is reported: make the underline longer or shorter;
- the `|||||||` base marker of the `diff3` conflict style is not matched, and neither is a marker line that ends in a carriage return.

Turning it on reaches nothing else. Setting the option while `options.without` names `conflict-markers` stops the render with an error that names both. Leaving `hk` out keeps the workflow, which a hook bypass (`git commit --no-verify`, a web-editor commit) cannot skip; make `Conflict Markers` a required check of the repository's ruleset for it to refuse a merge. The workflow key is `conflict-markers`. Keeping it on by default is recorded as not doing (`conflict-markers-on-by-default` in [not-doing.yaml](not-doing.yaml)).

Checked by `crates/scaffold-package-tests/tests/conflict_markers.rs` (nothing without the option, the three files with it, the verbatim script, the option error, the job and its triggers, `actionlint`), `pkl/Builtins/conflict-markers/tests/check-conflict-markers.bats` (the script, including `git` failing with 2 and 128) and `pkl/Builtins/conflict-markers/tests/conflict-markers.feature` (`render` with the option on, off and left out).

## The file-size Builtin

Nothing stops a source file from growing past what a reviewer can hold in their head ([issue #343](https://github.com/pantheon-org/pantheon-scaffold/issues/343)). `options.fileSizeLimits = true` adds a ratchet: a pull request may not grow a file past the larger of its limit and the size it had on the base branch. A file already over its limit may shrink or stay the same, so a repository turns it on without splitting anything first. It renders:

| File | What it is |
|---|---|
| `.github/workflows/ci-file-size.yml`, job `File Size` | `bash .github/scripts/check-file-sizes.sh HEAD^1` on every pull request to `main`. `HEAD^1` of GitHub's merge commit is the base branch. No path filter, so it can be required |
| `.github/scripts/check-file-sizes.sh` | The check, for bash 3.2 and git. Run it by hand as `bash .github/scripts/check-file-sizes.sh`, which compares with `origin/main` |
| `.github/file-size-limits.conf` | Your limits. It is seeded once and `upgrade` leaves your edits alone |

### The limits

```text
exclude **/vendor/**
3000 crates/legacy/**
1000 **/*.rs
800 **/*.ts
```

A line is `<lines> <glob>` or `exclude <glob>`. The globs are git's: `**/` matches any depth and `*` does not cross a `/`. The first limit line that matches a file gives its limit, so put a folder's line above the general one. An excluded file is never checked. A file no line matches is not checked. The seeded file holds 1000 for the common source extensions and excludes `node_modules`, `vendor`, `dist` and `generated`.

### What is counted

- Every line, blank lines, comments and inline tests included, of the committed file. Binary files are skipped.
- Only files the pull request adds or changes. The rest of the tree is never read.
- A renamed file keeps the size it had under its old name, as long as git sees it as a rename (at least half of it unchanged). A file split into a new one is a new file, and must be within its limit.

The check exits 1 when a file grew past its limit, and 2 when it could not check: the base is not a commit, the limits are missing, a line is not valid or there is no limit line at all. The limits are read from the pull request's own tree, so a change to them is in the diff for a reviewer to see.

### Turning it on

1. Set `fileSizeLimits = true` in `options` of `.scaffold/config.pkl`.
2. Run `pantheon-scaffold render`.
3. Edit `.github/file-size-limits.conf`, then run `pantheon-scaffold doctor`. It warns when the limits cover no tracked file, or a line that names a folder matches nothing.
4. Commit the files. Add `File Size` to the required checks of your ruleset for it to refuse a merge.

Setting the option while `options.without` names `file-size` stops the render with an error that names both. The workflow key is `file-size`. The ratchet follows `scripts/check-file-sizes-core.mjs` of block/buzz at 5414efb.

Checked by `crates/scaffold-package-tests/tests/file_size.rs`, `pkl/Builtins/file-size/tests/check-file-sizes.bats`, `pkl/Builtins/file-size/tests/file-size.feature` and the `file_size` unit tests of `scaffold-core` (the `doctor` warnings).

## The shell-scripts Builtin

A repository that adds a shell script of its own has nothing in CI that checks it: ShellCheck runs only in the `hk` pre-commit hook, which can be missing or skipped ([issue #1100](https://github.com/pantheon-org/pantheon-scaffold/issues/1100)). `options.shellScripts = true` renders:

| File | What it does |
|---|---|
| `.github/workflows/ci-shell-scripts.yml`, job `Shell scripts` | installs the locked `bats`, `jq` and `shellcheck`, then runs both tasks below on every pull request to `main` and every push to `main`. No path filter, so it always reports a conclusion and can be required |
| `.github/scripts/check-shell-scripts.sh` | runs ShellCheck on every tracked `.sh`, `.bash` and `.bats` file. It also fails when a file in `.github/scripts/` that the scaffold does not own is not a `<name>.sh` directly in that folder with a `tests/shell/<name>.bats` that holds a test |
| `tests/shell/test_helper.bash` | the shared setup for a bats test: a private folder and `$HOME`, stand-in commands, assertions and a throwaway git repository. `gh` and `curl` fail until the test stubs them, and the `GIT_*` variables of a git hook are cleared, so a test cannot reach the network by accident or write to your repository |
| `bats` and the tasks `lint:shell` and `test:shell` in `.mise.toml` | the same two steps, to run locally |

To turn it on:

1. Set `shellScripts = true` in `.scaffold/config.pkl`, then run `pantheon-scaffold render`. If you already have a `tests/shell/test_helper.bash`, the render refuses to replace it: move your own helpers to another file first.

2. Run `mise lock`, so `mise.lock` names `bats`. Without it the job fails at `mise install --locked`.

3. Stage the new files (`git add -A`) and run `mise run lint:shell`. It names each script that needs a test and each ShellCheck finding. Leave out fixtures that are bad on purpose with `shellScriptsExclude { "crates/*/tests/fixtures/**" }`.

4. Add the tests it asks for, and run `mise run test:shell`:

   ```bash
   #!/usr/bin/env bats

   setup() {
     load test_helper
     common_setup
   }

   @test "my-script: labels the pull request" {
     stub gh ':'
     run bash "$SCRIPTS/my-script.sh" 7
     [ "$status" -eq 0 ]
     assert_called "gh pr edit 7"
   }
   ```

5. Make `Shell scripts` a required check of the repository's ruleset for it to refuse a merge.

What it does and does not check:

- A script the scaffold owns is linted but needs no test, because it is tested here. One the scaffold only seeded is yours, so it needs one. The script reads which is which from `.scaffold/manifest.json`.
- `shellScriptsExclude` applies to the lint only: a script in `.github/scripts/` still needs its test.
- A shell file outside `.github/scripts/` is linted and needs no test.
- ShellCheck's SC2030 and SC2031 are off for `.bats` files, because bats runs each test in its own subshell and they report every variable two tests set.
- The lint exits 0 when clean, 1 on a finding or a missing test, and 2 when it could not check (a missing tool, an unreadable manifest, no shell file), so a check that did not run never passes.

It is off by default, because it can fail on scripts a repository already has. Setting the option while `options.without` names `shell-scripts` or `mise` stops the render with an error, and so does `shellScriptsExclude` without it. The workflow key is `shell-scripts`. This repository turns it on for the lint and drops the test step in `presets/own-shell-scripts.pkl`, because its tests need more tools and run in `ci-shell-tests.yml`.

Checked by `crates/scaffold-package-tests/tests/shell_scripts.rs` (nothing without the option, the files, the pin and the tasks with it, the option errors, the job and its triggers, `actionlint`), `pkl/Builtins/shell-scripts/tests/check-shell-scripts.bats` and `test-helper.bats` (the script and the helper) and `pkl/Builtins/shell-scripts/tests/shell-scripts.feature` (`render` with the option on, off and left out).

## The evaluated-projects Builtin

A repository that evaluates an outside project for ideas writes the answer once, in a Spike, and does not learn that the project has changed since ([issue #1120](https://github.com/pantheon-org/pantheon-scaffold/issues/1120)). `options.evaluatedProjects = true` renders:

| File | What it does |
|---|---|
| `.github/workflows/repo-evaluated-projects.yml`, job `Evaluated projects` | runs the script at 04:43 UTC on 1 January, April, July and October, and by hand. GitHub can drop a scheduled run, so it tries again on the 2nd and the 3rd. The token can read the contents and write issues |
| `.github/scripts/evaluated-projects.sh` | compares each project with the commit reviewed last, and keeps one issue, "Review what changed in evaluated projects", that lists the changed ones |

The list of projects is the issues themselves. To follow a project, put this section in the issue that evaluates it, open or closed:

```markdown
## Reviewed

| Source | Commit | Version | Date | Outcome |
|---|---|---|---|---|
| https://github.com/owner/name | 0123456789abcdef0123456789abcdef01234567 | v1.2.0 | 2026-11-25 | nothing to borrow |
```

- **Each review adds a row under the last one.** The last row is the baseline.
- **Source** is a bare `https://github.com/<owner>/<name>`, or `https://arxiv.org/abs/<id>` for a paper.
- **Commit** is the full SHA on the default branch. For a paper it is `none`, and **Version** is the one reviewed, such as `v2`.
- **Not reviewed yet:** `none` in Commit, Version and Date. The project is counted and not compared.
- **To stop following a project,** start the outcome with `stop tracking:` and the reason.

What it does and does not do:

- It reports counts of commits and of distinct commit titles, new tags, the names changed at the top level and a compare link. It does not judge whether a change is worth borrowing. A project whose many commits share one title is usually an automatic update.
- A project is cloned without its file contents, and nothing in it is run. Its text is untrusted: a commit title never reaches the report, and a tag or folder name does only when it is made of plain characters.
- A project that cannot be read is listed as not compared and fails the run, so it never passes for unchanged. So does a malformed table, which is named by its issue. The other projects are still reported.
- A reviewed commit that is no longer in the project's history is reported, because its changes cannot be counted.
- Only issues whose author has write access to the repository are read. The permission comes from the collaborator permission API, as in the issue review.
- A quarter that has its report is left alone by the schedule. A run by hand refreshes the open report, which clears its ticked boxes. The report closes itself at the next run that finds every baseline current.
- To try the script by hand without writing, set `DRY_RUN=true` or `DRY_RUN=1`: it prints the report. A value it does not know stops it with exit 2 before the first request.
- The report is a `Spike` with `Priority` Low and `Effort` Medium where the organisation has them and the repository variables `PRIORITY_FIELD_ID` and `EFFORT_FIELD_ID` hold the field ids, as for the cargo-deny report ([how to set them](#the-issue-field-variables-builtin)).

It is off by default, because it writes to the tracker. Setting the option while `options.without` names `evaluated-projects` stops the render with an error. The workflow key is `evaluated-projects`.

Checked by `crates/scaffold-package-tests/tests/evaluated_projects.rs` (nothing without the option, both files with it, the option error, the triggers, the permissions, `actionlint`), `pkl/Builtins/evaluated-projects/tests/evaluated-projects.bats` (the script, against local repositories in place of github.com) and `pkl/Builtins/evaluated-projects/tests/evaluated-projects.feature` (`render` with the option on, off and left out).

## The issue-field-variables Builtin

A workflow that opens an issue sets its Priority and Effort only when it knows the ids of the organisation's issue fields. It reads them from the repository variables `PRIORITY_FIELD_ID` and `EFFORT_FIELD_ID`, and an unset one leaves the field empty. The `cargo-deny`, `evaluated-projects` and `pr-agent` Builtins read them. `options.issueFieldVariables = true` renders what sets them ([issue #1167](https://github.com/pantheon-org/pantheon-scaffold/issues/1167)):

| File | What it does |
|---|---|
| `.github/scripts/issue-field-variables.sh` | looks up the ids of the fields named `Priority` and `Effort` in the organisation that owns the repository, compares them with the two variables, and sets the ones that are missing or wrong |
| `.mise.toml`, task `issue-fields:variables` | runs the script |

To set the variables, a person with write access to the repository does this once, from a clone of it:

1. Run `gh auth status`. The line **Token scopes** must list `repo` and `read:org`. If one is missing, run `gh auth refresh -s repo,read:org` and follow the prompt.
2. Run `mise run issue-fields:variables`. It prints one line for each variable, such as `PRIORITY_FIELD_ID: not set -> 123`, and changes nothing.
3. Run `mise run issue-fields:variables -- --apply`. It prints `set to` and the id for each variable it wrote.
4. Run step 2 again. Both lines now say `already`.

When it fails, it exits 1 and says why:

- `could not read the organisation's issue fields`: the sign-in lacks `read:org`, or the repository belongs to a personal account. The script reads the fields of an organisation only.
- `the organisation has no issue field named ...`: the field was renamed or removed. An owner of the organisation opens its **Settings**, clicks **Issue fields** in the **Planning** section of the sidebar, then **New field**. Nothing was changed.
- `could not read the repository's variables` or `could not set ...`: the sign-in lacks the `repo` scope, or write access to the repository.

The variables do not expire. Run the task again when a field is deleted and made again, because it then has a new id. The deprecated `READINESS_FIELD_ID`, which only `cargo-deny` reads, is not set.

No workflow runs the script: the token of a workflow cannot write variables. It is off by default. Setting the option while `options.without` names `issue-field-variables` or `mise` stops the render with an error.

Checked by `crates/scaffold-package-tests/tests/issue_field_variables.rs` (nothing without the option, the script and the task with it, the option errors), `pkl/Builtins/issue-field-variables/tests/issue-field-variables.bats` (the script, against a fake `gh`) and `pkl/Builtins/issue-field-variables/tests/issue-field-variables.feature` (the render).

## The telemetry Builtin

A consumer that opts in reports its onboarding to this repository ([adoption.md](adoption.md), [ADR-0045](adr/0045-verify-adoption-reports-with-github-oidc-in-a-worker.md)). `options.telemetry` (`false` by default) renders the workflow and its script; with it off, a consumer gets neither and sends nothing. Leaving the Builtin out with `without { "telemetry" }` while the option is on stops the render with an error that names both.

The receiving end is this repository's own workflow, `repo-adoption-receiver.yml`: after it keeps a report it writes the rendered adoption page into the body of the "Adoption reports" issue, so the issue reads as a dashboard while the comments are deleted.

| Part | What it does |
|---|---|
| `.github/workflows/repo-telemetry.yml` | runs on a push to `main` that changes `.scaffold.pkl` or anything under `.scaffold/` (the config, the Presets and the manifest), the mise file or the workflow itself, once a week, and by hand. It builds the report, writes it to the job summary, and only then asks GitHub for an OIDC token and sends the report with it |
| The permissions | the job holds `contents: read` and `id-token: write` and no secret. A test fails if any other permission, a `secrets.` reference or an App-token action appears |
| The verifier | the report goes to a Cloudflare Worker with the OIDC token (audience `pantheon-scaffold-adoption`) as the bearer. The Worker checks the token, then posts the comment under the reporter App ([the guide](guides/deploy-the-adoption-verifier.md)) |
| `.github/scripts/send-adoption-report.sh` | `--print` builds the report from `doctor --json` and `check`: package and runner version, ecosystem, the option values that are text, numbers or booleans, the Builtins present (loaded), the ones among them that render a file (read from the manifest), and left out, the Preset file names, the count of drifted files and whether `check` passes. `tools` is an empty list until the tool detection of [#488](https://github.com/pantheon-org/pantheon-scaffold/issues/488) exists. `--send` requests the OIDC token and posts the report to the verifier; it refuses with a message naming `id-token: write` when the job cannot request one |

What is not sent: file contents, secrets, commits and author names. A consumer reads the exact payload before anything leaves with `pantheon-scaffold telemetry --print` (which sends nothing and works with the option off; it needs `bash`, `jq` and a GitHub `origin` remote or `GITHUB_REPOSITORY`), and again in each run's job summary. `pantheon-scaffold telemetry` alone says what is sent.

The runner also says so at the points where an owner decides ([#551](https://github.com/pantheon-org/pantheon-scaffold/issues/551)):

| When | What the runner does |
|---|---|
| `init --write` or `migrate --write` at a terminal | says what is sent, asks `[y/N]` once and writes `telemetry = true` or `false`. `--telemetry` or `--no-telemetry` answers without a question. With nobody to ask and no flag, nothing is written and the run says so |
| The option is turned on | `init`, `migrate` and the first `render` print the report |
| `upgrade` | a config that never says `telemetry` gets a `note:` naming the option. Either answer silences it |
| `render`, `check`, `doctor` | warn when the option is on and the report job has no `id-token: write` (a Preset can remove it), or no `repo-telemetry.yml` is rendered. The warning does not change a verdict |

## The branch-skew Builtin

CI tests a pull request merged with `main`; the `hk` pre-push hook tests the branch alone. When `main` changed a file the branch also changes, both runs can be green and the merged result red, and the failure arrives after the push ([issue #344](https://github.com/pantheon-org/pantheon-scaffold/issues/344)). It is likelier here than in most repositories, because parts of the test suite read the whole tree rather than the files a change touched. The builtin is on for every repository and renders two things:

| File | What it holds |
|---|---|
| `.github/scripts/check-branch-skew.sh` (through `Builtins.toolingFiles(options)`, executable) | Fetches `origin main` quietly, and when `origin/main` is not an ancestor of `HEAD`, compares the files `main` changed since the merge base with the files the branch changed. A file in both fails the push: the script names each one and prints `git merge origin/main` as the fix. A rename counts under both its paths |
| The `branch-skew` step of the `hk` pre-push hook (`.github/hk.shared.pkl`) | `bash .github/scripts/check-branch-skew.sh`, with no file list: it compares commits, not staged files |

The script is silent and exits 0 when there is nothing to compare: on `main` or `master`, on a detached `HEAD`, when `origin` cannot be fetched (offline, or no `origin` remote), when `origin/main` is already an ancestor of the branch, when the two share no history, and when `main` moved but touched no file the branch changed. It reads the base branch as `main`.

A repository that does not want the check leaves the builtin out with `without { "branch-skew" }`: the next render deletes the script and drops the step from `.github/hk.shared.pkl`. Adapted from `block/buzz` at 5414efb (`scripts/check-branch-skew.sh`). Its companion warn-only lane for a push of a ref that is not the checked-out `HEAD` is not ported: that lane exists because buzz's checks are path-scoped, and these are not ([issue #206](https://github.com/pantheon-org/pantheon-scaffold/issues/206)).

Checked by `crates/scaffold-package-tests/tests/branch_skew.rs` (the script, the step, `without`, another ecosystem), `pkl/Builtins/branch-skew/tests/check-branch-skew.bats` (the script against a bare `origin` on disk), `crates/scaffold-package-tests/tests/own_hk.rs` (this repository's hand-written `hk.pkl` runs the same step) and `pkl/Builtins/branch-skew/tests/branch-skew.feature` (`render` with the builtin on and left out).

## The issue-forms Builtin

`Builtins.workflowFiles(options)` renders `.github/ISSUE_TEMPLATE/` for every repository: `config.yml` and five forms, one for a bug, an enhancement, a spike, a documentation problem and a question. The six files are generated as `content` in `pkl/Builtins/issue-forms/Builtin.pkl`, with no `.j2` asset; a Preset changes them with `Presets.amendFile`, not `Presets.amendContext`. A person opening an issue in the web UI is asked for the house shape (`Gap`, `Evidence`, `Proposed change`, `Consumer impact`, `Acceptance criteria`, `Conditions of satisfaction`; the bug form asks for its own sections instead) instead of a blank box. The forms apply to the web UI only: `gh issue create` and the API bypass them, so [the `issue` skill](../.agents/skills/issue/SKILL.md) tells an agent which headings to write, and [docs/issues.md](issues.md) covers both paths and the five types.

`config.yml` sets `blank_issues_enabled` from `options.blankIssues`, `false` by default, so the web UI offers the forms and no blank issue. It also links to the form of this repository that proposes a Builtin ([presets.md](presets.md#preset-builtin-or-a-file-of-your-own)); a Preset can drop the link, as `presets/issue-forms.pkl` does here. `options.issueComponents` adds an **Affected part** dropdown to every form, one option per entry, and an empty list (the default) renders no dropdown; this repository lists its eight parts. An entry that is empty, repeated, or carries a double quote, a backslash or a newline stops the render with an error naming the option, and either option set while `options.without` leaves out `issue-forms` is an error too. A repository that is not Rust gets "the version of the language runtime or toolchain" in the bug form instead of the Rust version; the rest of the forms are identical. With `options.bdd` the Acceptance criteria field of the bug and enhancement forms asks for Given/When/Then scenarios written as checkbox items ([the bdd Builtin](#the-bdd-builtin)).

Each form sets its native issue type with the `type:` key — `Bug`, `Feature`, `Spike`, `Documentation` and `Question` — and applies no label. The type carries the kind, the `Priority` and `Effort` issue fields carry the two axes, and `sync-labels` deletes the ten labels they replaced, listed in `.github/labels.retired.txt` ([ADR-0028](adr/0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md)). `.github/labels.txt` therefore keeps only the labels an app applies (plus `needs-human` with `options.backlogIssue`): the package gives it two lines fewer than the pantheon-adr copy (`bug` and `enhancement`), and `crates/scaffold-package-tests/tests/workflows_a.rs` appends those two lines back before it compares the rest of the file with the pinned copy. This repository adds its own `tech-debt` label through `presets/labels.pkl`, so `sync-labels` creates it here without the Builtin giving it to consumers. `Spike`, `Documentation`, `Question` and `Dashboard` are account settings rather than files: [`.github/issue-types/`](../.github/issue-types/README.md) declares them, and a repository in an account that lacks them types those forms' issues as `Task`. `Dashboard` has no form and marks generated pages the backlog leaves out. Issue forms are read from the default branch, so a form added by an upgrade appears in the web UI only after the render is committed to `main`.

## Wave B: the workflows whose differences are decided

Decision 74 settled how the four repositories differ, so these builtins take options and render each repository's own file.

| Builtin | Renders | What varies |
|---|---|---|
| `Builtins.releasePlease(options)` | `release-please.yml` | `binary`: with a binary it also checks out and runs `tag-release.sh`, which tags the crate version and then moves its merged release pull request from `autorelease: pending` to `autorelease: tagged`. `releaseShape` selects the header; `draft` also renders `publish-release.sh`; the seeds `.github/release-please-config.json` and `.github/release-please-manifest.json` are rendered once (`seedReleaseConfig`). `crateName` appears in the header and in the cargo-dist seed. |
| `Builtins.releaseBump(options)` | `release-bump.yml` | only with `versionFile` (and `releaseShape = "draft"`): sets the version in that file to the next patch after a verified release, through a pull request the App token opens and merges. A check of that pull request cancelled with nothing failed has its run re-run once, with the workflow token (`actions: write`). Its script `release-bump.sh` is rendered from a template. |
| `Builtins.zizmor(options)` | `scan-zizmor.yml` | `binary`: reads `.github/scan-zizmor.yml`. `compositeAction`: also scans `action.yml`. The command in the header follows both. |
| `Builtins.agnix(options)` | `scan-agnix.yml` | `skills`: the first sentence of the header. |
| `Builtins.aislop(options)` | `scan-aislop.yml` | `options.alwaysRun` turns its path policy off |
| `Builtins.rustCi(options)` | `ci-rust.yml` | `features = "all"`: `--all-features` in clippy, build and test, and an extra build with the default features. Every render has a `Cache cargo` step after the toolchain install: `Swatinem/rust-cache`, pinned in `Pins.pkl`, which caches the cargo registry and `target/`. |
| `Builtins.analysisFiles(options)` | `.agnix.toml`, `.github/dependabot.yml` or `.github/renovate.json5`, `.github/scan-zizmor.yml` | `skills` (first line of `.agnix.toml`), `updater` (which of the two updaters), `gitDependencyIgnore` (the `ignore` list), `binary` and `compositeAction` (which zizmor config, or none). |

### Options added to the typed model

`binary`, `skills`, `compositeAction`, `crateName` and `gitDependencyIgnore`. They are only what these builtins need to render the four repositories. Phase 5 turns the first three into the documented toggles and tests each one on and off.

### One place for the versions

`scan-agnix.yml` pins agnix's version and SHA-256 and `scan-zizmor.yml` pins zizmor's version, and `.mise.toml` pins agnix and zizmor too, while their builtins are present. They now all come from `pkl/Tools.pkl`. aislop's version is in the lockfile below, not in `Tools.pkl` or `Pins.pkl`. `Tools.pkl` ends the "keep in sync with the workflow" comments the repositories carried. The SHA-256 belongs to the agnix version, so they change together.

### The CI tool lock

The `aislop` and `ctxharness` jobs install their tool and Node, and the Rust job installs cargo-shear alone with `options.rustUnusedDeps` and cargo-nextest alone with `options.rustNextest`, with mise from `.scaffold/mise/`: `mise.toml`, `mise.lock` and the npm dependency graphs under `.mise/locks/`, apart from the repository's own mise config ([ADR-0093](adr/0093-install-the-ci-tools-from-one-mise-config.md), [#995](https://github.com/pantheon-org/pantheon-scaffold/issues/995)). Each job copies the folder to the runner's temporary folder, runs `mise install --locked node npm:<tool>` there, puts that Node on the `PATH` and runs that copy of the tool (`AISLOP_BIN`, `CTXHARNESS_BIN`). Both jobs can only read. `ctxharness` hands `comment.md` and `ctxharness-state/` to `ctxharness-report` as an artifact, kept one day and unpacked outside that job's checkout, so no installed package can change a script that runs with a write token. `mise.toml` excepts one release, `expo-doctor@1.20.6`, from mise's publisher trust policy; the ADR says what was checked.

The files are owned. Each Builtin declares its tool in `pkl/Builtins/<name>/CiTool.pkl`, with the tool's part of `mise.lock` and its dependency graph in `ci-tool/` beside it, and `pkl/Builtins/mise/Ci.pkl` composes `.scaffold/mise/` from the declarations of the Builtins that are present. It declares Node itself, for the tools that run on it; a tool with `node = false` needs none. Renovate is turned off for the rendered copy. They render whether or not the `mise` Builtin is present, because the jobs that need them belong to other Builtins.

A Preset can add a tool, or replace one with its lock and graph, and then install it in a job of its own with `Ci.installSteps(tool, "VARIABLE")`:

```pkl
import "package://…#/Builtins/mise/Ci.pkl"

files = Ci.withTool(Builtins.toolingFiles(options), "my-tool", myTool)
```

`myTool` is a `Ci.Tool`: `key` (`npm:<package>`), `bin`, `version`, `lock` (the `[[tools.…]]` blocks `mise lock` wrote) and `graph` (the graph's files, by name). Set `node = false` for a tool that does not run on Node.

To add a tool to the package, add a `CiTool.pkl` and its `ci-tool/` files to the Builtin; nothing else lists it. To move a tool, change its version in `pkl/Tools.pkl` (with its verified date), render, then lock a copy of the folder outside the checkout, from the repository root:

```sh
cp -r .scaffold/mise /tmp/relock && cd /tmp/relock
rm -rf mise.lock .mise
mise trust mise.toml && mise lock
```

Use the mise version of `Tools.mise`. Copy the tool's blocks of `/tmp/relock/mise.lock` into its `ci-tool/mise.lock` (Node's into `pkl/Builtins/mise/ci/node.lock`) and the files of its graph folder into `ci-tool/`. The config's `minimum_release_age` keeps a release younger than seven days out. If `mise lock` reports a trust downgrade, review that release before changing the exception. Then render again, refresh the frozen baseline and commit. A test fails when the versions differ.

Renovate does not move these tools: the lock it would have to regenerate is split between the Builtins.

### How it is checked

Three renders stand for the three kinds of repository, each compared with that repository's own pinned file under P.1, with the job ids and names and the comments a tool acts on checked too:

- like `pantheon-adr`: a binary, a skill, the crate `adr`, git dependencies to ignore
- like the library repository (`pantheon-agentic-harness-dev-kit`): no binary, no skill, all features
- like `pantheon-skill-auditor`: a composite action (its `scan-zizmor.yml` and `.github/scan-zizmor.yml`)

The same `adr`-pinned file is also the file of `pantheon-journal` and `pantheon-skill-auditor` for `agnix`, `aislop` and `rust-ci`. `scan-aislop.yml` differs from the pinned copy by its job's steps, which the comparison replaces first (`with_the_locked_install` in `crates/scaffold-package-tests/tests/workflows_b.rs`). `ci-rust.yml` equals the pinned copy except for the `Cache cargo` step (#234) and the changed-path policy (#206), which the comparison removes first (`without_cargo_cache_step` and `without_path_policy` in `crates/scaffold-package-tests/src/pkg.rs`); its `scan-agnix.yml` install step also retries its download (#514), which `without_download_retry` turns back into the single `curl` call; `scan-agnix.yml` also moves its write permissions from the workflow to its job so the classifier job does not inherit them, which the comparison moves back first; the rendered `.github/plumber.yaml` has one line more for the same reason, next to the `jdx/mise-action` line. `release-please.yml` differs between the three repositories with a binary only in a comment that names the crate.

`actionlint` is run over the rendered workflows of the `adr`-like and the library-like render. Five new pins are each the commit of a release tag.

### Comment differences to expect

P.1 ignores comments. The header of each workflow is kept, and comments between keys are lost. The headers that depend on an option are built so that they never describe a file the repository does not have (the zizmor command, the agnix lead sentence). The wording of a header can still differ from a repository's own, and the real-repository render lists those.

### Built in Phase 5

Decision 74 settles how four more files are handled: `.gitignore` (the `target/` pick), `.coderabbit.yaml` (the skill folder is a parameter), `SECURITY.md` (seeded once) and `tag-release.sh` (the crate name is a parameter, and the `binary` variant of `release-please.yml` calls it). Phase 5 built them, with `ci-audit-skill.yml` and `release.yml`: see [feature-toggles.md](feature-toggles.md).

The `pr-agent` Builtin is the review bot of a repository that does not choose CodeRabbit (`options.reviewBot`, `options.prAgentProviders`): `pr-agent.yml`, a docker step pinned by digest, and `.pr_agent.toml`. It has no upstream copy to compare with, so it is checked by structure tests (`crates/scaffold-package-tests/tests/review_bot.rs`). Its `extra_instructions` carry two kinds of rule: what the rendered workflows must never do (unpinned actions, broad permissions, secrets on an untrusted trigger, and the Rust rules, which leave out an `expect` that names a guaranteed invariant, as `.agents/rules/rust.md` allows), and how to check a finding before reporting it — the file and line on the pull request's head, a fix only when a test fails without it, and only the issue the pull request closes as its scope. The second kind is the same judgement the shared [pull request findings skill](../.agents/skills/pr-findings-review/SKILL.md) asks a person to make, so the bot's review and a reviewer's agree on what counts as evidence. This repository's own pull requests run it with provider keys set; see [feature-toggles.md](feature-toggles.md#the-review-bot). Every comment says which model and provider wrote it ([#640](https://github.com/pantheon-org/pantheon-scaffold/issues/640)): the workflow sets `config.output_run_details`, so pr-agent 0.51.0 writes the model that answered into the "Agent run details" block of each comment and of the description, with "(fallback)" when a fallback took over (the model it reports is the one behind the final answer, not `config.model`). The step after the review runs `.github/scripts/pr-agent-served-by.sh` (tested by `pkl/Builtins/pr-agent/tests/pr-agent-served-by.bats`), which adds a `Provider` line under the model line, writes the same line to the job summary and raises a `::warning::` when a fallback served or the model is not the configured primary (`vars.PR_AGENT_MODEL`, else the rendered one). What it cannot tell: the provider comes from `prAgentProviders`, not from the response, so a gateway that routes a model elsewhere is not seen; it reads the English labels, so another `config.response_language` leaves the `Provider` line out; a comment pr-agent rewrites loses the line until the next run adds it; and a run with no new comment has nothing to read, so the step prints a notice. The review step is `continue-on-error`, so the job is green when every model failed; the same script then raises a `::warning::` and adds a job summary line that say no review was made ([#962](https://github.com/pantheon-org/pantheon-scaffold/issues/962)). It does so when the outcome of the review step is `failure`, the event asks for a review (a pull request event, or a comment that starts with `/review`) and no new comment has run details. A description that was written is not a review, so it does not stop the warning. A step that was cancelled, and a comment with a command that pr-agent does not know (`/release` fails the review step too), get the notice, because no review is missing. The job limit is worked out from `prAgentProviders`, so that a fallback has the time to write the review ([#1099](https://github.com/pantheon-org/pantheon-scaffold/issues/1099)): `/describe` and then `/review` can each wait for every model, for one call of 120 seconds and four waits of up to 30 seconds after a rejection. The workflow sets `config.retry_same_model_on_timeout` to `false`, because pr-agent otherwise calls a model that timed out once more. The limit counts a rejection as immediate. A model that takes almost 120 seconds to reject each of its five tries needs 12 minutes and not 4, so several such models in one run can still outlast the limit. Ticket compliance is reported only in the review comment: PR-Agent 0.51.0 has no setting that fails a check on a non-compliant verdict, and the action's exit status reflects command failures such as a provider outage, not compliance. Comments trigger the same workflow, and a concurrency group cancels before any job condition is read, so only a run that passes the job's condition and asks for a review (a pull request event, or a comment that starts with `/review`) shares the pull request's group; every other run has its own, and cannot cancel a running review ([#955](https://github.com/pantheon-org/pantheon-scaffold/issues/955)). The workflow therefore stays advisory and is not a required check; the duty to meet the issue a pull request closes is the rule in [pull-requests.md](../.agents/rules/pull-requests.md), not the table ([#335](https://github.com/pantheon-org/pantheon-scaffold/issues/335)).

**The CodeRabbit access issue ([#1134](https://github.com/pantheon-org/pantheon-scaffold/issues/1134)).** The last step of `pr-agent.yml` runs `.github/scripts/coderabbit-access-issue.sh` (tested by `pkl/Builtins/pr-agent/tests/coderabbit-access-issue.bats`), because rendering cannot remove the access of a GitHub App. It files one `Task` when `coderabbitai[bot]` commented on the pull request and the default branch has no `.coderabbit.yaml`, so the pull request that makes the switch files nothing. The title is the key: an open issue, or one closed as not planned or as a duplicate, stops it, and after a completed one only a pull request opened later files again. It reads the last 1,000 issues. A read that fails is a `::warning::` and files nothing. `set-issue-fields.sh` sets Priority `Medium` and Effort `Low` and moves the issue to the first planned Status; `baseFiles()` renders that script when `cargo-deny` or `pr-agent` is present. The step is `continue-on-error`, comes last so that CodeRabbit has had time to comment, and runs only with a provider key set, because without one pr-agent reviews nothing. The steps it writes are the ones in [feature-toggles.md](feature-toggles.md#removing-the-coderabbit-apps-access).

## The release dry run

`options.releaseDryRun` (on with `binary`) renders `.github/workflows/release-dry-run.yml`, so a build that breaks is found on the release pull request and not after the tag ([ADR-0056](adr/0056-dry-run-the-release-build-on-the-release-pull-request-in-every-repository-with-a-binary.md)). The `plan` job runs `dist plan --output-format=json` and passes `ci.github.artifacts_matrix` on, the matrix the generated `release.yml` builds from: one entry per artifact, with its runner, the packages a cross build installs (`cargo-zigbuild` for a Linux arm64 build on an x86 runner) and its `dist build` arguments. The build job runs each entry with `dist build` and nothing else. Two things follow. A target added to `dist-workspace.toml` is built with no change to the workflow, and every target builds the same way whatever its operating system. And nothing is published, because `--artifacts=local` writes the archives under `target/distrib/` and stops: the workflow holds `contents: read`, no secret and no `id-token`.

`options.windowsBinary` (off by default, needs `binary`) adds `x86_64-pc-windows-msvc` to the `targets` of `dist-workspace.toml`, with `windows-latest` in `[dist.github-custom-runners]`, so cargo-dist also builds a Windows `.zip` and the dry run builds it on the release pull request; the shell installer stays the only installer, and whether to add the `powershell` one or `aarch64-pc-windows-msvc` is not decided ([#235](https://github.com/pantheon-org/pantheon-scaffold/issues/235)). `release.yml` is generated, so after turning the option on, run `dist generate` and commit it, or `dist-check` fails.

Both jobs carry `if: startsWith(github.head_ref, 'release-please--')`, so a pull request from any other branch starts the workflow, skips the jobs and waits for no runner. The workflow is not a required check: a skipped job is neutral, and the release pull request is merged only after it has run. It needs the `dist` profile in `Cargo.toml` (`dist init` adds it) and a `dist-workspace.toml` in step with `release.yml`, which `release-dist-check.yml` checks. `Builtins.releaseDryRun(options)` returns the workflow for a repository that composes its own. This repository's own `ci.yml` does the same with `rust-binary` and the scaffold's release tool ([release-process.md](release-process.md#cutting-a-release)).

## Merged workflows (recipes)

A recipe renders one workflow file for a group of builtins, with a job for each. There are two, and both are on by default ([ADR-0048](adr/0048-render-the-analysis-and-testing-recipes-by-default.md)): `scan-analysis.yml` holds zizmor, agnix, aislop, plumber and ctxharness, and `ci-testing.yml` holds rust-ci, inline-scripts and scaffold-check. `options.workflowLayout` is the way back: `workflowLayout { ["analysis"] = "separate" }` renders `scan-zizmor.yml`, `scan-agnix.yml`, `scan-aislop.yml`, `scan-plumber.yml` and `ci-agent-docs.yml` instead, and `["testing"] = "separate"` renders `ci-rust.yml`, `ci-inline-scripts.yml` and `ci-scaffold-check.yml`. Every other builtin is one workflow file. The code is `pkl/Builtins/Recipes.pkl`, an internal module: a recipe is not a builtin, so it has no name in `options.without`.

A repository that already has the separate files is moved by its next `render` or `upgrade`, which deletes the ones it rendered and writes the merged one. One edited by hand is kept and no longer tracked, so its tool runs twice: `render`, `upgrade` and `check` warn, and `check --strict` fails. `check` also fails while a separate file that the manifest still records is there. `duplicateIgnore` silences the warning for a file you keep on purpose.

A recipe holds only builtins that share the workflow's trigger set. `audit-skill`, `dist-check` and `commit-types` stay separate files because their `paths` filters belong to the workflow file, not to a job. The merged jobs of `analysis` and `testing` are required checks, so they keep their pull-request trigger and gate at the job level on the union of the present jobs' path categories; leaving a job out with `without` narrows the union ([Changed-path policy](#changed-path-policy)).

### The analysis recipe

| What | In the merged workflow |
|---|---|
| Switching a tool off | `options.without`, by the tool's name (`zizmor`, `agnix`, `aislop`, `plumber`, `ctxharness`). The job goes, and the tool's config and script files follow the tool's own presence, as before. With all five left out no `scan-analysis.yml` is rendered. |
| Job ids and names | The same as the separate workflows (`zizmor`, `agnix`, `quality-gate` named `aislop quality gate`, `plumber` named `Plumber Score`, `ctxharness` named `ctxharness`), so the names of the required status checks do not change. The workflow is named `analysis`. |
| Permissions | The workflow holds `contents: read` only. The write scopes stay on the jobs that need them: agnix (`issues`, `pull-requests`) and plumber (`security-events`, and `issues` and `pull-requests` while `options.plumberComments` is on). `env` that agnix set on its workflow is on its job. The separate `scan-agnix.yml` now puts those write scopes on its job too, so the `changes` job it adds stays read-only. |
| Schedule | Plumber's weekly schedule is on the workflow. Every other job has `github.event_name != 'schedule'`, joined to its own condition in brackets (agnix: `(github.event_name != 'schedule') && (<its fork guard>)`), so only plumber runs on the schedule. Without plumber there is no schedule and no guard. |
| Changed paths | The workflow keeps its pull-request trigger and runs the classifier in `changes`; every job is gated on the union of the present tools' categories (`code`, `workflows`, `skills`), and leaving a tool out with `without` narrows it. `options.alwaysRun { "analysis" }`, or the name of one of its tools, turns the gating off. `ctxharness` is advisory: no path set gates it, because any moved path can break the agent docs, and it has no `-cancel-run` watcher, so its failure cancels nothing. |
| Concurrency | A pull request cancels its own older run. Every other run has its own group (`github.run_id`), so a push to main or a schedule run is never replaced by a newer one. This differs from the separate workflows, where aislop, zizmor and plumber cancel an older run on a push too. |
| Dependabot | `dependabot.yml` lists `scan-analysis.yml` in `exclude-paths`. A tool left out with `without` counts as a workflow the repository may keep itself, as in the separate layout. |
| Presets | The separate workflow keys are not in the mapping; amend a job of `analysis`. A Preset that names one is told the merged workflow and the job ([presets.md](presets.md#rules-and-limits)). |
| Switching | Changing the layout and rendering deletes the files that drop out and writes the new one. A separate file edited by hand is kept and warned about. |

How it is checked: `features/analysis.feature` (the behaviour through the runner) and `crates/scaffold-package-tests/tests/analysis_workflow.rs` (the merged jobs against the separate workflows: ids, names, steps, permissions, `if` strings; `actionlint`; Dependabot; `Shared.compose`). The 61-configuration baseline renders the merged files.

### The testing recipe

`ci-testing.yml` is one workflow with a job for each of `rust-ci`, `inline-scripts` and `scaffold-check`.

| What | In the merged workflow |
|---|---|
| Switching a check off | `options.without`, by the check's name (`rust-ci`, `inline-scripts`, `scaffold-check`). With all three left out no `ci-testing.yml` is rendered. A repository whose ecosystem is not Rust has no `rust-ci`, so the recipe holds the two checks it does have. |
| Job ids and names | The same as the separate workflows (`build-test` named `Build, test, lint`, `inline-scripts` named `Inline Scripts`, `check` named `Scaffold check`), so the names of the required status checks do not change. The workflow is named `testing`. |
| Triggers | The pull request and push of main that `rust-ci` and `inline-scripts` share. `scaffold-check` is a pull-request check, so its job keeps `github.event_name == 'pull_request'` inside its gating condition; the other two run on both. |
| Changed paths | The workflow keeps its pull-request trigger and runs the classifier in `changes`; every job is gated on the union of the present checks' categories (`code`, `rust`, `workflows`, `deps`), and leaving a check out with `without` narrows it. `options.alwaysRun { "testing" }`, or the name of one of its checks, turns the gating off. |
| Permissions and `env` | The workflow holds `contents: read` only; a builtin's workflow-level permissions and `env` move onto its job, and a job that had its own keeps them. `scaffold-check` keeps its `contents: read` and `GITHUB_TOKEN`. |
| Concurrency | `Shared.concurrencyPerRef`, the same as `rust-ci` and `inline-scripts` in the separate layout: a newer run on the same ref cancels an older one. |
| Dependabot | `dependabot.yml` lists `ci-testing.yml` in `exclude-paths`; a check left out with `without` counts as a workflow the repository may keep itself. |
| Presets | The three workflow keys are not in the mapping; amend a job of `testing` ([presets.md](presets.md#rules-and-limits)). |
| Toolchain check | `check-toolchain-version.sh` reads the `rustup` lines of each of `ci-rust.yml` and `ci-testing.yml` that exists, and fails when neither does, so it works in both layouts. In the merged file it also reads any `rustup` line of the other two jobs. |

How it is checked: `features/testing.feature` (the behaviour through the runner, including a repository that is not Rust and switching from separate to merged) and `crates/scaffold-package-tests/tests/testing_workflow.rs` (the merged jobs against the separate workflows: ids, names, steps, permissions, the `scaffold-check` condition, `actionlint`, the recipe list, Dependabot). The 61-configuration baseline renders the merged files.

## The reporting recipe

`agnix`, `plumber`, `ctxharness`, `secrets`, `scaffold-check` and `checks-summary` report through one recipe in `pkl/Builtins/Shared.pkl` (#530). `commentSteps` renders the find and create-or-update steps of one sticky comment and, for a tool that gives a `notice`, the step that says why there is none when the token is read-only (a fork or Dependabot). `issueStep` renders the step that keeps a tool's tracked issues, with the issue types as variables (`ISSUE_TYPE`, `WARNING_ISSUE_TYPE`); a script also applies `ISSUE_LABEL` or `WARNING_ISSUE_LABEL` when one is set; it never fails the job. A new tool adds one call, the text that marks its comment and the script that writes `comment.md`.

**Scaffold check report (#481).** A failed `Scaffold check` job on a pull request from the same repository writes to its job summary, or with `checksSummary = false` leaves as a comment, one report that names the failing step and the fix: `mise lock` for a stale lock, the drifted files and `pantheon-scaffold render` for drift. The next passing run replaces it; a pull request that never failed gets none, unless the check passed and printed a warning, such as a workflow that duplicates a Builtin. The report then lists the warnings (at most 50) and the job still passes ([#1105](https://github.com/pantheon-org/pantheon-scaffold/issues/1105)): with the checks notice the job needs a look, and with `checksSummary = false` the comment is posted. `scaffold-check-comment.sh` writes it.

**Advisory issue (#423).** On the schedule and a manual run, `scan-cargo-deny.yml` runs its `advisories` job, the only one with `issues: write`. `cargo-deny-report.sh` checks the advisories and, when that fails, opens or comments on the one open issue `cargo-deny: new security advisories` with the run URL and at most 50,000 bytes of output, then fails. A new issue is a `Bug` (without a type where the repository has none) with the sections `backlog check` requires, and `set-issue-fields.sh` sets Priority `Urgent`, Effort `Medium` and Readiness `Ready`, then moves the issue's native Status from the backlog to the repository's first status in the `planned` category (`Todo` by default), so a backlog page gated on the Status ranks it. A Status that cannot be read or set, or a repository with no planned status, is a warning in the run, and the issue stays filed with its fields. The field ids are the repository variables `PRIORITY_FIELD_ID`, `EFFORT_FIELD_ID` and `READINESS_FIELD_ID`; an unset one leaves that field empty with a warning.

**The checks notice (#858, [ADR-0070](adr/0070-sum-up-every-check-in-one-comment-from-a-workflow-run-workflow.md)).** With `options.checksSummary` (the default) no tool posts a pull request comment. Each writes its report to its job summary, and `pr-checks-summary.yml`, on `workflow_run` when a scaffold workflow that runs on pull requests finishes, keeps a notice at the end of the pull request's description, above every comment. The notice exists only when something needs action: a line per failed job (❌) or job that needs a look (⚠️), with a link and, for some tools, a fixed hint, and a count of the checks that passed. With `options.agentPolicy`, `Agent Policy` can be a required check: the ruleset drift check and `doctor` count it as produced by the gate's workflow. The notice also follows the gate: the gate runs on `workflow_run`, so the notice reads its `Agent Policy` commit status, and the gate's `run-name` holds the commit its run judged. A green pull request gets none; once every check passes, an earlier notice becomes `All checks pass.` A job needs a look when it passed and ran its step named `Needs a look` (Plumber with findings below Critical, ctxharness with drift, `Scaffold check` with warnings), or ended neither passed nor failed. Only the text between `<!-- checks-notice:start -->` and `<!-- checks-notice:end -->` is changed, and `check-pr-template.sh` does not count it as the author's text. A release-please pull request, a fork's and Dependabot's get no notice. A workflow of the repository's own is read only where a Preset adds its name to the follow list, as `presets/checks-summary.pkl` does here for `arbitre`, which needs a look when it reports a finding on a file the pull request changes. GitHub cannot pin a comment on a pull request (the REST endpoint answers `issue cannot be a pull request`), which is why the notice lives in the description. With `checksSummary = false`, or `checks-summary` in `without`, each tool posts its own comment as the sections above describe.

Checked by the bats tests of `pkl/Builtins/{checks-summary,scaffold-check,cargo-deny}/tests/` and the package tests of each tool.

## Local actions

`options.localActions` renders the steps of a job as a composite action under `.github/actions/`, which the job calls ([#910](https://github.com/pantheon-org/pantheon-scaffold/issues/910), [ADR-0085](adr/0085-render-a-jobs-steps-as-a-local-action-after-presets-apply.md)). It is empty by default, only `agnix` can be named, and this repository turns it on:

```pkl
options {
  localActions { "agnix" }
}
```

`render` then writes `.github/actions/agnix/action.yml` and puts the agnix scripts in the same folder instead of `.github/scripts/`. Taking the name out again removes them and puts the steps back in the workflow.

| Part | Where it is |
|---|---|
| Job id, check name, `needs`, `if`, `permissions`, `timeout-minutes`, `env` | The workflow, unchanged |
| Every step up to the last checkout | The job, because the runner reads a local action from the checked-out repository |
| Every step after it | The action, with `shell: bash -e {0}` so it runs as it did in the job |
| Inputs | `version`, `sha256`, `config` (`.agnix.toml`) and `base-path` (`base`). The job passes its `AGNIX_VERSION` and `AGNIX_SHA256` |
| Output | `introduced-errors`: the outcome of the step that looks for errors the pull request introduces |

A Preset changes a step the same way with the option on or off: the action is rendered from the job's steps after Presets have applied. A step a composite action cannot hold (one that reads `secrets`, or sets a key such as `timeout-minutes`), a job with no checkout or with `outputs`, and a workflow that runs on `pull_request_target`, `workflow_run` or `issue_comment` stop the render with a message.

One thing differs in the action: agnix is not left on `PATH` for the steps that follow in the job, so a step that runs it starts with `export PATH="$RUNNER_TEMP/agnix:$PATH"`.

You change a step of a rendered action with a Preset, as for any step, and a caller sets its inputs or runs steps of its own around the call. There is no place inside the action for a caller's steps ([ADR-0088](adr/0088-extend-a-rendered-action-with-presets-and-inputs-only.md)).

While an action is rendered, three more things follow from the option:

| What | How |
|---|---|
| Shell errors | actionlint does not check the steps of a composite action, so the `inline-scripts` job runs `.github/scripts/check-action-shell.sh`, which runs `shellcheck` over every `bash` or `sh` `run` block of `.github/actions/*/action.yml`, your own actions included. Leaving `inline-scripts` out while an action is rendered is an error |
| Updaters | Renovate is turned off for the rendered `action.yml`, as for the workflow files. Dependabot's `github-actions` entry looks at the root directory, which does not include `.github/actions/` |
| Changed paths | A change to the action runs the job that calls it: the job's categories include `workflows`, which covers `.github/` |

## Cancelling the run when a job fails

GitHub Actions has no workflow-level `fail-fast`, so the jobs of a run that have no `needs` between them all run to the end after one fails ([issue #413](https://github.com/pantheon-org/pantheon-scaffold/issues/413)). With `options.cancelOnFailure` on, the default, the package adds a watcher job, `<job>-cancel-run`, for each job that another job can still be running beside when it fails:

```yaml
  lint-cancel-run:
    name: Cancel the run (lint failed)
    runs-on: ubuntu-latest
    needs: [lint]
    if: failure()
    permissions:
      actions: write
    timeout-minutes: 5
    steps:
    - name: Cancel the other jobs of this run
      run: gh run cancel "$GITHUB_RUN_ID" --repo "$GITHUB_REPOSITORY" || echo "::warning ..."
      env:
        GH_TOKEN: ${{ github.token }}
```

The watcher needs only its own job, so it starts as soon as that job fails, and it is the only job that holds `actions: write`: no job that builds or tests code is given a token that can manage runs ([ADR-0037](adr/0037-cancel-the-run-from-a-watcher-job-when-a-job-fails.md)). It is skipped when its job passes. A job gets no watcher when every other job is one it waits for or one that waits for it, so a workflow of one job, or of a chain, renders none. A fork's pull request has a read-only token, so there the cancel is refused, the watcher warns and the run goes on. A matrix job's watcher starts once every leg has finished, so a matrix that should stop early sets `fail-fast: true` as well.

Today that is the merged `analysis` and `testing` workflows, `mise-ci` with two tasks or more, and any workflow of the repository's own in `workflows`. `scan-secrets.yml` opts out (`cancelOnFailure = false` on the workflow): betterleaks and kingfisher are two reports, and kingfisher's live check matters most on the push where betterleaks found something. `options.cancelOnFailure = false` renders no watcher anywhere; a job id that is already `<job>-cancel-run` fails the render. This repository's hand-written `ci.yml` carries the same watchers by hand, and `release.yml` keeps its `fail-fast: false` build matrix.

Checked by `crates/scaffold-package-tests/tests/cancel_on_failure.rs`: the watcher's shape, which jobs get one, the two opt-outs, `actionlint` on the rendered workflows, and that every job of `ci.yml` has its watcher.

## Wave C: keeping pins current, and proposing upgrades

Wave C is new work with no upstream copy, so it is checked by structure tests (`crates/scaffold-package-tests/tests/workflows_c.rs` and `update_pins_workflow.rs`, and the `update_pins` tests of `scaffold-release`) rather than by P.1 equality. The App token step of `repo-update-pins.yml` has run successfully (the weekly run on 09-11-2026 included). Opening a pin pull request was exercised by the real run of 16-11-2026 (#160, which needed a hand-made render commit and a baseline refresh; #162 removes both), and `repo-upgrade-scaffold.yml` has never run in a consumer repository: that one stays **unverified**.

### In the package repository

`.github/workflows/repo-update-pins.yml` runs weekly (Monday 04:23 UTC) and by hand. It has no push trigger: it used to run when the workflow or its tool changed on `main`, and was removed when the tool moved to Rust (Phase 3 of [ts-tooling-rust-port.md](ts-tooling-rust-port.md)) so that merging that change could not start a real run with the App token. The first real run of the Rust tool was the schedule of 16-11-2026. Restoring the trigger is a later change, and it must also change the test that asserts there is none.

The workflow has three jobs, so that nothing that runs a tool or pkl sits next to the write token (#162):

1. `tool` builds `scaffold-release` and the runner (`pantheon-scaffold`) with no token, and uploads them with their SHA-256.
2. `pins` holds the read-only token only. It checks both binaries, runs `scaffold-release update-pins` (`crates/scaffold-release`) which checks every pin in `pkl/Pins.pkl` against GitHub (the tag is a published release, the commit belongs to the repository; a tag with a prefix such as `verify/v0.5.1` is checked by the release after its last `/`; when the release marked latest is not a version, as with the CodeQL bundle of `github/codeql-action`, the highest version among the 100 most recent published releases is used) and rewrites the ones that moved to the latest release (any failed check exits 1 and nothing crosses to the next job, the freshness record included), and, when `pkl/Pins.pkl` changed, runs `pantheon-scaffold render` and `check` so that the rendered workflows carry the new pins. `.github/scripts/collect-pin-update.sh` packs the changed files, `freshness.json` and `summary.md` into one tar, whose SHA-256 is a job output.
3. `update` holds the write token, minted from the GitHub App with `contents`, `pull-requests` and `workflows` write (the rendered files are workflow files, which GitHub refuses to push without `workflows`; `pr-auto-rebase` is the only other workflow that asks for it, to rebase a pull request whose branch changes a workflow file, and a test checks that every mint step names its permissions). The App secret is in the Environment `update-pins`, which only `main` can use, so a run from another branch cannot read it. The job runs no tool, no pkl and no cargo. It takes `.github/scripts/apply-pin-update.sh` from its own checkout of `main`, never from the tar, and the script treats the tar as untrusted: it checks the digest, the member types and names, that the files are those listed, that each path is `pkl/Pins.pkl`, the manifest, or a workflow or composite action that `main`'s manifest lists as owned, and the content against `main` (workflows and actions equal `main`'s with the pins masked, every commit is in the new `Pins.pkl` or was in `main`'s file, `Pins.pkl` changes only shas and versions, the manifest only hashes, the record has its shape). A refusal stops the run: no pull request and no freshness record. Then `.github/scripts/open-pin-pull-request.sh` commits the applied files to `chore/update-pins`, with a `Docs-Not-Needed` trailer so the Docs drift check does not ask for a page when a pinned workflow is a mapped source, and opens one pull request, or leaves the open one in place (a branch with a commit by someone else is left as it is, with a notice), and the job writes `freshness.json` to the `freshness` branch as a single orphan commit (decision 83). The record is written even when no pin moved, because a clean check is a successful check.

A manual run is a dry run unless told otherwise: `pins` runs in full and a `check` job runs the apply script in check-only mode with no token, so the whole path runs on a real runner and nothing is pushed. The pull request passes its checks with no commit from a person: the rendered files come with it, and the frozen baseline ignores pinned commits (`baseline snapshot` masks them, #166).

The tests do not assert the exact pinned versions, so a pin pull request can pass CI on its own: P.1 comparisons with the pinned upstream copies replace each action commit with a marker (`unpin` in `crates/scaffold-package-tests/src/pkg.rs`), and the pin lists are checked by shape (`expect_pins`: the right actions, each a 40 character commit with a version tag). That each commit belongs to a release tag is checked by `update-pins.ts`, not by the tests.

A pin pull request changes `pkl/`, so while the version in `pkl/PklProject` is already published it also needs a version bump (`pkl project package` refuses a changed package at a published version). The workflow does not bump it.

### In a consumer repository

`Builtins.upgradeWorkflow(options)` renders `.github/workflows/repo-upgrade-scaffold.yml`, weekly (Monday 05:17 UTC) and by hand:

1. `pantheon-scaffold freshness` fails the run when the record is older than 30 days or cannot be read.
2. `pantheon-scaffold latest` finds the newest release the known-bad list allows. If the repository is already on it, nothing else runs.
3. `pantheon-scaffold upgrade <version> --config scaffold.pkl` verifies the release, rewrites the pins and renders.
   With `options.actionsLock`, `gh actions-lock --no-narrow` then regenerates `.github/workflows/actions.lock` ([the actions-lock Builtin](#the-actions-lock-builtin)).
4. The workflow pushes `chore/upgrade-pantheon-scaffold-<version>` and opens a pull request with the App token. Its description holds the output of `upgrade`, with the Builtins the repository does not use under a heading of their own.

The App token asks for `contents`, `pull-requests` and `workflows` write. `workflows: write` is needed because an upgrade can change files under `.github/workflows`; whether the `pantheon-ai-bot` App has it is not confirmed (plan P.4). The file is marked `removeOnDetach`, so `pantheon-scaffold detach` deletes it: once the repository leaves the scaffold the workflow would fail on every run. To support that, `Workflow` has a new `removeOnDetach` option. Each `run:` block is 15 lines or fewer, and every value that comes from an expression goes through `env`.

### How it is checked

Mutation check: [`archive/spikes/phase-4-wave-c/mutate.ts`](evidence.md#spikes-and-phase-evidence) (20 properties, all caught). Both workflows pass `actionlint`.

## Wave D: the real repositories

All the workflow builtins of wave D render for each of the four real repositories, and each rendered file is equal to the repository's own under P.1, with the same job ids and names and the same directive comments, and passes `actionlint`. The per-file result, including the comment-only differences, is in [real-repo-workflows.md](evidence.md#release-proof).
