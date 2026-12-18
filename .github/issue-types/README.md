# Issue types

The issue types this account defines, kept as a file. GitHub has no importer for issue types and
issue fields: `types.json` is the declarative copy, and each one is applied by hand in the
account's settings, or with the script below.

An issue type says what kind of work an issue is. It is one value per issue, defined once for the
whole account, and it replaces the labels this repository used to carry for the same thing.

| Type | What it is for | The form that sets it |
|---|---|---|
| `Bug` | Something that should work does not | `bug_report.yml` |
| `Feature` | A missing capability, or a gap in what the package or the runner does | `enhancement.yml` |
| `Task` | A specific piece of work that is neither | none yet |
| `Spike` | A question that needs evidence before a decision | `spike.yml` |
| `Documentation` | A page that is wrong, stale or missing | `documentation.yml` |
| `Question` | How something works, when it is not a bug or a change | `question.yml` |
| `Dashboard` | A generated dashboard or tracking page, not work | none |

The forms under `.github/ISSUE_TEMPLATE/` set the type with their `type:` key. `Bug`, `Feature`
and `Task` exist in every account; `Spike`, `Documentation`, `Question` and `Dashboard` are this
account's own, so a repository in another account must define them or its forms will not set a
type. `Dashboard` has no form: it marks generated pages such as the published Backlog and
Renovate's Dependency Dashboard, which the backlog leaves out of its order and checks.

## The two fields are not in this file

`Priority` (`Urgent`, `High`, `Medium`, `Low`) and `Effort` (`High`, `Medium`, `Low`) are issue
fields, and GitHub creates them with the default set when issue fields are enabled. They are named
in `types.json` so a reader can compare, but nothing here creates them: a single-select field needs
a colour and an order for every option, and the UI is the safe place to get that wrong. The script
warns when one is missing.

## Apply it by hand

1. Open the account's settings: for an organisation, `https://github.com/organizations/<owner>/settings`;
   for a person, `https://github.com/settings`.
2. In the sidebar, under **Code, planning, and automation**, click **Planning**, then **Issue types**.
3. Click **Create new type**, and enter the `name`, `description` and `color` from `types.json`, one
   type at a time. `Task`, `Bug` and `Feature` already exist; edit them if they differ.
4. Open **Issue fields** in the same section, and check that `Priority` and `Effort` exist with the
   options listed above. They are created with the default set.
5. Open **Issues** in a repository of the account, and check that the new type appears in an issue's
   **Type** menu. A type with `isEnabled: false` does not appear.

If **Issue types** is not in the sidebar, the account cannot use them: they need an organisation on a
paid plan, or a personal account (which has had them since 11-11-2026). In that case a repository
keeps its kind in the issue body and in the title prefix.

## Apply it with the script

The script creates the types the account is missing, and never updates or deletes:

```bash
gh auth refresh -h github.com -s admin:org   # once, for an organisation owner
GH_TOKEN="$(gh auth token)" bash .github/scripts/apply-issue-types.sh --dry-run
GH_TOKEN="$(gh auth token)" bash .github/scripts/apply-issue-types.sh
```

It prints `created issue type <name>` for each one it makes, `would create` under `--dry-run`, and
one `::warning::` for each type that exists with another colour, description or enabled state. A user
account takes `--kind user --owner <login>`; the token then needs the account's own scope, which
`gh auth refresh` grants.

| Exit | Means |
|---|---|
| 0 | Every declared type exists; differences are warnings |
| 1 | A read or a create failed, and the error names the query |
| 2 | A usage or prerequisite problem: no owner, no `jq`, no `gh`, or a file with no `types` array |

A token that cannot administer the account fails the first read with
`Your token has not been granted the required scopes`; run the `gh auth refresh` line again and check
that the account, not a different one, is active (`gh auth status`).

## Consumers

The package's `issue-forms` builtin sets each form's type, and `sync-labels` no longer creates the
labels the types replace. A repository in another account applies this file's types to its own
account, or falls back to `Task` for `Spike`, `Documentation` and `Question`, which every account has.
