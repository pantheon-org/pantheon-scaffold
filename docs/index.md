# What pantheon-scaffold does

pantheon-scaffold keeps the GitHub workflows, git hooks and tool versions of your repositories in one place. You say what a repository needs in a short config file, and a command writes the files. When the scaffold improves, one command brings a repository up to date.

It has two parts:

- **The package**, written in [pkl](https://pkl-lang.org): a set of Builtins, each of which renders a workflow, a hook or a tool's configuration.
- **The runner**, the `pantheon-scaffold` command: it writes the files, checks that nobody changed them by hand, and moves a repository to a newer version.

## Start here

| You want to | Read |
|---|---|
| Put an existing repository under the scaffold | [Adopting pantheon-scaffold](adopting.md), then [`migrate`](migrate.md) |
| Start a new project | [`init`](init.md) |
| Install the command | [Installing the runner](runner-install.md) |

## Once a repository uses it

| You want to | Read |
|---|---|
| Move to a newer version | [`upgrade`](runner-upgrade.md) |
| See whether a config is valid | [`doctor`](doctor.md) |
| Fail a pull request that changes a rendered file by hand | [`check` in CI](check-in-ci.md) |
| Switch a feature on or off | [Feature toggles](feature-toggles.md) |
| Change what a file contains | [Presets](presets.md) |

## Look something up

- What each workflow and tool does: [the workflow layer](workflow-layer.md) and [the tooling layer](tooling-layer.md).
- Every command and flag: [the CLI reference](cli-reference.md).
- What the runner may delete, and when it refuses to run: [runner safety](runner-safety.md) and [the runner lifecycle](runner-lifecycle.md).

The code, the issues and the pages for maintainers are [on GitHub](https://github.com/pantheon-org/pantheon-scaffold).
