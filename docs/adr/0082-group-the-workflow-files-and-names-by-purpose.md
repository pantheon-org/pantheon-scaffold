# ADR-0082: Group the workflow files and names by purpose

- **Status:** Accepted
- **Date:** 2026-12-25
- **Provenance:** Decided in the change that adds this file. The owner chose the five groups and the colon style on a decision card in the project thread, and then chose on a second card to rename the files as well, reversing the `no-workflow-file-prefixes` entry of the not-doing record (2026-12-25, [#391](https://github.com/pantheon-org/pantheon-scaffold/issues/391)), which this change removes.

## Context

The package renders about forty workflows into one folder, and GitHub loads them only from the top level of `.github/workflows`, so subfolders are not an option. Their file names and `name:` values followed no convention, so neither the folder nor the Actions sidebar sorted by purpose ([#391](https://github.com/pantheon-org/pantheon-scaffold/issues/391), [#392](https://github.com/pantheon-org/pantheon-scaffold/issues/392)).

## Decision

Every workflow of the package belongs to one of five groups, `CI`, `PR`, `Release`, `Scan` and `Repo`. Its file name starts with the group (`ci-rust.yml`) and its `name:` starts with the same group and a colon (`CI: Rust`). `release.yml` keeps its name, and workflow keys and job names do not change.

## Alternatives considered

- Grouping only the names and leaving the files, as the removed not-doing entry said: the `analysis` and `testing` recipes already merge eight tool workflows into two files, so the gain on disk is a tidier folder for the price of a breaking move. The owner chose the move.
- Names in a slash style (`CI / Rust`). The owner chose the colon style.
- Renaming the workflow keys with the files. Keys are what configs and Presets write, so keeping them means no Preset needs an alias; this departs from the alias that [#391](https://github.com/pantheon-org/pantheon-scaffold/issues/391) proposed.

## Consequences

`pkl/WorkflowNames.pkl` is the one table of files and names, and a new workflow needs an entry there. The change is breaking for consumers: files move with `git mv` as [ADR-0074](0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md) declares, and the contract lists the former names so that the runner fails a `workflow_run` listener that still waits for one. The pull request that renames the agent gate's trigger gets no `Agent Policy` status, because the gate listens for the old name from the default branch: a repository that requires the status switches the requirement off to merge it. The owner was offered keeping that one name and chose to rename it. Code scanning keeps the old configuration of a renamed SARIF workflow until a person deletes it.

## Evidence

- [`pkl/WorkflowNames.pkl`](../../pkl/WorkflowNames.pkl)
- [`crates/scaffold-core/src/renamed_workflows.rs`](../../crates/scaffold-core/src/renamed_workflows.rs)
- [The Upgrading entry](../adopting.md#upgrading)
