# Scaffold Agent Collaboration Guide

This is the common instruction file for every agent working in this repository. The domain rules live in `.agents/rules/`; read them before working.

## Project Purpose

- Define the GitHub CI/CD of the `pantheon-*` repositories in pkl, as Builtins, and render it from one scaffold config per repository (`.scaffold/config.pkl` in a consumer; this repository keeps its at the root as `.scaffold.pkl`, ADR-0064, ADR-0089).
- Keep a small Rust runner (`pantheon-scaffold`) that renders, checks, upgrades and detaches those files, and sets up new projects (`init`, `migrate`).
- Prefer small, targeted edits over broad rewrites. Read `README.md` for the current status.

## Engineering Principles

Respect these, in this order of use:

- TDD
- BDD
- KISS, where it applies
- YAGNI, where it applies
- DRY, where it applies
- SOLID, where it applies

## Language Preference

- The project's code is Rust. Write all new code in Rust, to the [idiomatic Rust rule](.agents/rules/rust.md).
- GitHub Actions scripts are Shell scripts under `.github/scripts/`, each with a bats test beside the Builtin that ships it
  (`pkl/Builtins/<name>/tests/`), or in `tests/shell/` when it belongs to no Builtin.
- No tool or test of this repository is TypeScript any more, with two recorded exceptions: `.opencode/plugins/handover/` is an OpenCode plugin, which can only be TypeScript ([ADR-0027](docs/adr/0027-write-the-handover-plugin-in-typescript-outside-the-rust-workspace.md)), and the issue-session plugin shares one core, `.agents/plugins/issue-session/`, between its Claude Code hooks in `.claude/hooks/issue-session/` and its OpenCode plugin in `.opencode/plugins/issue-session/` ([ADR-0067](docs/adr/0067-hold-each-agent-session-to-one-issue-with-a-typescript-plugin.md)). Each sits outside the cargo workspace, has no runtime dependency and is tested with `bun test --coverage` in its folders (`mise run test:handover`, `mise run test:issue-session`). Everything else new is Rust. The `runner/` folder is gone (Phase 8 of `docs/ts-tooling-rust-port.md`; history: `docs/runner-file-sort.md`), and the `bun` pin stays for the handover plugin.

## Repository Map

- `crates/scaffold-cli`: the runner binary. `crates/scaffold-cli/src/cli.rs` declares its commands in `usage-rs`; `crates/scaffold-cli/src/skill.rs` and `crates/scaffold-cli/build.rs` carry the `migrate-repository` skill from `.agents/skills/` ([ADR-0040](docs/adr/0040-ship-the-migrate-skill-inside-the-runner.md)); a change to that skill changes the binary. Its `settings` command is the only one that changes a repository's settings on GitHub, with the `gh` sign-in of the person who runs it ([ADR-0096](docs/adr/0096-compare-and-turn-on-security-settings-with-the-persons-own-gh-sign-in.md)): test it against a fake `gh`, never a live repository.
- `crates/scaffold-core`: shared library code. `src/site/` is the `site prepare` command, which turns Markdown into the pages of a documentation site ([docs/site.md](docs/site.md)); it parses Markdown with `pulldown-cmark`, the one place here that does.
- `crates/scaffold-release`: the repository's own maintenance tooling (build, smoke, promote, pins, the not-doing page, the deny.toml review dates, the backlog check, the session notices and the worktree inventory and prune, [docs/worktrees.md](docs/worktrees.md)). The backlog order itself is `scaffold-core`'s, so the runner's `backlog render` and `backlog publish` use it too, and so does `backlog migrate-status`, which moves the issues an old `Readiness` field marked `Ready` to the planned native Status ([ADR-0072](docs/adr/0072-gate-the-backlog-page-on-the-native-issue-status.md)).
- `crates/scaffold-features`: the cucumber harness for `features/` and `pkl/Builtins/<name>/tests/`.
- Crate dependencies: `scaffold-cli` and `scaffold-release` may depend on `scaffold-core`, `scaffold-package-tests` on `scaffold-cli` and `scaffold-core`, and `scaffold-reporter-worker` on `scaffold-reporter-verify`; no other crate of this repository may depend on another, in any dependency kind. `crates/scaffold-package-tests/tests/architecture.rs` fails on any other edge; a new one changes its list and this line ([ADR-0078](docs/adr/0078-check-crate-dependency-direction-with-a-test-over-cargo-metadata.md)).
- `.github/actions/`: composite actions for this repository's hand-written workflows: `setup-mise` (the one use of mise-action there), `setup-rust` (the version from `rust-toolchain.toml`), `mitts` and `download-tool` (a built tool, checked against its digest before it runs). Rendered workflows share their setup through `pkl/Builtins/Shared.pkl` instead. All of them are rendered: those four come from `presets/own-actions.pkl`, so change them there. `agnix/` holds the steps of the `agnix` job and their scripts (`options.localActions`, [ADR-0085](docs/adr/0085-render-a-jobs-steps-as-a-local-action-after-presets-apply.md)).
- `tests/shell/`: the shared `test_helper.bash` and the bats tests of the Shell scripts in `.github/scripts/` that belong to no Builtin; a Builtin's tests live in `pkl/Builtins/<name>/tests/` (`mise run test:shell`; `mise run lint:shell` runs ShellCheck and fails a hand-written script with no test; [how to write one](tests/shell/README.md)).
- `features/`: black-box behaviour of the runner, written as `.feature` files shared by several Builtins or by none.
- `pkl/`: the package. `pkl/Builtins/<name>/` is one Builtin, with its assets, its bats tests and the single-Builtin `.feature` files in `tests/`; `pkl/PklProject` holds the package version and excludes every `tests/` folder from the zip.
- `presets/`: this repository's own Presets, applied by `.scaffold.pkl`.
- `site/`: the setup of this repository's documentation site, all of it rendered by the `astro-site` Builtin. The pages are Markdown in `docs/`, listed in `astroSite` in `.scaffold.pkl`; `mise run site:install`, `site:build` and `site:preview` build and serve it ([docs/own-site.md](docs/own-site.md)).
- `.scaffold.pkl`: this repository, rendered by its own scaffold.
- `.opencode/plugins/handover/`: the OpenCode handover plugin, a TypeScript package outside the workspace. `src/core/` is harness-neutral; `src/opencode/` is the adapter. [.opencode/plugins/handover/README.md](.opencode/plugins/handover/README.md).
- `.agents/plugins/issue-session/`: the shared core of the issue-session plugin, which holds each session to one issue; `.claude/hooks/issue-session/` is its Claude Code hook entry, which `presets/claude-hooks.pkl` wires into `.claude/settings.json`; `.opencode/plugins/issue-session/` is its OpenCode adapter. Claude Code code stays out of `.opencode/` and OpenCode code out of `.claude/`. [.agents/plugins/issue-session/README.md](.agents/plugins/issue-session/README.md).
- `docs/`: design and process documents. `README.md` has the reading table.
- `docs/adr/`: architecture decision records, one file per decision, with an index in `docs/adr/README.md`. The [ADR rule](.agents/rules/adr.md) says when and how to write one.
- `.context/`: gitignored working notes. Keep it out of every commit.
- `AGENTS.md`: this common instruction file, at the repository root.
- `.agents/rules/`: the domain rules, one file each; they are part of these instructions.
- `.agents/skills/`: shared skill definitions, one folder per skill with a `SKILL.md`. The `skills-audit` pre-push step and CI's `Audit skills` job fail a skill graded below B ([docs/agent-skills.md](docs/agent-skills.md)).
- `.agents/agents/`: shared agent definitions, one Markdown file per agent.
- `CLAUDE.md`: Claude Code's entry point; it imports `AGENTS.md`, and `.claude/rules` is a symlink to `.agents/rules`.
- `.opencode/opencode.jsonc`: OpenCode's own project configuration; it loads this file and `.agents/rules/*.md`.

## Agent Workflow

0. Start from the current `main`: run `git fetch origin main`, branch from `origin/main` and read it, not the tree you found, and name the commit you started from in the pull request's Notes. Other sessions merge while you work, so a baseline you read an hour ago may already be replaced. The pre-push hook refuses a push when `origin/main` has since changed a file your branch also changes: merge `origin/main`, run the checks again, then push ([git-hooks.md](.agents/rules/git-hooks.md)).
1. Read the relevant doc under `docs/` before changing the code or Builtin it describes.
2. Write the test or feature first (TDD, BDD), then the change.
3. Keep changes scoped to the request. An unrelated finding that takes under an hour is fixed in the same pull request, in its own commit; report any other once, at the end, and file it only as [new-issues.md](.agents/rules/new-issues.md) allows.
4. When a change makes an architectural decision, record it as an ADR in the same change, as [adr.md](.agents/rules/adr.md) says. Read `docs/adr/README.md` first: the decision may already be recorded, or you may be reversing one.
5. Commit in small, atomic steps, as [commits.md](.agents/rules/commits.md) says.
6. Run the [validation commands](.agents/rules/validation.md) before finishing. Build, check and test the workspace with `mise run build`, `mise run check` and `mise run test:rust`: they use Mitts where it is installed, so a new worktree reuses the dependencies another one built, and cargo where it is not ([ADR-0061](docs/adr/0061-build-and-test-the-rust-workspace-with-mitts-locally-now-and-in-ci-after-measurement.md)). The tests run under cargo-nextest, which stops a hung one, with `cargo test --doc` for the doctests ([ADR-0073](docs/adr/0073-adopt-cargo-nextest-here-and-offer-it-in-rust-ci.md)). The `hk` pre-push hook runs `clippy`, `cargo nextest run --workspace --exclude scaffold-features --locked` with `cargo test --doc` (through Mitts where it is installed) and the `cargo mutants --in-diff` commands through `.github/scripts/run-mutation-tests.sh` when Rust changes (the tests also run when Markdown or `docs/` changes, because they read those pages), so a failing test or surviving mutant stops the push; its `builtin-asset-tests` step fails a Builtin shell asset that no bats file beside it names, and its `loosened-gates` step refuses a mutant exclusion added without a `Gate-Loosened: <reason>` commit line ([git-hooks.md](.agents/rules/git-hooks.md)).
7. Keep `README.md`, this file (`AGENTS.md`) and the matching `docs/*.md` current: update them in the same commit when behaviour, commands, options or layout change ([docs rule](.agents/rules/docs.md)). `README.md` and `AGENTS.md` are read first by every person and every agent; a stale one is a wrong instruction, not a cosmetic issue.
   CI's `Docs drift` job fails a pull request that changes the source a mapped page describes without touching the page (`.github/docs-map.txt`, [docs/docs-drift.md](docs/docs-drift.md)); a change that needs no documentation says `Docs-Not-Needed: <reason>` in a commit message. The `hk` pre-push step `docs-drift` runs the same script, so run it after committing, not before: it reads the committed diff ([git-hooks.md](.agents/rules/git-hooks.md)).
   CI's `Markdown` job also fails on a link to a file or heading that does not exist (`bash .github/scripts/check-links.sh`, with `lychee` from `mise.toml`); the external links are checked weekly, not on a pull request.

## Reviewing a Spike

A Spike review is a read-only assessment, not the Spike itself. Use the `spike-review` skill
when asked to review a completed Spike issue, report or evidence bundle. For a pull request,
use `pr-review-loop` to drive its checks, comments and fixes to green and `pr-findings-review`
to judge a finding, a claimed fix or a documentation claim; neither is a Spike gate.

- Pin the artifact (issue or path, commit or ref) and the decision it must unlock before
  spawning reviewers. If it has no answerable question or recommendation, report that instead
  of reviewing it.
- Spawn the four reviewers independently and in parallel: Skeptic, Builder, Security and
  Steward. Give each the same brief and none of the others' reports. They do not edit files,
  post comments, open pull requests or spawn agents; each returns one structured report to
  the lead.
- The Security reviewer owns the threat model and reports assets, trust boundaries, abuse
  paths, controls, mitigations and residual risk. Every other reviewer still flags a security
  concern it notices; the lead does not accept a critical or high security finding until it is
  fixed or explicitly accepted by the owner.
- The lead checks contested and blocking claims itself. Do not decide by majority vote: an
  evidence-backed blocker stands until answered or explicitly accepted by the owner.
- Return one verdict — `accept`, `accept with conditions`, `return for evidence`, `reject` or
  `decision needed` — with the evidence table, disagreements and next action. A review closes
  no issue, posts no comment and writes no ADR unless the user asks.

## Guarded invariants

- **The contract.** `contract.schema.json` is generated from the `serde` types in `crates/scaffold-core/src/contract.rs`, and `pkl/Config.pkl` renders the document. Change the types, run `cargo run -p scaffold-core --example render-contract-schema --features schema`, and commit the file it writes; never edit the schema by hand. The `contract_drift` and `contract_schema` tests, the `contract-schema` hook step and the `Contract schema drift` CI job fail on drift ([docs/contract-drift.md](docs/contract-drift.md)).
- **The CLI reference.** `docs/cli-reference.md` and `docs/release-reference.md` are generated from `<binary> __usage_spec__` by the pinned `usage` CLI, then formatted with the pinned `rumdl` and `.rumdl.toml`. Change the declarations in `crates/scaffold-cli/src/cli.rs`, `crates/scaffold-cli/src/skill.rs` or `crates/scaffold-release/src/cli.rs`, build both binaries (`cargo build --locked -p scaffold-cli -p scaffold-release`), and run `bash .github/scripts/check-cli-reference.sh --write`; never edit the pages by hand. The `.github/scripts/check-cli-reference.sh` script lints both specs and compares the regenerated pages with the committed ones, and the `CLI reference` CI job fails on drift (`.agents/rules/validation.md`).

## Rules

These files are part of these instructions. Read the ones your change touches.

- [Look at the scaffold first](.agents/rules/scaffold-first.md): read it before adding CI, tooling or a script. This checkout is the package, so the command here is `cargo run -q -p scaffold-cli -- builtins --allow-local-package pkl`, and a Builtin that is missing is added here
- [Architecture decisions](.agents/rules/adr.md)
- [Shared agent artifacts](.agents/rules/agent-artifacts.md)
- [Commits](.agents/rules/commits.md)
- [Documentation](.agents/rules/docs.md)
- Filing an issue: use the [issue skill](.agents/skills/issue/SKILL.md), loaded on demand rather than every session.
- [Triage](.agents/rules/triage.md)
- [New issues](.agents/rules/new-issues.md)
- [Session notices](.agents/rules/notices.md)
- [Onboarding and dry run reports](.agents/rules/dry-runs.md)
- [Idiomatic Rust](.agents/rules/rust.md)
- [TypeScript standards](.agents/rules/typescript.md)
- [Step-by-step instructions](.agents/rules/instructions.md)
- [Rendered files](.agents/rules/rendered-files.md)
- [CI failures](.agents/rules/failures.md)
- [CI scripts](.agents/rules/ci-scripts.md)
- [Validation commands](.agents/rules/validation.md)
- [Pull requests](.agents/rules/pull-requests.md)
- [Consumer impact](.agents/rules/consumer-impact.md)
- [Git hooks](.agents/rules/git-hooks.md)
- [Safety constraints](.agents/rules/safety.md)
