# ADR-0085: Render a job's steps as a local action after Presets apply

- **Status:** Accepted
- **Date:** 2026-12-26
- **Provenance:** The repository owner asked for local actions produced by the scaffold, used in this repository only for now, available to consumers who want them, and eventually published as external actions ([#909](https://github.com/pantheon-org/pantheon-scaffold/issues/909)). The design below was made in the change that added this file; the owner accepted it in the project chat on 26-12-2026.

## Context

A job's steps could only be rendered inline in its workflow. The owner wants them as composite actions that a repository can later extend and that can be published for other repositories to call. A composite action holds steps, not a job: it has no `needs`, `permissions`, timeout or secrets, and actionlint does not check its steps.

## Decision

`options.localActions` names Builtins whose job renders its steps as `.github/actions/<name>/action.yml`; it is empty by default, and only `agnix` can be named. The split happens when the workflow is rendered, after Presets have been applied, from the job's one list of steps. The job keeps everything up to its last checkout and calls the action. The Builtin's scripts are rendered into the action's folder, and what the job sets for the tool reaches the action through declared inputs. A workflow that runs on `pull_request_target`, `workflow_run` or `issue_comment` cannot use a local action.

## Alternatives considered

- **Hand-written actions**, as `.github/actions/mitts` is: the steps would have a second source, and a consumer could not turn them on.
- **Splitting inside each Builtin:** a Preset that amends a step would no longer find it.
- **Reusable workflows** (`workflow_call`): they rename the status check to `caller / job`, which breaks required checks.
- **Refusing every job that checks out a pull request while holding a write token**, as [#910](https://github.com/pantheon-org/pantheon-scaffold/issues/910) first asked: it refuses `agnix` itself, and on `pull_request` the workflow file already comes from the pull request, so an action there adds no exposure.

## Consequences

- A repository that opts in gets a shorter workflow and an action with inputs and an output that can be moved elsewhere.
- actionlint and shellcheck no longer see the moved `run` blocks ([#911](https://github.com/pantheon-org/pantheon-scaffold/issues/911)).
- The updaters and the changed-path policy do not yet know about rendered actions ([#912](https://github.com/pantheon-org/pantheon-scaffold/issues/912)).
- In the action, agnix is not left on `PATH` for later steps of the job: zizmor reports that write in a composite action.
- A Preset that replaces the whole job renders it inline, while the Builtin's scripts stay in the action's folder.

## Evidence

- [Local actions](../workflow-layer.md#local-actions)
- `pkl/Jobs.pkl`, `pkl/Workflows.pkl`, `pkl/Builtins/agnix/Builtin.pkl`
- `pkl/Builtins/agnix/tests/agnix-local-action.feature`
