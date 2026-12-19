# ADR-0053: Run Renovate in full mode and pin its Dependency Dashboard

- **Status:** Accepted
- **Date:** 2026-12-19
- **Provenance:** Decided by the owner in the change that adds this file, through the reviewed plan for #435 (three decisions answered on 18-12-2026), after #595 proved the mode override on this repository

## Context

The hosted Renovate app can run a repository in silent mode: it looks up updates but opens no pull request and no issue. A Mend job log for this repository showed `mode: silent` set in the app's environment config, and the app had created no Dependency Dashboard. #435 first asked for a workflow that runs the Renovate CLI on `github.token` to create the dashboard, but Renovate looks for its dashboard only among issues its own user created, so that run would create a second dashboard beside the app's. `mode` is a repository-scoped Renovate option, and #595 set `"mode": "full"` in this repository's config through a Preset: the next job resolved full mode from the repository and created the dashboard (#597), not pinned and with no label. Renovate cannot set a GitHub issue type.

## Decision

The renovate Builtin always renders `"mode": "full"`. `options.dependencyDashboard`, unset or `true`, renders `dependencyDashboard: { pinned: true, labels: ["dependencies"] }`, and `false` renders `dependencyDashboard: { enabled: false }`; `true` where the updater resolves to Dependabot, or with `renovate` left out, stops the render. As with `releaseAutomerge` (ADR-0034), `upgrade` writes `dependencyDashboard = false` into an existing config that leaves the option unset and renders Renovate, `render` and `upgrade` warn while it is unset for this release and the next, the warning is a refusal under `--strict`, and `check` enforces the rendered file. `backlog publish` gives an open Renovate dashboard the issue type `Dashboard` where the repository has that type, because Renovate cannot. No approval gate is rendered.

## Alternatives considered

- **A Renovate CLI workflow on `github.token`**, the design #435 first asked for: it would own a second dashboard as `github-actions[bot]` that the app never updates. Recorded in `docs/not-doing.yaml`.
- **A `renovateMode` option** to choose full or silent: no repository has asked to keep silent mode by option, and a Preset already amends the key. It stays the better choice if one does.
- **Full mode for this repository only**, through its Preset: consumers that the app runs in silent mode would get no dashboard and no updates, which leaves #435's goal unmet for them.
- **A notice without the upgrade pin, or an Upgrading entry alone**: weighed and not chosen; the owner chose the full ADR-0034 pattern so an upgrade never adds a dashboard on its own.
- **`dependencyDashboardApproval: true` in the config**: #435 needed it only to stop the CLI run from raising pull requests. Kept, it would hold every update pull request of every Renovate consumer until someone ticks a box.

## Consequences

A Renovate consumer whose app ran silent starts getting update pull requests after an upgrade, in the Monday window, even with its dashboard pinned off by `upgrade`; the notice and the Upgrading entry say so and give the Preset that keeps silent mode. The object form of `dependencyDashboard` needs Renovate 45 or later, which the hosted app runs; a self-hosted Renovate older than that rejects the file. GitHub allows three pinned issues, so a repository that already has three gets the dashboard unpinned. The type change is sent with the backlog job's token, which has `contents: read`; GitHub drops a type change from a token without push access, so `backlog publish` warns when the type did not take, and the post-merge run on this repository shows which case applies. The notice is removed in the release after next.

## Evidence

- #435, #595, #597
- [feature-toggles.md](../feature-toggles.md#the-dependency-updater), [adopting.md](../adopting.md#upgrading), [workflow-layer.md](../workflow-layer.md#the-backlog-issue-builtin)
- `pkl/Builtins/renovate/Builtin.pkl`, `pkl/Presence.pkl`, `crates/scaffold-core/src/dependency_dashboard.rs`, `crates/scaffold-core/src/upgrade.rs`, `crates/scaffold-core/src/backlog.rs`
- Tests: `crates/scaffold-package-tests/tests/updater.rs`, the `upgrade` and `dependency_dashboard` unit tests, the `backlog` publish tests, and the CLI render notice test in `crates/scaffold-cli/src/lib.rs`
