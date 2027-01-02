# Feature toggles and the files they own

Phase 5. The toggles are the options `skills`, `binary`, `features` and `compositeAction` (decision 74). `options.ecosystem` is not a toggle: it decides which Builtins a repository starts with, and it sets the `binary` and `skills` defaults. This page lists what each one owns, wave by wave as it is built. For the Builtins of the version a repository uses, and which are on, run [`pantheon-scaffold builtins`](builtins.md).

## Wave A: the verbatim files

`Builtins.verbatimFiles(options)` returns:

| File | When | Source |
|---|---|---|
| `.gitignore` | always | `pkl/Builtins/gitignore/assets/gitignore` for Rust: `target/`, then the lines every ecosystem gets: `.context/`, `.pkl-gen/cache/` (the runner's package cache, which must not be committed, decision 87), `.rumdl_cache/` (#310), and the local secrets and override files `.env`, `.env.keys`, `*.local` and `hk.local.pkl` (#705). A repository that is not Rust gets the same shared lines plus its own build folders instead of `target/`: `node_modules/`, `dist/` and `coverage/` for TypeScript, `__pycache__/` and `.venv/` for Python, `dist/` for Go. The three binary repositories gain one line, and the library repository changes `/target` to `target/` and gains the same line |
| `.github/actionlint.yaml` | `binary` | byte for byte from `pantheon-adr` at 1e2fd46 (identical in `pantheon-journal` and `pantheon-skill-auditor`) |
| `dist-workspace.toml` | `binary` | the pantheon-adr file with two action commits changed to the ones the repositories' `release.yml` uses (wave D, decision 85) |
| `.github/workflows/release.yml` | `binary` | class `external`: listed with no content, so the runner never writes, hashes or deletes it. `dist generate` writes it. The drift check against `dist generate --check` is wave D |

`actionlint.yaml` belongs to `binary` because the three repositories that have it all build a binary and the library repository, which has none, has no such file (Q1 of the refined plan).

Known limit (see wave D): `dist-workspace.toml` pins `actions/checkout`, `upload-artifact` and `download-artifact` by commit in its `[dist.github-action-commits]` table. Those commits are not in `pkl/Pins.pkl`, so the pin update workflow does not move them and they are not checked against a release tag. They change with the file.

Checks: `crates/scaffold-package-tests/tests/phase5_verbatim.rs` (git blobs of the pinned files, both kinds of repository, `release.yml` never written) and the mutation check in [`archive/spikes/phase-5-wave-a`](evidence.md#spikes-and-phase-evidence).

## Wave B: the parameterised files

The new option `skillName` is the folder under `skills/` that the files below name. `crateName` already existed. Both are needed by the toggles that use them (a clear error for a missing one is wave C).

| File | When | What varies |
|---|---|---|
| `.github/workflows/ci-audit-skill.yml` (`Builtins.auditSkill(options)`) | `skills` | `skillName`. With `compositeAction` the repository runs its own action (`uses: ./`, the tekhne v0.3.0 bootstrap binary, and `action.yml` in the watched paths). Otherwise it installs the released `pantheon-skill-auditor` action. `skillGate` (default `regression`) grades the skill on the base commit too and fails only a change that leaves it below B and lower than it was; `floor` keeps one grade and the flat bar of B. Checks: `crates/scaffold-package-tests/tests/audit_skill_gate.rs` runs the steps' scripts against a stand-in auditor |
| `.github/scripts/tag-release.sh` | `binary` | `crateName`. Executable |
| `.coderabbit.yaml` | when `reviewBot` resolves to `coderabbit` | `skillName`. The two lines that exclude the skill are left out without `skills` |
| `.pr_agent.toml` and `.github/workflows/pr-agent.yml` | when `reviewBot` resolves to `pr-agent` (the default) | `skills` (the skill folder in the ignore list), `prAgentProviders` (the models and the keys the workflow passes). See [the review bot](#the-review-bot) |
| `SECURITY.md` | always, seeded once | binary text (names `pantheon-<crate>`, `crates/<crate>/`, and the skill line with `skills`) or the generic text (the source code of the repository, and the skill line with `skills`) |

The skill auditor action is a typed pin built from `pkl/Tools.pkl` (commit, version and the binary's SHA-256 together), and is not in `pkl/Pins.pkl`: the pin update workflow would otherwise move the action without its binary. The runner still writes its `# v0.3.1` comment from the contract's pins.

`SECURITY.md` is a seed, so the skill auditor repository, which words its scope bullets differently, keeps its own text, and so does the dev kit, whose text names its crates. The one seed a render may replace is the dev kit's text in a repository without those crates ([ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md)). The report in [real-repo-workflows.md](evidence.md#release-proof) lists it and the library `.gitignore` as recorded differences. Checks: `crates/scaffold-package-tests/tests/phase5_parameterised.rs`, the mutation check in [`archive/spikes/phase-5-wave-b`](evidence.md#spikes-and-phase-evidence), and the real-repository render.

## Wave C: the toggles

The four toggles are options of the scaffold config: `skills`, `binary`, `features` and `compositeAction`. `Builtins.standardWorkflows(options)` and `Builtins.standardFiles(options)` give the whole workflow layer for a repository with those options, so a repository's `scaffold.pkl` is the options plus two spreads. Turning a toggle off removes its entries, and the runner then deletes the files it rendered before (the delete guard still applies: the file has to be tracked by git and unchanged).

| Toggle | Needs | On | What flipping it changes |
|---|---|---|---|
| `skills` | `skillName` | on with `ecosystem = "rust"`, off otherwise | Removes `ci-audit-skill.yml`. Changes `.coderabbit.yaml` or `.pr_agent.toml` (the skill lines), `SECURITY.md` (the skill line), `.agnix.toml` and `scan-agnix.yml` (comment wording, decision 74) |
| `binary` | `crateName` | on with `ecosystem = "rust"`, off otherwise | Removes `dist-workspace.toml`, `.github/actionlint.yaml`, `.github/scripts/tag-release.sh`, `.github/workflows/release-dist-check.yml`, `.github/workflows/release-dry-run.yml`, `.github/scan-zizmor.yml` and the external `release.yml`. Changes `dependabot.yml` (no ignore of the artifact actions), `release-please.yml` (no tag step), `scan-zizmor.yml` (no config) and `SECURITY.md` (the generic text) |
| `features` | none | `default` | `all` changes `ci-rust.yml` only (and the hook steps, which are not part of the standard files) |
| `compositeAction` | none | `false` | `true` changes `ci-audit-skill.yml` (the repository's own action), `scan-zizmor.yml` and `.github/scan-zizmor.yml` (which also scan `action.yml`) |

`options.ecosystem` decides what a repository starts with. `rust` renders `rust-ci`, `rust-toolchain` and `cargo-deny` and needs `toolchain`; `typescript` (the default) does not. `python` and `go` reserve the value and render the same non-Rust set as `typescript` for now. In a repository that is not Rust, `.mise.toml` has no `rust` tool, `mise.toml` has no `fmt` task, `dependabot.yml` has no cargo entry and `.github/hk.shared.pkl` has no Rust steps. It also gets the generic variants of the files that name a language: `SECURITY.md`, `.github/pull_request_template.md`, `.github/labels.txt` (no `rust` label) and `.github/plumber.yaml` (no cargo-dist or rustup source), `.agnix.toml` and `.rumdl.toml` drop the `target/**` exclusion, and `.pr_agent.toml` / `.coderabbit.yaml` leave out `Cargo.lock`, `target/**` and the `crates/**/*.rs` instruction. `dependabot.yml` is left out entirely when it would have no entry at all (no cargo entry and no github-actions entry). `.github/renovate.json5` (`options.updater`) has no cargo rules there either.

The release options are not toggles, and they remove nothing: `releaseShape` (`cargo-dist`, `published` or `draft`, default from `binary`), `releaseAutomerge` (`always` by default: the Monday schedule merges the release PR; `variable`: it runs only when the repository variable `RELEASE_AUTOMERGE_SCHEDULE` is `true`, and `upgrade` writes that value into an existing config that leaves the option unset; `render` and `upgrade` warn while unset and fail under `--strict`), `versionFile` with `versionCommitScope`, and `seedReleaseConfig`. `pages` is not a toggle either: setting it to a `Pages` value renders `repo-pages.yml`, and null (the default) renders nothing ([workflow-layer.md](workflow-layer.md#the-pages-builtin)). `options.rulesets` (`false` by default) is the same shape: `true` renders `repo-rulesets.yml` and `check-rulesets.sh`, which compares the files under `.github/rulesets/` with the live rulesets and warns on drift (the live comparison needs the `RULESET_READ_TOKEN` secret; without it the files are validated only, [workflow-layer.md](workflow-layer.md#the-rulesets-builtin)). `options.prIssue` (`false` by default) is the same shape again, and it is the only gate here with a local half: `true` renders `pr-issue.yml`, whose `Pull Request Issue` job is the required check, and the two scripts it and the `hk` pre-push hook run ([workflow-layer.md](workflow-layer.md#the-pr-issue-builtin)). `options.actionsLock` (`false` by default) is the same shape: `true` renders `ci-actions-lock.yml`, which verifies `.github/workflows/actions.lock` with `gh actions-lock`, and the step of `repo-upgrade-scaffold.yml` that regenerates the lock ([workflow-layer.md](workflow-layer.md#the-actions-lock-builtin)). `options.backlogIssue` (`false` by default) is the same shape: `true` renders `repo-backlog-issue.yml`, which keeps the backlog order in one pinned issue, and adds the `needs-human` label ([workflow-layer.md](workflow-layer.md#the-backlog-issue-builtin)). `options.bdd` (`false` by default, TypeScript and Rust only) is the same shape: `true` seeds `features/`, pins the runner, adds the `test:bdd` task and renders `ci-bdd.yml` ([workflow-layer.md](workflow-layer.md#the-bdd-builtin)). `options.rustIdioms` (`false` by default, Rust only) is the same shape: `true` renders the idiomatic Rust rule as `.agents/rules/rust.md` and adds its lints to the `rust-ci` Clippy step ([workflow-layer.md](workflow-layer.md#the-rust-idioms-builtin)). `options.rustComplexity` (`false` by default, Rust only) is the same shape too: `true` renders `clippy.toml` with the thresholds and adds clippy's four complexity lints to the `rust-ci` Clippy step and the `hk` pre-push clippy step ([workflow-layer.md](workflow-layer.md#the-rust-complexity-builtin)). `options.windows` (`false` by default) is the same shape in effect, but it renders no file of its own: `true` adds `windows-x64` to the `lockfile_platforms` of the owned `.mise.toml`, and `upgrade` warns about each tool the lock has no Windows asset for ([runner-install.md](runner-install.md#installing-on-windows)). `options.windowsBinary` (`false` by default, needs `binary`) is the same shape: `true` adds the Windows target and runner to `dist-workspace.toml`, and `release.yml` must then be regenerated with `dist generate` ([workflow-layer.md](workflow-layer.md#the-release-dry-run)). A second option, `conventionalCommitsEvent` (`pull_request` or `pull_request_target`, default `pull_request`), picks the event of `pr-conventional-commits.yml` and changes only its trigger and header. `releaseShape` selects the header of `release-please.yml`, `draft` adds `publish-release.sh`, `versionFile` adds `release-bump.yml` and `release-bump.sh` (the `release-bump` builtin; it needs `releaseShape = "draft"`), and the seeds `.github/release-please-config.json` and `.github/release-please-manifest.json` come with `release-please` unless `seedReleaseConfig` is false. An option combination that cannot work stops the render with an error that names the options, whichever builtin is rendered. See [adopting.md](adopting.md#releasing-with-release-please). `workflowLayout` is not a toggle either: it removes nothing and changes the shape of the workflows of a group of builtins (`merged` or `separate`, default `separate`; the recipes are `analysis` and `testing`, [workflow-layer.md](workflow-layer.md#merged-workflows-recipes)). `options.alwaysRun` is the other non-toggle: it turns off the changed-path policy of the workflow keys it names, so a gate a repository does not want classified runs on every change ([workflow-layer.md](workflow-layer.md#changed-path-policy)).

`options.codeql` (`false` by default) is the same shape: `true` renders `scan-codeql.yml`, CodeQL code scanning of the language of `ecosystem` (TypeScript, Python or Go; Rust is an error), and needs code scanning on the repository ([workflow-layer.md](workflow-layer.md#the-codeql-builtin)).

`options.conflictMarkers` (`false` by default) is the same shape: `true` renders `ci-conflict-markers.yml` and `check-conflict-markers.sh`, which fail on a committed merge-conflict marker, and a `conflict-markers` step in the `hk` pre-commit hook ([workflow-layer.md](workflow-layer.md#the-conflict-markers-builtin)).

`options.fileSizeLimits` (`false` by default) is the same shape: `true` renders `ci-file-size.yml` and `check-file-sizes.sh` and seeds `.github/file-size-limits.conf` ([workflow-layer.md](workflow-layer.md#the-file-size-builtin)).

`options.shellScripts` (`false` by default) is the same shape: `true` renders `ci-shell-scripts.yml`, `check-shell-scripts.sh` and `tests/shell/test_helper.bash`, which lint and test the repository's own shell scripts, and adds the `bats` pin and the `lint:shell` and `test:shell` tasks to `.mise.toml`. `options.shellScriptsExclude` names paths the lint leaves out ([workflow-layer.md](workflow-layer.md#the-shell-scripts-builtin)).

`options.scaffoldFirst` (`false` by default) is the same shape: `true` renders `.agents/rules/scaffold-first.md`, an agent rule that says to look at what the scaffold offers before adding CI, tooling or scripts ([workflow-layer.md](workflow-layer.md#the-scaffold-first-builtin)).

`options.evaluatedProjects` (`false` by default) is the same shape: `true` renders `repo-evaluated-projects.yml` and `evaluated-projects.sh`, which list the evaluated outside projects that changed since ([workflow-layer.md](workflow-layer.md#the-evaluated-projects-builtin)).

`options.issueFieldVariables` (`false` by default) is the same shape: `true` renders `issue-field-variables.sh`, which sets the repository variables that hold the ids of the Priority and Effort issue fields, and adds the `issue-fields:variables` task to `.mise.toml` ([workflow-layer.md](workflow-layer.md#the-issue-field-variables-builtin)).

`options.agentPolicy` (`false` by default) is the same shape: `true` renders `pr-agent-policy.yml`, `pr-agent-policy-trigger.yml`, its two scripts and the policy `.scaffold/agent-policy.conf`, and fails a pull request whose diff touches what the policy flags until it is labelled ([workflow-layer.md](workflow-layer.md#the-agent-policy-builtin)). `options.agentPolicyCommand` (`false` by default) adds a `/approve` comment with which a code owner labels it.

`options.astroSite` (unset by default) is a value rather than `true`: `new {}` renders a documentation site in `site/`, its three mise tasks and the `pages` workflow that builds it ([site.md](site.md)).

`options.secretScanners` belongs to the `secrets` builtin: `betterleaks` (the gate: its job, scripts, seed, `hk` pre-commit step and `.mise.toml` pin) and `kingfisher` (the audit job) are both on by default, and naming one leaves the other's parts out ([workflow-layer.md](workflow-layer.md#the-secrets-builtin)).

`options.prTemplate` belongs to the `pr-issue` builtin in the same way: with `prIssue` on, `enforce` (the default) and `warn` add the template step and `check-pr-template.sh`, and `off` leaves both out. See [workflow-layer.md](workflow-layer.md#the-template-check-enforce-warn-off). `options.prIssueRefs` belongs to it too: `enforce` (the default) fails a `Refs #N` to an issue that is not a Feature when the description lists nothing `Remaining:`, `warn` annotates it, and `off` looks nothing up. See [workflow-layer.md](workflow-layer.md#the-refs-rule-enforce-warn-off).

`options.issueComponents` and `options.blankIssues` belong to the `issue-forms` builtin in the same way: the first names the parts in the forms' dropdown, the second turns the blank issue on, and neither is a toggle. An empty `issueComponents` (the default) renders no dropdown. See [workflow-layer.md](workflow-layer.md#the-issue-forms-builtin).

A toggle that needs a name and does not get one stops the render with an error that names the option and the way out: `options.skillName is required when options.skills is true ... Set skillName, or set skills = false.` Turning `skills` or `binary` off needs no name.

A toggle stays inside the builtins it switches: `binary` off does not leave `actionlint` out of `.mise.toml` or the hook steps, and `skills` off does not leave `agnix` out. `options.without` is separate: it names whole builtins ([adopting.md](adopting.md#leaving-builtins-out-optionswithout)). A name that a toggle already removes (`audit-skill` with `skills = false`, `release` with `binary = false`) is allowed and changes nothing.

The external `release.yml` is never written, hashed or deleted, so turning `binary` off leaves a `release.yml` that `dist generate` wrote. Removing it is the repository's own change.

Checks: `crates/scaffold-package-tests/tests/phase5_toggles.rs` flips each toggle from a base configuration and asserts the exact files removed and changed and none added, the two error messages, and, in a scratch git repository, the files deleted when `skills` and `binary` go off (and that the external `release.yml` stays) and that turning a toggle back on writes its files again. The mutation check is in [`archive/spikes/phase-5-wave-c`](evidence.md#spikes-and-phase-evidence). The real-repository render, now through the two standard builtins, gives the same result as before.

## The review bot

`options.reviewBot` chooses which pull request review bot a repository gets. CodeRabbit reviews repositories with more than 10 stars only, which is why the option exists: flip it back when that stops being a reason.

| Value | Renders |
|---|---|
| `"auto"` (the default) | pr-agent, unless the repository already has a `.coderabbit.yaml`, then CodeRabbit |
| `"pr-agent"` | `.github/workflows/pr-agent.yml` and `.pr_agent.toml` |
| `"coderabbit"` | `.coderabbit.yaml` |

`auto` needs the runner to say whether the file exists. The runner looks for `.coderabbit.yaml` at the repository root and passes the answer to pkl as the property `scaffold.coderabbitYaml`, the only property the evaluation may read besides pkl's own. A package that reads it needs a runner that passes it. An older runner cannot evaluate this package at all (pkl stops with `Refusing to read resource` for `prop:scaffold.coderabbitYaml`, before `requiresRunner` can be read), so upgrade the runner first. Later runners read `requiresRunner` on their own when pkl fails, so the next package that needs a newer runner can say so (see [runner-lifecycle.md](runner-lifecycle.md#rules-checked-before-anything-is-rendered)); that does not help the runners already released. A repository that sets `reviewBot` explicitly does not depend on the file. `options.without` still wins: leaving out `pr-agent` or `coderabbit` renders no bot.

`options.prAgentProviders` is the ordered list of LLM providers of the pr-agent workflow. Each entry has a `model` (a litellm model id), a `secret` (the name of the repository secret that holds the key) and an `env` (the variable pr-agent or litellm reads the key from; a pr-agent setting has dots in it). The first entry is the primary model and the rest are fallbacks, so the order is the order of fallback, and one entry is valid. Two models of one provider share a key: give both entries the same `secret` and `env`. The default is the list the pantheon repositories use today. To replace it, assign a new list: `prAgentProviders = new Listing<Provider> { new { model = "..."; secret = "..."; env = "..." } }`. Writing `prAgentProviders { new { ... } }` adds to the default list instead. An entry can also set `apiBase`, the base URL of an OpenAI-compatible endpoint, for a model without a litellm provider of its own: the workflow then passes `OPENAI.API_BASE`, the model must start with `openai/` and its `env` is `OPENAI.KEY`. pr-agent has one shared OpenAI endpoint, so every `apiBase` in the list must be the same https URL. The default list starts with two OpenCode Go models, `openai/deepseek-v4.1-flash` (cheap) and `openai/glm-5.4` (stronger), both on the secret `OPENCODE_API_KEY` and the endpoint `https://opencode.ai/inference/go/openai/v1`, and keeps Gemini, Mistral and Cerebras as fallbacks. The ids come from models.dev; check them against `<apiBase>/models` if Go retires one. While the primary secret is unset the key-check step prints a warning and the review falls back. The model can also be changed without a render: the workflow reads the repository or organisation Actions variable `PR_AGENT_MODEL` and uses it as `config.model`; unset or empty, it uses the rendered primary. The fallbacks stay as rendered. An entry can also set `extraHeaders`, a map of HTTP headers sent on every model call, which pr-agent takes as the host-level setting `LITELLM.EXTRA_HEADERS`; every provider that sets it must set the same map. OpenCode Go refuses a request without an `x-opencode-session` header, so the default entry sets one session per pull request (`${{ github.repository }}-pr-<number>`).

The workflow is advisory (`continue-on-error`), runs only for `pull_request` and for comments from the team, skips bots, forks and drafts, and with none of the keys set as a repository secret it posts a notice and stops. A model has 120 seconds to answer. After a timeout pr-agent goes to the next model, and after a rejection, such as a rate limit, it tries the same model up to four more times. The job limit follows the length of the list: 8 minutes for each provider and 5 more, so 45 minutes for the default five and 13 for one. It is a ceiling, and a review normally takes a few minutes. A running review is cancelled only by a newer review request (a pull request event or a team member's `/review`), never by another comment. It sends the pull request diff and metadata to the providers you list, so a private repository should check that with its data protection contact before it sets a key. A person makes every decision about the review. The checks of the list (a model, secret and env that are plain names; no model twice; one env never for two different secrets) are errors at render time, and `crates/scaffold-package-tests/tests/review_bot.rs` covers them.

Every comment names the model and provider that wrote it, a fallback raises a `::warning::`, and so does a run whose review step failed and posted no review: the job stays green, and the warning and the job summary say that no review was made ([workflow-layer.md](workflow-layer.md#built-in-phase-5)). The image is pinned by digest in `pkl/Tools.pkl`, and the pin update workflow does not move it: see "Bumping the pr-agent image" in [release-process.md](release-process.md). This repository sets provider keys, so its own pull requests run the review. pr-agent reads `.pr_agent.toml` from the default branch, so the pull request that adds it does not use it.

### Removing the CodeRabbit app's access

Moving to pr-agent does not stop CodeRabbit. The option decides which files are rendered, and CodeRabbit is a GitHub App: it keeps commenting, with its default settings, until a person removes its access to the repository. Only an owner of the account or organisation can do that.

1. Open the repository on GitHub, signed in as an owner. If you are not an owner, ask one to do this.
2. Click **Settings** under the name of the repository. If there is no **Settings** tab, you do not have the access this needs.
3. In the sidebar, under "Integrations", click **GitHub Apps**.
4. Next to the CodeRabbit app (`coderabbitai`), click **Configure**. This opens the settings of the account or organisation, and GitHub may ask you to confirm your sign-in.
5. Under "Repository access", check that **Only select repositories** is selected. If **All repositories** is selected, stop: changing it affects every repository, so agree on it with the other owners first.
6. Remove this repository from the list of selected repositories. Leave the others as they are.
7. Click **Save**.

It worked when the next pull request gets a review from pr-agent and no new comment from `coderabbitai`. Comments already posted stay. To undo it, follow the same steps and select the repository again. GitHub's own page is [Reviewing and modifying installed GitHub Apps](https://docs.github.com/en/apps/using-github-apps/reviewing-and-modifying-installed-github-apps#modifying-repository-access).

The `pr-agent` workflow reminds you ([#1134](https://github.com/pantheon-org/pantheon-scaffold/issues/1134)). When `coderabbitai` commented on a pull request that pr-agent ran on, and the default branch has no `.coderabbit.yaml`, it files one issue in the repository, `chore(review): remove the CodeRabbit app's access to this repository`, with these steps. It does not repeat an open issue. Close the issue as not planned to keep both bots, and it is never filed again. Once it is completed, only a comment on a pull request opened later files a new one.

## The dependency updater

`options.updater` chooses which bot keeps a repository's dependencies current, Dependabot or Renovate ([ADR-0030](adr/0030-offer-renovate-as-the-dependency-updater-beside-dependabot.md)).

| Value | Renders |
|---|---|
| `"auto"` (the default) | Dependabot, unless the repository already has a Renovate configuration file, then Renovate |
| `"dependabot"` | `.github/dependabot.yml` |
| `"renovate"` | `.github/renovate.json5` |

`auto` needs the runner to say which Renovate file exists. The runner looks for the files Renovate reads, in Renovate's own order (`renovate.json`, `renovate.json5`, `.github/renovate.json`, `.github/renovate.json5`, `.gitlab/renovate.json`, `.gitlab/renovate.json5`, `.renovaterc`, `.renovaterc.json`, `.renovaterc.json5`), and passes the first it finds to pkl as the property `scaffold.renovateConfig`, or an empty string. A runner that does not pass it reads as "none", so the package then renders Dependabot as before. Once the scaffold has rendered `.github/renovate.json5`, `auto` keeps finding it.

Renovate reads only the first of those files, so the rendered one must be the one it reads. A repository with Renovate configuration at another path is refused, with the way out: move its own rules into a Preset that amends `.github/renovate.json5` (`Presets.amendFile`, [presets.md](presets.md)), delete the old file and render again. `updater = "dependabot"` keeps the scaffold out of Renovate altogether.

`.github/renovate.json5` is owned, like `dependabot.yml`, and carries the same choices: weekly on Monday morning (UTC, `schedule`), a release at least 7 days old (`minimumReleaseAge`, Dependabot's `cooldown`), at most five pull requests open, minor and patch bumps grouped per ecosystem (`cargo-minor-patch`, `actions-minor-patch`) and majors alone, the `dependencies` label with `rust` or `github-actions`, and `chore` or `ci` as the commit type. `gitDependencyIgnore` and, with `binary`, the two artifact actions of `release.yml` are turned off as in `dependabot.yml`, and the github-actions manager is on exactly when Dependabot would have its github-actions entry (`dependabotGithubActions`, [decision 86](#decision-86-dependabot-leaves-the-two-artifact-actions-of-releaseyml-alone)). Four things differ:

- Renovate is off (`packageRules` with `matchFileNames` and `enabled: false`) for every owned file that carries a pin: the workflows the package renders, `repo-upgrade-scaffold.yml`, `.mise.toml` and `rust-toolchain.toml`. A rule and not `ignorePaths`, because Renovate does not merge `ignorePaths`: a list a Preset added would replace this one. A listed file the repository does not render is harmless.
- With `binary`, the runner updates (the `github-runners` datasource) are off for `.github/workflows/release.yml`: `dist generate` writes that file, and its runners are set in `dist-workspace.toml`. Your own workflows keep their runner updates, and so does a `release.yml` you write yourself, in a repository without a `binary`.
- Renovate is also off for test fixtures: `**/fixtures/**`, `**/__fixtures__/**` and `**/testdata/**`. They are not product dependencies, and a bump to a fixture that a test compares with a pinned copy would fail the test. A repository with other fixture folders adds them with a Preset that amends `.github/renovate.json5` (`Presets.amendFile`); this repository's `presets/renovate.pkl` does that for its test-only crates (`crates/scaffold-features/**`, `crates/scaffold-package-tests/**`) and Cucumber fixture projects (`features/projects/**`), and disables Cargo `dev-dependencies` across the workspace as test-only.
- In a Rust repository the `rust` dependency is off: the toolchain moves by hand in `rust-toolchain.toml`, mise and the workflows together, which `check-toolchain-version.sh` checks, and Renovate's mise manager would otherwise bump one of them. The rule covers Renovate's built-in managers only (`matchManagers: ["!custom.*"]`), so a custom manager of your own, such as one that offers `rust-version` updates in `Cargo.toml`, still works. If your custom manager reads the toolchain version itself, turn it off with a Preset. The check first requires the channel in `rust-toolchain.toml` to be one patch release, `X.Y.Z`: a two-part channel such as `1.92`, or a name such as `stable`, lets rustup install another release than the one pinned, so it fails once with an error that names the value, before any comparison.

Two keys have no Dependabot counterpart ([ADR-0053](adr/0053-run-renovate-in-full-mode-and-pin-its-dashboard.md)):

- `"mode": "full"`, always. The hosted Renovate app can run a repository in silent mode, where it looks up updates but opens no pull request and no issue; `mode` is a repository-scoped option, so the rendered value overrides it. A repository that wants silent mode amends `"mode"` with a Preset.
- `dependencyDashboard`, from `options.dependencyDashboard`. Unset or `true` renders `{ "pinned": true, "labels": ["dependencies"] }`, so the app keeps its Dependency Dashboard issue pinned (GitHub allows three pinned issues, and a fourth pin is refused) and labelled; `false` renders `{ "enabled": false }`. `true` where the updater resolves to `dependabot`, or with `renovate` left out by `without`, stops the render. `upgrade` writes `dependencyDashboard = false` into an existing config that leaves the option unset and renders Renovate, and `render` and `upgrade` warn while it is unset (a refusal under `--strict`). No `dependencyDashboardApproval` is rendered, so update pull requests are not held for approval. The object form needs Renovate 45 or later. Renovate cannot set an issue type; the [backlog-issue Builtin](workflow-layer.md#the-backlog-issue-builtin) gives the dashboard the type `Dashboard`.

Renovate needs the Renovate GitHub App installed on the repository; without it the file does nothing. Its branches are `renovate/*`, which `check-branch-issue.sh` exempts like `dependabot/*`, and its pull requests are opened by a `Bot` user, which the pull request issue gate exempts. Unlike Dependabot's, its token is not read-only, so the Plumber, secret scan and agent docs comments are posted on its pull requests. The hosted app cannot run `render`, so a Renovate pull request that moves a value the package renders from (a pin in `pkl/Tools.pkl` or `pkl/Pins.pkl`) would fail `check`; the package renders no rule for those files, and this repository moves them through the pin update workflow. `crates/scaffold-package-tests/tests/updater.rs` covers the choice and the file.

## Wave D: the drift check and `check` in CI

| Workflow | When | What it does |
|---|---|---|
| `release-dist-check.yml` (`Builtins.distCheck(options)`) | `binary` | Runs `dist generate --check` with the cargo-dist version from `Tools.pkl` (`0.32.0`, which a test ties to the `cargo-dist-version` in `dist-workspace.toml`). Fails when `release.yml` is not what cargo-dist would write from `dist-workspace.toml`. Runs on a pull request or push that changes `dist-workspace.toml`, `release.yml` or `Cargo.toml`, and by hand. Reads contents only, no secrets. `options.alwaysRun` drops the path filter |
| `release-dry-run.yml` (`Builtins.releaseDryRun(options)`) | `binary` and `releaseDryRun` | A `plan` job runs `dist plan` with the cargo-dist version from `Tools.pkl`, and a build job runs `dist build --artifacts=local` for each artifact it lists, on the release runner, so every target of `dist-workspace.toml` is built. Both jobs run only when the head branch starts `release-please--`; any other pull request skips them. Reads contents only, no secrets, publishes nothing. Needs the `dist` profile in `Cargo.toml`. `releaseDryRun = false` leaves it out |
| `ci-scaffold-check.yml` (`Builtins.scaffoldCheck(options)`) | always | `pantheon-scaffold check` on every pull request, the sample job of [check-in-ci.md](check-in-ci.md). Its job is gated at the job level on non-documentation changes, so the required check still reports. A test compares it with that sample under P.1 |

Both are new files: no repository has them yet, so the real-repository report lists them as "new". `actions/cache` is now a pin in `pkl/Pins.pkl` (v6.1.0), so the pin update workflow keeps it current.

### Finding that shaped wave D (decision 85)

`dist generate --check` fails on today's `main` of pantheon-adr, pantheon-journal and pantheon-skill-auditor. On 04-11-2026 Dependabot bumped `actions/upload-artifact` (v7.0.1 to v7.0.2) and `actions/download-artifact` (v8.0.1 to v8.0.2) inside the generated `release.yml`, and `dist-workspace.toml`, which tells cargo-dist which commits to write, was not changed. So `dist-workspace.toml` is rendered with the two commits `release.yml` uses. Checked locally with cargo-dist 0.32.0 on a clone of each of the three repositories: the check passes with the new file and fails when `release.yml` is edited by hand.

Known limit: Dependabot will keep bumping actions inside `release.yml` and cannot edit `dist-workspace.toml`, so the next such bump fails `release-dist-check.yml` until `dist-workspace.toml` and `release.yml` are regenerated together. The failure is the point of the check. To stop a failing Dependabot pull request each time, the rendered `dependabot.yml` of a repository with a binary now ignores those two actions (decision 86, below).

Checks: `crates/scaffold-package-tests/tests/phase5_dist.rs`, the updated `crates/scaffold-package-tests/tests/phase5_verbatim.rs`, the mutation check in [`archive/spikes/phase-5-wave-d`](evidence.md#spikes-and-phase-evidence) (11 of 11 caught), actionlint and zizmor 1.32.0 over both workflows, and the real-repository render.

## Wave E: the consumer smoke test

The consumer smoke test is a step of `verify-release` in `release.yml` (moved here from wave D, because only the release candidate contains the Phase 5 builtins). After the release is published, on all three platforms, a scratch consumer loads the package by its package URI with the published checksum, both for `Config.pkl` and for `Builtins.pkl`, renders `standardWorkflows` and `standardFiles` with `skillName` and `crateName` set into an empty folder, runs `check`, and renders again. It fails unless `check` passes, the second render writes nothing, the files of every toggle are there, and the external `release.yml` was not written. It runs with the runner installed through mise with checksums and provenance enforced, so it is the consumer's whole path.

Checks: the two new assertions in `crates/scaffold-package-tests/tests/release_workflow.rs`, the mutation check in [`archive/spikes/phase-5-wave-e`](evidence.md#spikes-and-phase-evidence) (6 of 6 caught), actionlint, and a local rehearsal of the same sequence with the local package (29 files written, `check` ok, second render 0 written).

## Decision 86: Dependabot leaves the two artifact actions of release.yml alone

The `github-actions` entry exists only when something is left for it to scan (`options.dependabotGithubActions`, `"auto"` by default): its `exclude-paths` lists every workflow the package renders, so with `binary = false`, no composite action, a release shape other than `draft`, no workflow Builtin left out and no workflow file of the repository's own, nothing is left and Dependabot would fail with `dependency_file_not_found`. `"on"` and `"off"` force it. The package cannot see the repository, so the runner passes the workflow files the manifest does not record as owned, or records as owned but edited since (`--force` leaves those out too) (the property `scaffold.workflowFiles`), and the package leaves out the ones it renders (`crates/scaffold-core/src/action_updates.rs`, #979). The cargo entry exists only while a Rust Builtin is present or the repository has a binary, so a repository that is not Rust has neither entry and `dependabot.yml` is not rendered at all. The header of the file says which case it is, and `crates/scaffold-package-tests/tests/dependabot_entry.rs` and `ecosystem.rs` cover the cases.

With `binary`, the `github-actions` entry of the rendered `dependabot.yml` has an `ignore` list for `actions/upload-artifact` and `actions/download-artifact`, and the header says why. cargo-dist is the only writer of `release.yml`: those two commits change in `dist-workspace.toml`, followed by `dist generate`. Without `binary` there is no such entry. In the three binary repositories this is a recorded difference from their own `dependabot.yml`.

Known limit, not verified: whether a Dependabot `ignore` entry also stops Dependabot's security updates for these two actions. If it does, a security fix for either action has to be applied through `dist-workspace.toml` by hand. Moving the two commits into `Pins.pkl` (so the pin update workflow keeps them current) was the rejected alternative: it needs `dist` in that workflow to regenerate `release.yml` in the same pull request.

Checks: `crates/scaffold-package-tests/tests/phase5_dependabot.rs`, the adjusted equality test in `crates/scaffold-package-tests/tests/workflows_b.rs`, the mutation check in [`archive/spikes/phase-5-dependabot`](evidence.md#spikes-and-phase-evidence) (5 of 5 caught) and the real-repository render.

## What a left-out builtin changes in the files that stay

`options.without` leaves whole builtins out ([adopting.md](adopting.md#leaving-builtins-out-optionswithout)). A few files that stay mention or pin what another builtin
provides, so they change too. A file that varies with presence reads two mappings that `Presence.pkl` builds from the same `Present` value: `present["rumdl"]` (every builtin) and
`tools["jq"]` (every tool `.mise.toml` pins), either from its template context or from the Builtin's Pkl code directly (`.rumdl.toml` reads `p.presentFlags["mise"]`). The subscript form is the only one that works, because builtin names have hyphens, and a name that does not
exist is an error, not a false.

### Which builtins own which tool

A tool is present if any of its owners is. An owner is a builtin that needs the tool locally, through mise. A use on a GitHub runner does not count: a
workflow `run:` block has its own `jq` and `yq` there. `crates/scaffold-package-tests/tests/presence_templates.rs` compares this table with `Presence.toolOwners` and fails when a
script names a tool outside its comments whose builtin is not an owner.

| Tool in `.mise.toml` | Owners | Why |
|---|---|---|
| `rust` | `rust-toolchain`, `rust-ci` | the channel, and `cargo fmt`, clippy and test |
| `actionlint` | `actionlint` | the `actionlint` hook step |
| `zizmor` | `zizmor` | the local `zizmor` command in the workflow header |
| `rumdl` | `rumdl` | the `rumdl` hook step and the `lint` tasks |
| `markdownlint` | `markdownlint` | the `markdownlint` hook step and the `lint` tasks, instead of rumdl's (`options.markdownlint`) |
| `biome` | `biome` | the `biome` hook step (`options.biome`), which leaves the owned files and the manifest alone |
| `bats` | `shell-scripts` | the `test:shell` task (`options.shellScripts`) |
| `cucumber-js` | `bdd` | the `test:bdd` task of a TypeScript repository, pinned with the `node` it runs on (`options.bdd`) |
| `agnix` | `agnix` | the local run of the agnix scripts |
| `hk` | `hk` | the hooks and the `setup` and `check` tasks |
| `yq` | `hk`, `inline-scripts` | the `yamllint` hook step, and `check-inline-scripts.sh` |
| `shellcheck` | `actionlint`, `hk`, `inline-scripts` with `options.localActions`, `shell-scripts` | actionlint shells out to it, the `shellcheck` hook step, `check-action-shell.sh` and `check-shell-scripts.sh` |
| `jq` | `agnix`, `ctxharness`, `evaluated-projects`, `inline-scripts`, `issue-review`, `plumber`, `release-automerge`, `release-bump`, `release-please`, `rulesets`, `secrets`, `shell-scripts` | the scripts that call it |
| `pkl`, the runner | always | the runner starts pkl, and `scaffold-check` and `upgrade` run the runner |

### Which text is conditional, and which is kept

Text is conditional only when it states or instructs something that is false without the other builtin. Verbatim assets stay verbatim, and workflow
functions that take no `options` keep their text, because making them conditional would change a signature a repository's scaffold config calls.

| Where | Names | Treatment |
|---|---|---|
| `.mise.toml`: the `check-toolchain-version.sh` comment | `rust-ci` | conditional |
| `.mise.toml`: "like zizmor" in the actionlint comment | `zizmor` | conditional |
| `.github/hk.shared.pkl` and the seeded `hk.pkl`: "Tools are pinned in .mise.toml" | `mise` | conditional |
| `.github/hk.shared.pkl`: "matching the rust-ci workflow" | `rust-ci` | conditional |
| `.rumdl.toml`: the `mise run lint` hint | `mise` | conditional |
| the `zizmor` workflow header: `mise exec -- zizmor` and "pinned in .mise.toml" | `mise` | conditional |
| `.rumdl.toml`: the ignore of the pull request template | `pull-request-template` | kept: it does nothing when the file is absent, and protects a repository's own template |
| `actionlint.yaml`, `scan-zizmor.yml`, `plumber.yaml`: ignores and notes about the cargo-dist `release.yml` | `release` | kept: harmless entries for a file that does not exist |
| `dist-workspace.toml`: "pinned in .mise.toml" | `mise` | kept: cargo-dist is run with `mise x aqua:...`, not through the pin |
| the headers of `commit-types`, `conventional-commits`, `sync-labels`, `plumber` | each other, `dependabot`, `release-please` | kept: workflow functions that do not read the toggles (`plumber` reads only `plumberMinPoints`) |
| `pull_request_template.md`, `auto-rebase.sh`, `release-automerge.sh`: verbatim assets | `mise`, `release-please`, `pr-auto-rebase` | kept: verbatim |
| `check-toolchain-version.sh` | `rust-ci` | no longer verbatim: it reads the rust pin from `.mise.toml` |

### Couplings the package does not enforce

These stay exceptions, like `mise` and `hk` in [adopting.md](adopting.md#leaving-builtins-out-optionswithout): `release-please` expects `release` to create the GitHub
Release when `binary` is on, `release-automerge` merges what `release-please` opens, and `rust-ci`, `scaffold-check` and `upgrade` need a `.mise.toml` that pins
the toolchain or the runner.

### What leaving some builtins out does to the files that stay

- **`hk` left out** means no hooks at all: `.mise.toml` loses the `hk` pin, `HK_MISE` and `postinstall`, and `yq` and `shellcheck`
  go too unless `inline-scripts` or `actionlint` is present. The `setup` and `check` tasks are in the seeded `mise.toml`, so they stay until you delete them.
  A repository that keeps its own `hk.pkl` adds `hk = { version = "2.19.0", lazy = true }` to `mise.toml`.
- **`rust-ci` left out** drops the `clippy` and `test` steps, and the pre-push hook has no steps; real `hk validate` accepts that. **`rust-ci` and
  `rust-toolchain` left out** also drop `rustfmt` and the `rust` pin; the `fmt` task is in the seeded `mise.toml`, so it stays until you delete it. **`rumdl` left out**
  drops its step and pin; the `lint` tasks are in the seed and stay until you delete them.
- **`mise` left out** drops the sentences about mise from the hk files, `.rumdl.toml` and the `zizmor` header, and the header then runs `zizmor` directly.
- A seeded `hk.pkl` is never re-rendered, so a step that goes can break an `hk.pkl` of yours that calls it by name. `mise.lock` is not touched: run `mise lock`
  after changing `options.without`. A `.mise.toml` edited by hand is refused on the next render.
- `Presets.amendContext` refuses the keys `present` and `tools` on any template: the package sets them from `options.without`, so a Preset cannot disagree with the files that are rendered. Change `options.without` instead. Files generated as `content` in Pkl (`mise.toml`, `.mise.toml`, `.agnix.toml`, `deny.toml`, `.rumdl.toml`, `.github/hk.shared.pkl`, `hk.pkl`, `.github/ISSUE_TEMPLATE/*.yml` and the other generated configs) have no context; change them with `Presets.amendFile`.
- `crates/scaffold-release/baseline` freezes six configurations with builtins left out (`w-*`), so a later change to these files shows as a difference.
