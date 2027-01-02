# The `estate` GitHub Project

How to create and set up the `estate` Project under `pantheon-org`: one board for the census work of [#301](https://github.com/pantheon-org/pantheon-scaffold/issues/301). A Project is a GitHub table of issues. It lives in the organisation, not in a repository, so no file here creates it and no job checks it. This page is what you compare it with, and what you rebuild it from.

## Before you create it

The Project is recorded as **not doing** for now: `no-gh-project-for-the-census` in [not-doing.yaml](not-doing.yaml). Create it only when its `reopen_if` event has happened, that is, an open ticket of #301 is owned in a repository other than `pantheon-scaffold`, or when you have decided to reverse that record. In both cases update the entry first.

GitHub's screens change. The button names below were checked against GitHub's documentation and `gh` 2.89.0 on 02-01-2027, and **have not been clicked through on a real Project**. If a screen differs, follow the intent of the step and correct this page.

You need:

- Membership of `pantheon-org` with permission to create Projects. An owner of the organisation has it. If **New project** in step 2 is missing, ask an owner to create the Project or to allow members to.
- The [GitHub CLI](https://cli.github.com) (`gh`), signed in, in a terminal.
- The `project` permission on that sign-in.

## Create the Project

1. In a terminal, run `gh auth refresh -h github.com -s project`. It prints a one-time code and opens a browser page. Enter the code and approve.

2. Create the Project:

   ```bash
   gh project create --owner pantheon-org --title estate --format json --jq '.number, .url'
   ```

   It prints a number and an address. Keep the number: every later command uses it. Below it is written `N`.

3. Open the address in a browser.

4. Click **⋯** in the top right, then **Settings**.

5. Under **Visibility**, check that it says **Private**. Members of the organisation can then see it, and the public cannot. A person still sees an item only if they can see its repository.

To do step 2 in the browser instead: open `pantheon-org`, click **Projects**, click **New project**, choose **Table**, type `estate` as the name and click **Create project**.

If the command says your token is missing a scope, step 1 did not finish. Run it again.

## Fields

A field is a column. The census work needs these four. Two of them GitHub already has, so you create only two.

| Field | Type | Values | Where it comes from |
|---|---|---|---|
| `Repository` | built in | the repository of the issue | GitHub fills it. Do not create a field for it |
| Blocked by | built in | the issues that must close first | The issue's own dependency (**Relationships** on the issue, then **Mark as blocked by**). Do not create a field for it: a typed copy goes stale |
| `ecosystem` | single select | `rust`, `typescript` | You create it. The spelling is the `ecosystem` option of the package |
| `target` | text | the release that unblocks the item, for example `v0.14.0` | You create it. It makes a release that gates work, such as [#304](https://github.com/pantheon-org/pantheon-scaffold/issues/304), visible |

The repositories of the estate, and the `ecosystem` to give their items:

| Repository | `ecosystem` |
|---|---|
| `pantheon-org/pantheon-adr` | `rust` |
| `pantheon-org/pantheon-journal` | `rust` |
| `pantheon-org/pantheon-skill-auditor` | `rust` |
| `pantheon-org/pantheon-agentic-harness-dev-kit` | `rust` |
| `thoroc/git-mirror` | `rust` |
| `thoroc/all-lights-green` | `typescript` |

Items from `pantheon-org/pantheon-scaffold` are about the package: leave `ecosystem` empty unless the item is about one language.

Create the two fields, with `N` replaced by the number of your Project:

```bash
gh project field-create N --owner pantheon-org --name ecosystem --data-type SINGLE_SELECT --single-select-options rust,typescript
gh project field-create N --owner pantheon-org --name target --data-type TEXT
```

Check with `gh project field-list N --owner pantheon-org`: the list includes `Repository`, `Status`, `ecosystem` and `target`. To set a value, click the cell of an item in a table view.

## Views

A view is a saved tab. Create three. For each one, click **New view** to the right of the tabs, choose the layout, click the arrow beside the tab name to set the rest, then click **Save** when GitHub shows that the view has unsaved changes.

| View | Layout | Settings | What it is for |
|---|---|---|---|
| `By repository` | Table | **Group by**: `Repository`. **Fields**: show `ecosystem` and `target` | Everything, per repository |
| `By status` | Board | **Column by**: `Status` | What is open and what is done |
| `Unblocked` | Table | Filter: `is:open -is:blocked` | What can be started now. The one to open on a Monday |

Rename a tab by double-clicking its name.

`Status` is the Project's own column. Leave it to GitHub's built-in workflows (next section), which set it when an item is added or closed. Do not maintain it by hand: the issue's own status and the pinned Backlog issue already say what is in progress.

`is:blocked` is listed in GitHub's [announcement of issue dependencies](https://github.blog/changelog/2025-08-21-dependencies-on-issues/) but not in the page on filtering Projects, so check it once: pick two open items, mark one as blocked by the other, and reload `Unblocked`. The blocked one must disappear. Remove the dependency afterwards. If it stays, the filter is not supported in your view: delete `-is:blocked` and read the dependency on each issue.

## Add the items

What belongs: [#301](https://github.com/pantheon-org/pantheon-scaffold/issues/301), its sub-issues, and the tickets of that work owned in another repository. What does not: dependency pull requests, release notes, and anything #301 already answers.

1. In the Project, click **⋯**, then **Workflows**.

2. Click **Auto-add sub-issues to project**, click **Edit** if the switch is greyed out, turn it on and click **Save and turn on workflow**.

3. Check that **Item added to project** sets `Status` to `Todo` and **Item closed** sets `Status` to `Done`. Turn them on if they are off.

4. Add the parent issue. GitHub then adds its sub-issues, the ones it already has and the ones added later:

   ```bash
   gh project item-add N --owner pantheon-org --url https://github.com/pantheon-org/pantheon-scaffold/issues/301
   ```

5. Add each ticket that is not a sub-issue, one command each. This is the case for an issue in a `thoroc` repository:

   ```bash
   gh project item-add N --owner pantheon-org --url https://github.com/thoroc/git-mirror/issues/81
   ```

Do not use the **Auto-add to project** workflow (the one with a repository and a filter) for this. Each such workflow watches one repository, GitHub's Free plan allows only one of them, no filter means "sub-issue of #301", and it ignores issues that existed before it was turned on.

## Check it worked

```bash
gh project item-list N --owner pantheon-org --limit 100 --format json --jq '.items | length'
```

The number is at least one (#301) plus the number of sub-issues shown on #301, plus the tickets you added by hand. Then open an issue in a repository of the estate, make it a sub-issue of #301 (on #301, **Add sub-issue**), and reload the Project: it appears with no dragging. Close the test issue as not planned and remove it from the Project.

## When something is wrong

| What you see | Cause | What to do |
|---|---|---|
| `gh project` says the token lacks a scope | Step 1 of [Create the Project](#create-the-project) was skipped, or `GH_TOKEN` overrides your sign-in | Run the refresh; unset `GH_TOKEN` |
| `Could not resolve to a ProjectV2` | Wrong number or owner | `gh project list --owner pantheon-org` |
| Sub-issues are missing | The workflow is off, or it was never saved | Turn it on again; check the count above |
| A `thoroc` issue is missing | It cannot be a sub-issue of #301, so nothing adds it | Run `gh project item-add` for it |
| A view is suddenly empty or ungrouped | A field it names was renamed or deleted | Compare with [Fields](#fields) and set the view again |
| An item vanished after an issue was transferred to another repository | The move can drop it from the Project | Add the new address with `gh project item-add` |
| A `Repository` or `ecosystem` value looks wrong | Typed by hand | Correct the cell; `Repository` cannot be edited and follows the issue |

## End of life

When #301 closes, close the Project. Do not delete it.

```bash
gh project close N --owner pantheon-org
```

A closed Project leaves the list and keeps its items, fields and views; `gh project close N --owner pantheon-org --undo` reopens it. Closing it changes none of the issues, and the dependencies and sub-issue links stay on them. Deleting the Project removes the board, the two fields you created and their values for good.
