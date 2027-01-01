# Architecture decision records

An ADR records one decision that shapes how this repository is built: what was decided, why, what else was weighed and what it costs. How to write one, and when, is the rule [`.agents/rules/adr.md`](../../.agents/rules/adr.md). Start from [template.md](template.md).

ADR-0002 to ADR-0022 were written on 2026-12-06 from the design records, the git history and the code, and are marked `Inferred`. Their dates are the day each decision landed. Where a source gave no alternatives or no reason, the ADR says so.

ADR-0019 to ADR-0022 are `Proposed`: they record what was built, and wait for the owner to confirm the reasons before they become `Accepted`.

Where the other kinds of record live:

| It is | It goes in |
|---|---|
| A decision taken, with options weighed | here |
| A decision considered and not taken, and what would reopen it | [not-doing.md](../not-doing.md) |
| The detailed evidence for a decision | the design record it links ([presets-design.md](../presets-design.md), [templates-design.md](../templates-design.md) and others) |
| What the code does now | the pages listed in the [README](../../README.md#where-to-read) |

## Index

| ADR | Decision | Status | Date |
|---|---|---|---|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions as ADRs | Accepted | 2026-12-06 |
| [0002](0002-define-pantheon-ci-cd-as-pkl-builtins.md) | Define the CI/CD of the pantheon repositories as pkl Builtins rendered from one scaffold.pkl | Accepted | 2026-11-10 |
| [0003](0003-write-the-runner-in-rust-and-evaluate-pkl-with-the-pinned-binary.md) | Write the runner in Rust and evaluate pkl through the pinned pkl binary | Accepted | 2026-11-10 |
| [0004](0004-port-the-remaining-typescript-tooling-to-rust.md) | Port the remaining TypeScript tooling to Rust and remove bun | Accepted | 2026-11-15 |
| [0005](0005-generate-the-contract-schema-from-rust-types.md) | Generate the contract schema from the Rust types and guard it against drift | Accepted | 2026-12-04 |
| [0006](0006-customise-builtins-with-presets.md) | Customise Builtins with Presets | Accepted | 2026-11-11 |
| [0007](0007-render-builtin-templates-with-minijinja.md) | Render Builtin templates with minijinja in the runner | Superseded | 2026-11-14 |
| [0008](0008-classify-files-and-guard-writes-and-deletes.md) | Classify rendered files as owned, seed or external, and guard writes and deletes | Accepted | 2026-11-07 |
| [0009](0009-release-as-a-pre-release-and-promote-separately.md) | Release the package and the runner together as a pre-release, and promote separately | Superseded | 2026-11-07 |
| [0010](0010-let-release-please-own-versions-and-do-not-adopt-git-cliff.md) | Let release-please own versions and changelog, and do not adopt git-cliff | Accepted | 2026-11-15 |
| [0011](0011-ship-the-runner-as-native-static-binaries-for-three-targets.md) | Ship the runner as native binaries for three targets, static on Linux | Accepted | 2026-11-11 |
| [0012](0012-verify-release-provenance-before-upgrade-writes.md) | Verify release provenance before `upgrade` writes anything | Accepted | 2026-11-07 |
| [0013](0013-keep-agent-rules-skills-and-agents-in-one-place.md) | Keep agent rules, skills and agent definitions in one place under `.agents/` | Accepted | 2026-12-03 |
| [0014](0014-gate-agent-skills-with-the-skill-auditor.md) | Gate agent skills with the skill auditor, at grade B, in its eval layout | Accepted | 2026-12-04 |
| [0015](0015-freeze-a-baseline-render-to-catch-unintended-changes.md) | Freeze a baseline render to catch unintended changes in what repositories get | Accepted | 2026-11-16 |
| [0016](0016-build-with-tdd-bdd-features-and-mutation-testing.md) | Build the runner with TDD, black-box cucumber features and mutation testing | Accepted | 2026-11-10 |
| [0017](0017-adopt-existing-repositories-with-migrate.md) | Adopt existing repositories with `migrate`, and replace stale drift only on a clean git tree | Accepted | 2026-11-13 |
| [0018](0018-build-release-tooling-in-a-job-with-no-token.md) | Build and run tooling in a job with no token, and apply its output in a job that never runs it | Accepted | 2026-11-15 |
| [0019](0019-own-the-scaffold-pins-in-a-dotfile-and-keep-mise-toml-for-the-repository.md) | Own the scaffold pins in `.mise.toml` and keep `mise.toml` for the repository | Proposed | 2026-12-04 |
| [0020](0020-leave-builtins-out-with-options-without.md) | Leave Builtins out with `options.without`, and fail when one that is needed is left out | Proposed | 2026-11-13 |
| [0021](0021-add-an-opt-in-pages-builtin-with-the-deploy-permissions-in-one-job.md) | Add an opt-in `pages` Builtin that keeps the deploy permissions in one job | Proposed | 2026-12-06 |
| [0022](0022-add-a-doctor-command-that-shows-the-packages-own-errors.md) | Add a read-only `doctor` command that shows the package's own errors | Proposed | 2026-12-06 |
| [0023](0023-test-the-ci-shell-scripts-with-bats.md) | Test the CI shell scripts with bats | Superseded | 2026-12-06 |
| [0024](0024-gate-the-release-automerge-on-the-release-pull-requests-checks.md) | Gate the release automerge on the release pull request's checks | Proposed | 2026-12-07 |
| [0025](0025-rate-open-issues-with-priority-and-effort-labels.md) | Rate open issues with priority and effort labels, and derive the backlog page | Superseded | 2026-12-14 |
| [0026](0026-require-a-pull-request-to-name-an-issue.md) | Require a pull request to name an issue, in the description and in the branch | Proposed | 2026-12-14 |
| [0027](0027-write-the-handover-plugin-in-typescript-outside-the-rust-workspace.md) | Write the handover plugin in TypeScript outside the Rust workspace | Accepted | 2026-12-14 |
| [0028](0028-record-the-kind-priority-and-effort-in-native-issue-types-and-fields.md) | Record the kind, priority and effort in native issue types and fields | Accepted | 2026-12-14 |
| [0029](0029-print-the-backlog-order-on-demand-instead-of-storing-a-page.md) | Print the backlog order on demand instead of storing a page | Superseded | 2026-12-14 |
| [0030](0030-offer-renovate-as-the-dependency-updater-beside-dependabot.md) | Offer Renovate as the dependency updater beside Dependabot | Accepted | 2026-12-14 |
| [0031](0031-test-scaffold-core-laws-with-quickcheck-properties.md) | Test scaffold-core's laws with quickcheck properties | Proposed | 2026-12-15 |
| [0032](0032-warn-about-a-tracked-cache-folder-from-the-rendered-script.md) | Warn about a tracked cache folder from the rendered script | Accepted | 2026-12-15 |
| [0033](0033-require-a-consumer-impact-answer-on-issues-and-pull-requests.md) | Require a consumer-impact answer on issues and pull requests | Accepted | 2026-12-15 |
| [0034](0034-default-release-automerge-to-always.md) | Default releaseAutomerge to always, and pin existing consumers to variable on upgrade | Accepted | 2026-12-15 |
| [0035](0035-publish-the-backlog-order-to-one-pinned-issue.md) | Publish the backlog order to one pinned issue | Accepted | 2026-12-15 |
| [0036](0036-let-gh-actions-lock-own-action-pinning-in-rendered-workflows.md) | Let gh actions-lock own action pinning in rendered workflows | Accepted | 2026-12-15 |
| [0037](0037-cancel-the-run-from-a-watcher-job-when-a-job-fails.md) | Cancel the run from a watcher job when a job fails | Proposed | 2026-12-15 |
| [0038](0038-ship-an-idiomatic-rust-rulebook-as-an-opt-in-builtin.md) | Ship an idiomatic Rust rulebook as an opt-in Builtin | Accepted | 2026-12-15 |
| [0039](0039-replace-the-hand-written-cli-parsers-with-clap.md) | Replace the hand-written CLI parsers with clap | Superseded | 2026-12-16 |
| [0040](0040-ship-the-migrate-skill-inside-the-runner.md) | Ship the migrate skill inside the runner | Proposed | 2026-12-16 |
| [0041](0041-define-the-clis-with-usage-rs-and-export-a-usage-spec.md) | Define the CLIs with usage-rs and export a usage spec | Proposed | 2026-12-16 |
| [0042](0042-colocate-each-builtins-tests-with-the-builtin.md) | Colocate each Builtin's tests with the Builtin | Proposed | 2026-12-16 |
| [0043](0043-generate-builtin-configs-from-pkl-code.md) | Generate Builtin config files from Pkl code | Accepted | 2026-12-16 |
| [0044](0044-report-consumer-adoption-through-a-dedicated-github-app.md) | Report consumer adoption through a dedicated GitHub App | Superseded | 2026-12-17 |
| [0045](0045-verify-adoption-reports-with-github-oidc-in-a-worker.md) | Verify adoption reports with GitHub OIDC in a Cloudflare Worker | Accepted | 2026-12-18 |
| [0046](0046-promote-a-release-automatically-after-its-verify-jobs-pass.md) | Promote a release automatically after its verify jobs pass | Accepted | 2026-12-18 |
| [0047](0047-gate-required-checks-at-the-job-level-on-changed-paths.md) | Gate required checks at the job level on changed paths | Accepted | 2026-12-17 |
| [0048](0048-render-the-analysis-and-testing-recipes-by-default.md) | Render the analysis and testing recipes by default | Accepted | 2026-12-18 |
| [0049](0049-detect-per-repo-files-that-duplicate-a-builtin.md) | Detect per-repo files that duplicate a Builtin | Accepted | 2026-12-18 |
| [0050](0050-build-release-binaries-on-the-release-pull-request-not-on-every-pull-request.md) | Build the release binaries on the release pull request, not on every pull request | Proposed | 2026-12-18 |
| [0051](0051-record-the-builtin-behind-each-file-in-the-manifest.md) | Record the Builtin behind each file in the manifest | Proposed | 2026-12-18 |
| [0052](0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md) | Mutate the pushed diff on main and the full set nightly in shards | Superseded | 2026-12-18 |
| [0053](0053-run-renovate-in-full-mode-and-pin-its-dashboard.md) | Run Renovate in full mode and pin its Dependency Dashboard | Accepted | 2026-12-19 |
| [0054](0054-re-run-a-cancelled-bump-check-once-with-the-workflow-token.md) | Re-run a cancelled bump check once, with the workflow token | Accepted | 2026-12-19 |
| [0055](0055-read-the-executable-mode-from-the-git-index-on-windows.md) | Read the executable mode from the git index on Windows | Proposed | 2026-12-19 |
| [0056](0056-dry-run-the-release-build-on-the-release-pull-request-in-every-repository-with-a-binary.md) | Dry-run the release build on the release pull request in every repository with a binary | Proposed | 2026-12-20 |
| [0057](0057-run-acceptance-criteria-as-gherkin-scenarios-in-an-opt-in-bdd-builtin.md) | Run acceptance criteria as Gherkin scenarios in an opt-in bdd Builtin | Proposed | 2026-12-21 |
| [0058](0058-accept-refs-only-on-a-feature-or-with-the-remaining-criteria-listed.md) | Accept Refs only on a Feature or with the remaining criteria listed | Accepted | 2026-12-21 |
| [0059](0059-depend-on-no-external-pkl-package-for-builtin-configs.md) | Depend on no external Pkl package for Builtin configs | Accepted | 2026-12-22 |
| [0060](0060-review-new-issues-and-rank-only-issues-a-review-marked-ready.md) | Review new issues and rank only issues a review marked Ready | Accepted | 2026-12-21 |
| [0061](0061-build-and-test-the-rust-workspace-with-mitts-locally-now-and-in-ci-after-measurement.md) | Build and test the Rust workspace with Mitts, locally now and in CI after measurement | Superseded | 2026-12-22 |
| [0062](0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md) | Keep a consumer's scaffold files under .scaffold and move them on render | Accepted | 2026-12-22 |
| [0063](0063-retire-archive-and-cite-its-evidence-from-docs-evidence.md) | Retire archive/ and cite its evidence from docs/evidence.md | Accepted | 2026-12-22 |
| [0064](0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md) | Leave the package's own repository out of the .scaffold layout | Accepted | 2026-12-23 |
| [0065](0065-run-arbitre-as-an-advisory-workflow-linter.md) | Run arbitre as an advisory workflow linter | Accepted | 2026-12-23 |
| [0066](0066-file-a-red-bot-pull-request-as-a-bug-issue.md) | File a red bot pull request as a Bug issue | Accepted | 2026-12-23 |
| [0067](0067-hold-each-agent-session-to-one-issue-with-a-typescript-plugin.md) | Hold each agent session to one issue with a TypeScript plugin | Accepted | 2026-12-23 |
| [0068](0068-let-a-preset-remove-a-built-in-job-with-removejob.md) | Let a Preset remove a built-in job with removeJob | Accepted | 2026-12-23 |
| [0069](0069-keep-installing-the-secret-scanners-by-pinned-download.md) | Keep installing the secret scanners by pinned download | Accepted | 2026-12-23 |
| [0070](0070-sum-up-every-check-in-one-comment-from-a-workflow-run-workflow.md) | Sum up every check in one notice from a workflow_run workflow | Accepted | 2026-12-24 |
| [0071](0071-build-and-test-with-mitts-in-ci-and-keep-cargo-mutants-on-cargo.md) | Build and test with Mitts in CI, and keep cargo mutants on cargo | Accepted | 2026-12-24 |
| [0072](0072-gate-the-backlog-page-on-the-native-issue-status.md) | Gate the backlog page on the native issue Status | Accepted | 2026-12-22 |
| [0073](0073-adopt-cargo-nextest-here-and-offer-it-in-rust-ci.md) | Adopt cargo-nextest here, and offer it in rust-ci as an opt-in | Accepted | 2026-12-24 |
| [0074](0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md) | Declare a moved file in the contract and move it on render | Proposed | 2026-12-24 |
| [0075](0075-gate-pull-requests-on-their-diff-from-the-base-branch.md) | Gate pull requests on their diff from the base branch | Superseded | 2026-12-24 |
| [0076](0076-let-a-render-through-on-the-scaffolds-own-uncommitted-changes.md) | Let a render through on the scaffold's own uncommitted changes | Proposed | 2026-12-24 |
| [0077](0077-judge-pull-requests-from-the-default-branch-on-workflow-run.md) | Judge pull requests from the default branch on workflow_run | Accepted | 2026-12-24 |
| [0078](0078-check-crate-dependency-direction-with-a-test-over-cargo-metadata.md) | Check crate dependency direction with a test over cargo metadata | Accepted | 2026-12-24 |
| [0079](0079-scan-this-repositorys-rust-weekly-with-codeql.md) | Scan this repository's Rust weekly with CodeQL | Accepted | 2026-12-24 |
| [0080](0080-publish-releases-without-waiting-for-a-macos-runner.md) | Publish releases without waiting for a macOS runner | Accepted | 2026-12-25 |
| [0081](0081-keep-ci-tool-config-under-github-and-only-scaffold-files-under-scaffold.md) | Keep CI tool config under .github/ and only the scaffold's own files under .scaffold/ | Accepted | 2026-12-25 |
| [0084](0084-group-the-workflow-files-and-names-by-purpose.md) | Group the workflow files and names by purpose | Accepted | 2026-12-25 |
| [0082](0082-let-a-render-finish-an-interrupted-one.md) | Let a render finish an interrupted one | Accepted | 2026-12-26 |
| [0083](0083-split-the-oversized-modules-by-command-and-hold-a-module-to-1000-lines.md) | Split the oversized modules by command and hold a module to 1,000 production lines | Accepted | 2026-12-26 |
| [0085](0085-render-a-jobs-steps-as-a-local-action-after-presets-apply.md) | Render a job's steps as a local action after Presets apply | Accepted | 2026-12-26 |
| [0086](0086-retry-an-outage-once-and-offer-a-re-run-from-the-pull-request.md) | Retry an outage once and offer a re-run from the pull request | Accepted | 2026-12-26 |
| [0087](0087-install-aislop-from-a-committed-lockfile.md) | Install aislop from a committed lockfile, not the official action | Superseded | 2026-12-26 |
| [0088](0088-extend-a-rendered-action-with-presets-and-inputs-only.md) | Extend a rendered action with Presets and inputs only | Accepted | 2026-12-26 |
| [0089](0089-give-the-packages-own-repository-the-consumers-manifest-path-and-config-name.md) | Give the package's own repository the consumers' manifest path and config name | Accepted | 2026-12-26 |
| [0090](0090-install-ctxharness-with-mise-in-a-job-that-cannot-write.md) | Install ctxharness with mise from a locked config, in a job that cannot write | Superseded | 2026-12-27 |
| [0091](0091-install-aislop-with-mise-from-a-locked-config.md) | Install aislop with mise from a locked config | Superseded | 2026-12-27 |
| [0092](0092-hold-and-force-a-release-from-comments-on-the-release-pull-request.md) | Hold and force a release from comments on the release pull request | Accepted | 2026-12-27 |
| [0093](0093-install-the-ci-tools-from-one-mise-config.md) | Install the CI tools from one mise config | Accepted | 2026-12-27 |
| [0094](0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md) | Replace an unedited SECURITY.md that was seeded with a wrong text, on render | Accepted | 2026-12-28 |
| [0095](0095-build-the-documentation-site-with-astro-and-the-pages-builtin.md) | Build the documentation site with Astro and deploy it with the pages Builtin | Superseded | 2026-12-28 |
| [0096](0096-compare-and-turn-on-security-settings-with-the-persons-own-gh-sign-in.md) | Compare and turn on security settings with the person's own gh sign-in | Accepted | 2026-12-28 |
| [0097](0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md) | Offer the Astro documentation site as an opt-in Builtin | Accepted | 2026-12-28 |
| [0098](0098-approve-a-flagged-pull-request-from-a-code-owners-comment.md) | Approve a flagged pull request from a code owner's comment | Accepted | 2026-12-29 |
| [0099](0099-close-bot-failure-issues-by-sweeping-from-the-default-branch.md) | Close bot failure issues by sweeping from the default branch | Accepted | 2026-12-29 |
| [0100](0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md) | Require a reason for each local file in a repository that opts in | Proposed | 2026-12-29 |
| [0101](0101-report-the-tool-of-every-builtin-and-offer-the-preferred-one-first.md) | Report the tool of every Builtin and offer the preferred one first | Proposed | 2026-12-29 |
| [0102](0102-ask-for-a-reason-for-local-files-at-adoption-and-warn-where-the-option-is-unset.md) | Ask for a reason for local files at adoption, and warn where the option is unset | Proposed | 2026-12-30 |
| [0103](0103-run-the-nightly-mutant-set-in-twelve-shards-of-at-most-90-minutes.md) | Run the nightly mutant set in twelve shards of at most 90 minutes | Accepted | 2026-12-30 |
| [0104](0104-serve-several-projects-from-one-verifier-chosen-by-token-audience.md) | Serve several projects from one verifier, chosen by the token's audience | Proposed | 2027-01-01 |
| [0105](0105-check-unused-rust-dependencies-with-cargo-shear.md) | Check unused Rust dependencies with cargo-shear | Proposed | 2027-01-01 |
