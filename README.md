# pantheon-scaffold

![pantheon-scaffold banner](docs/assets/banner.jpg)

Defines the GitHub CI/CD of the `pantheon-*` repositories in pkl, and renders it from one scaffold config per repository, `.scaffold/config.pkl`, in the style of hk's `hk.pkl`. The workflows, hooks and tooling files a repository needs are ported into this package as **Builtins**, whatever language the repository uses. A repository can add its own **Presets**: local custom versions of a Builtin that add to it or override it. A small runner renders the files and keeps them in sync.

## Status

The four Rust repositories are on the scaffold: `pantheon-adr`, `pantheon-journal`, `pantheon-skill-auditor` and `pantheon-agentic-harness-dev-kit` each hold a `scaffold.pkl` that `init` wrote, amending v0.4.2. v0.5.2 is the latest full release, promoted on 14-12-2026; v0.5.0 (on the known-bad list) and v0.5.1 stay pre-releases. `pantheon-adr` also renders the standard set. Checked on 14-12-2026.

The runner is a Rust program (the `crates/` workspace), built with TDD, BDD (cucumber-rs) and mutation testing (cargo-mutants). Presets are supported by `render`, `check`, `upgrade` and `detach`; `init` sets up a new project, and `migrate` brings an existing one under the scaffold. What is left of the [refocus](docs/refocus-2026-11-10.md) is moving the four repositories to v0.5.2, so they pick up the Builtins added since v0.4.2: the secrets scan, the agent-docs report, Renovate as an alternative to Dependabot (`options.updater`) and the `gh actions-lock` check (`options.actionsLock`) among them. The `pr-conflict-label` Builtin, on by default, adds a `conflict` label to every open pull request that cannot merge, because GitHub's pull request list does not show conflicts ([docs/workflow-layer.md](docs/workflow-layer.md#the-pr-conflict-label-builtin)). Going from 0.4.x skips 0.5.0 and 0.5.1 for 0.5.2, and each Rust repository adds `ecosystem = "rust"` by hand; the steps are in [docs/adopting.md](docs/adopting.md#upgrading).

The package and the runner are published together as GitHub releases. The newest is on the [releases page](https://github.com/pantheon-org/pantheon-scaffold/releases/latest), and `pantheon-scaffold latest` prints it; what each release changed is in [CHANGELOG.md](CHANGELOG.md), and the checks made on each one are in [docs/release-process.md](docs/release-process.md#releases-so-far). The repository was created on 07-11-2026 after feasibility spikes.

The repository rulesets are kept as importable files in [`.github/rulesets/`](.github/rulesets/README.md); they are applied by hand, and the `rulesets` workflow (rendered here from `options.rulesets = true`) compares them with the live rulesets on `main` and weekly and warns when they drift.

Dropped for now: the rest of repository governance (merge settings), pklr, Windows, GitLab and `self-update`.

## Where to read

The pages for people who adopt the scaffold are also a website, with a menu and search: <https://pantheon-org.github.io/pantheon-scaffold/>.

| To | Read |
|---|---|
| Adopt, upgrade or leave the scaffold | [docs/adopting.md](docs/adopting.md) |
| Apply the repository rulesets (branch and tag protection) | [.github/rulesets/README.md](.github/rulesets/README.md) |
| Set up the `estate` GitHub Project, the board for the consumer census work | [docs/estate-project.md](docs/estate-project.md) |
| Compare a repository's GitHub security settings with the ones it asks for, and turn on what is missing (`settings`) | [docs/adopting.md](docs/adopting.md#the-github-security-settings), the decision in [ADR-0096](docs/adr/0096-compare-and-turn-on-security-settings-with-the-persons-own-gh-sign-in.md) |
| Start a new project under the scaffold (`init`) | [docs/init.md](docs/init.md) |
| See what an existing project would change (`migrate`, in release 0.1.8 and later) | [docs/migrate.md](docs/migrate.md) |
| Have an agent sort the drifted files of a migration (`pantheon-scaffold skill --install`) | [docs/migrate.md](docs/migrate.md#the-migrate-repository-skill), the decision in [ADR-0040](docs/adr/0040-ship-the-migrate-skill-inside-the-runner.md) |
| What `migrate` found in the four `pantheon-*` repositories | [docs/migrate-dry-runs.md](docs/migrate-dry-runs.md) |
| What the six repositories use, and which differences are a choice rather than the package moving on | [docs/consumer-census.md](docs/consumer-census.md), superseded by [docs/adoption.md](docs/adoption.md) |
| Replace stale drifted files with the package's (`migrate --accept-builtins`), and why it needs git | [docs/migrate.md](docs/migrate.md), the design in [docs/migrate-accept-builtins-design.md](docs/migrate-accept-builtins-design.md) |
| Cut or promote a release, and the accepted risks | [docs/release-process.md](docs/release-process.md) |
| Why git-cliff does not replace release-please (yet) | [docs/git-cliff-evaluation.md](docs/git-cliff-evaluation.md) |
| Why the CLI defines its command line with usage-rs instead of clap, and what each spike measured | [docs/usage-evaluation.md](docs/usage-evaluation.md), [ADR-0041](docs/adr/0041-define-the-clis-with-usage-rs-and-export-a-usage-spec.md), [the clap evaluation](docs/clap-evaluation.md) |
| Use the runner or release tool, and see the reference generated from their CLI specs | [docs/cli-reference.md](docs/cli-reference.md), [docs/release-reference.md](docs/release-reference.md) |
| Where CI time goes, and what to change about caching, cancellation and runners | [docs/ci-time-analysis.md](docs/ci-time-analysis.md) |
| See why a failed run was re-run, or what the outage comment on a pull request does | [docs/ci-outage-retry.md](docs/ci-outage-retry.md), the decision in [ADR-0086](docs/adr/0086-retry-an-outage-once-and-offer-a-re-run-from-the-pull-request.md) |
| See why a red bot pull request has an issue, and run or turn off the workflow that files it | [docs/bot-pr-failures.md](docs/bot-pr-failures.md), the decision in [ADR-0067](docs/adr/0066-file-a-red-bot-pull-request-as-a-bug-issue.md) |
| Why workflows are grouped by domain in recipes and how a duplicate of a Builtin is found | [docs/workflow-domains-evaluation.md](docs/workflow-domains-evaluation.md), [ADR-0048](docs/adr/0048-render-the-analysis-and-testing-recipes-by-default.md), [ADR-0049](docs/adr/0049-detect-per-repo-files-that-duplicate-a-builtin.md) |
| Install the runner, and what `upgrade`, `render`, `check` and `detach` do | [docs/runner-install.md](docs/runner-install.md), [docs/runner-upgrade.md](docs/runner-upgrade.md), [docs/runner-lifecycle.md](docs/runner-lifecycle.md), [docs/runner-safety.md](docs/runner-safety.md) |
| Change the contract (generated from the Rust types), or check that the schema, the runner and the package agree | [docs/contract-drift.md](docs/contract-drift.md) |
| Run `check` in CI | [docs/check-in-ci.md](docs/check-in-ci.md) |
| See how a pull request is held to updating the pages that describe what it changes (`Docs drift`) | [docs/docs-drift.md](docs/docs-drift.md) |
| File or work an issue, and the shape the forms and the API use | [docs/issues.md](docs/issues.md) |
| Create the issue types and fields the tracker uses | [.github/issue-types/README.md](.github/issue-types/README.md) |
| See what to work on next, and how an issue is rated | the pinned Backlog issue, or `cargo run -p scaffold-release -- backlog render`; the rule in [.agents/rules/triage.md](.agents/rules/triage.md) |
| Keep the backlog order in one pinned issue (`options.backlogIssue`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-backlog-issue-builtin), the decision in [ADR-0035](docs/adr/0035-publish-the-backlog-order-to-one-pinned-issue.md) |
| Review each new issue, and rank only issues at a planned or started native Status (`options.issueReview`, `options.backlogGate`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-issue-review-builtin), the decisions in [ADR-0060](docs/adr/0060-review-new-issues-and-rank-only-issues-a-review-marked-ready.md) and [ADR-0072](docs/adr/0072-gate-the-backlog-page-on-the-native-issue-status.md) |
| Run an issue's acceptance criteria as Gherkin scenarios that fail the pull request (`options.bdd`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-bdd-builtin), the decision in [ADR-0057](docs/adr/0057-run-acceptance-criteria-as-gherkin-scenarios-in-an-opt-in-bdd-builtin.md) |
| Write idiomatic Rust, and ship the same rule to another Rust repository (`options.rustIdioms`) | [.agents/rules/rust.md](.agents/rules/rust.md), [docs/workflow-layer.md](docs/workflow-layer.md#the-rust-idioms-builtin), the decision in [ADR-0038](docs/adr/0038-ship-an-idiomatic-rust-rulebook-as-an-opt-in-builtin.md) |
| Install the runner on Windows (`options.windows`) | [docs/runner-install.md](docs/runner-install.md#installing-on-windows) |
| Build a Windows binary in your release (`options.windowsBinary`) | [docs/adopting.md](docs/adopting.md#upgrading) |
| Bound the size and nesting of Rust functions (`options.rustComplexity`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-rust-complexity-builtin) |
| Stop a hung Rust test in CI with cargo-nextest (`options.rustNextest`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-rust-nextest-builtin) |
| Fail CI on unused Rust dependencies (`options.rustUnusedDeps`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-rust-unused-deps-builtin) |
| Refuse a committed merge-conflict marker, in the pre-commit hook and in CI (`options.conflictMarkers`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-conflict-markers-builtin) |
| Stop a pull request growing a file past its line limit (`options.fileSizeLimits`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-file-size-builtin) |
| Lint and test a repository's own shell scripts in CI (`options.shellScripts`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-shell-scripts-builtin) |
| Look again each quarter at the outside projects a repository evaluated (`options.evaluatedProjects`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-evaluated-projects-builtin) |
| Set the repository variables that let workflows rate the issues they open (`options.issueFieldVariables`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-issue-field-variables-builtin) |
| Hold a pull request whose diff touches sensitive files or adds risky lines until a person labels it (`options.agentPolicy`), or a code owner comments `/approve` (`options.agentPolicyCommand`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-agent-policy-builtin) |
| Tell the other live sessions what landed, and what not to duplicate | [docs/session-notices.md](docs/session-notices.md), the rule in [.agents/rules/notices.md](.agents/rules/notices.md) |
| List the agent worktrees and remove the finished ones without losing work | [docs/worktrees.md](docs/worktrees.md) |
| Hold each agent session to one issue: refuse another issue's branch, keep the title, gate the archive | [.agents/plugins/issue-session/README.md](.agents/plugins/issue-session/README.md), [ADR-0067](docs/adr/0067-hold-each-agent-session-to-one-issue-with-a-typescript-plugin.md) |
| Write, pick up or close a session handover | [the session-handover skill](.agents/skills/session-handover/SKILL.md), the plugin in [.opencode/plugins/handover/README.md](.opencode/plugins/handover/README.md) |
| Store a GitHub App token in fnox on a new machine | [docs/guides/fnox-github-app-token.md](docs/guides/fnox-github-app-token.md) |
| Create the adoption reporter GitHub App | [docs/guides/create-reporter-github-app.md](docs/guides/create-reporter-github-app.md) |
| Deploy the adoption verifier (Cloudflare Worker) | [docs/guides/deploy-the-adoption-verifier.md](docs/guides/deploy-the-adoption-verifier.md) |
| Require a reason for each workflow and script of a repository's own (`options.localFiles`) | [docs/adopting.md](docs/adopting.md#local-files), the decision in [ADR-0100](docs/adr/0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md) |
| See what the scaffold offers, what a repository has on and how to switch on the rest (`builtins`), and tell agents to look there first (`options.scaffoldFirst`) | [docs/builtins.md](docs/builtins.md), [docs/workflow-layer.md](docs/workflow-layer.md#the-scaffold-first-builtin) |
| Find out whether a scaffold config is valid, without rendering it (`doctor`) | [docs/doctor.md](docs/doctor.md) |
| Publish a documentation site from the repository's own Markdown (`options.astroSite` and `site prepare`) | [docs/site.md](docs/site.md), the decision in [ADR-0097](docs/adr/0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md) |
| Build and change this repository's own documentation site | [docs/own-site.md](docs/own-site.md) |
| Run the repository's mise tasks as CI checks (`mise-ci`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-mise-ci-builtin) |
| Choose Dependabot or Renovate to keep dependencies current (`options.updater`) | [docs/feature-toggles.md](docs/feature-toggles.md#the-dependency-updater), the decision in [ADR-0030](docs/adr/0030-offer-renovate-as-the-dependency-updater-beside-dependabot.md) |
| Pin and verify the actions a repository's workflows use (`options.actionsLock`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-actions-lock-builtin) |
| Score a repository's supply-chain posture with OpenSSF Scorecard (`scorecard`, `options.scorecardPublish`) | [docs/workflow-layer.md](docs/workflow-layer.md#the-scorecard-builtin) |
| Keep the repository's own `mise.toml` while the scaffold owns the pins | [docs/tooling-layer.md](docs/tooling-layer.md#wave-b-misetoml-and-misetoml) |
| Change what the package renders for your repository (Presets) | [docs/presets.md](docs/presets.md), the design in [docs/presets-design.md](docs/presets-design.md) |
| See what the package renders | [docs/tooling-layer.md](docs/tooling-layer.md), [docs/workflow-layer.md](docs/workflow-layer.md), [docs/feature-toggles.md](docs/feature-toggles.md) |
| See where each Builtin lives (`pkl/Builtins/<name>/`) | [docs/workflow-layer.md](docs/workflow-layer.md#where-the-builtins-live) |
| Find a Builtin's tests or add one for a script or Builtin | [tests/shell/README.md](tests/shell/README.md), [features/README.md](features/README.md), the layout in [ADR-0042](docs/adr/0042-colocate-each-builtins-tests-with-the-builtin.md) |
| Add or grade an agent skill, and the B it must reach | [docs/agent-skills.md](docs/agent-skills.md) |
| Why the repository is built the way it is (architecture decisions), and how to record a new one | [docs/adr/README.md](docs/adr/README.md) |
| What we decided not to do, and what would reopen it | [docs/not-doing.md](docs/not-doing.md) |
| Give agents their own GitHub account, if native code owner review is taken up | [docs/agent-machine-account.md](docs/agent-machine-account.md) |
| See the evidence for a release | [proof-report-0.1.3.md](docs/evidence.md#release-proof), [security-dossier-0.1.5.md](docs/evidence.md#release-proof) |
| See what changed in the refocus, and what was dropped | [docs/refocus-2026-11-10.md](docs/refocus-2026-11-10.md) |
| See the archived evidence, and how to re-run it | [docs/evidence.md](docs/evidence.md) |
| See which runner files move to Rust, stay, or are re-pointed | [docs/runner-file-sort.md](docs/runner-file-sort.md) |

Licence: MIT.
