# Repository rulesets

GitHub rulesets for this repository, kept as files you can import. GitHub does not read this folder: each one is imported by hand in the
repository's settings and later updated with [one task](#update-an-applied-ruleset), and nothing applies them automatically. One task changes a live ruleset for the length of a merge:
[merge a pull request stuck on Agent Policy](#merge-a-pull-request-stuck-on-agent-policy).

Drift is checked: `.github/workflows/repo-rulesets.yml` (rendered because this repository sets `options.rulesets = true`) runs on every push
to `main`, every Monday and by hand. It compares each file below with the live ruleset of the same name, by target, enforcement, rule
types and required status check contexts, and posts one `::warning::` and one summary row for each difference. It never fails a run, because
a ruleset is a repository setting that only an owner can change. The live comparison needs the `RULESET_READ_TOKEN` secret (a fine-grained
token with Administration: read); without it, the workflow validates the files and says that the comparison was skipped.

| File | What it protects | Why |
|---|---|---|
| `protect-main.json` | `main`: changes only through a pull request whose required checks pass, with the branch up to date; no force push, no deletion, squash merges only | Nothing reaches `main` without the gates, and a merged commit is one `main` has actually tested |
| `protect-all-tags.json` | Every tag: only the release App can create, move or delete one | Every tag is a release made from a merged release pull request (see [release-process.md](../../docs/release-process.md)) |
| `protect-adoption-data.json` | The `adoption-data` branch: no deletion, no force push | It holds the only copy of the adoption history ([adoption.md](../../docs/adoption.md)); the receiver may still add commits and create the branch |

`crates/scaffold-package-tests/tests/rulesets.rs` keeps every file parseable and keeps the required checks in step with the job names in
`.github/workflows/`: renaming a job without renaming its entry here fails that test, which is cheaper than a pull request that waits for a check
that never reports.

## Protect main

The ruleset targets the default branch, `main`, with no bypass. While it is active:

- Nobody can push to `main` directly. Every change comes through a pull request.
- A pull request merges only when the checks below pass on its latest commit, with the branch up to date with `main`.
- No approval is needed (the repository has one person with write access), but every review comment must be resolved.
- Every pull request names the issue it serves (`Pull Request Issue`, [pull-requests.md](../../.agents/rules/pull-requests.md)): its
  description ends with `Closes #N` or `Refs #N`. An app's pull request (Dependabot, release-please, the release App) and one carrying the
  `no-issue-needed` label are exempt. The label is not in `.github/labels.txt`, which is `pantheon-adr`'s file, so create it once under
  **Issues** → **Labels** → **New label** before the first change that needs it.
- Only squash merges are allowed, as [commits.md](../../.agents/rules/commits.md) says.
- Nobody can force-push to `main` or delete it.

| Required check | Workflow | Job |
|---|---|---|
| `Agent Policy` | `.github/workflows/pr-agent-policy.yml` | a commit status `agent-policy` posts on the head |
| `Build site` | `.github/workflows/repo-pages.yml` | `build` |
| `Build, test, lint` | `.github/workflows/ci-testing.yml` | `build-test` |
| `Cargo Deny` | `.github/workflows/scan-cargo-deny.yml` | `cargo-deny` |
| `Conflict Markers` | `.github/workflows/ci-conflict-markers.yml` | `conflict-markers` |
| `Contract schema drift` | `.github/workflows/ci-contract-schema.yml` | `contract-schema` |
| `Conventional Commit Title` | `.github/workflows/pr-conventional-commits.yml` | `title` |
| `Inline Scripts` | `.github/workflows/ci-testing.yml` | `inline-scripts` |
| `Loosened gates` | `.github/workflows/ci.yml` | `loosened-gates` |
| `Plumber Score` | `.github/workflows/scan-analysis.yml` | `plumber` |
| `Pull Request Issue` | `.github/workflows/pr-issue.yml` | `pr-issue` |
| `Release hold` | `.github/workflows/release-hold.yml` | `release-hold` |
| `Scaffold check` | `.github/workflows/ci-testing.yml` | `check` |
| `Shell tests` | `.github/workflows/ci-shell-tests.yml` | `shell-tests` |
| `agnix` | `.github/workflows/scan-analysis.yml` | `agnix` |
| `aislop quality gate` | `.github/workflows/scan-analysis.yml` | `quality-gate` |
| `zizmor` | `.github/workflows/scan-analysis.yml` | `zizmor` |

Every one of those workflows runs on every pull request, with no `paths` filter, so a required check never waits for a run that will not happen. A required check may skip its **job** with a job-level `if:` (the package gates the changed-path-independent required workflows that way, through the `changes` classifier job); a workflow skipped by `on.pull_request.paths` creates no check run and blocks the pull request forever. Do not path-filter a workflow that produces a required context. The package test `crates/scaffold-package-tests/tests/workflow_path_policy.rs` enforces that for the rendered workflows; `.github/scripts/check-rulesets.sh` and `doctor` warn about any required context in these files whose workflow is path-filtered and name the `options.alwaysRun { "<workflow>" }` line that keeps it unfiltered ([workflow-layer.md](../../docs/workflow-layer.md#changed-path-policy)). They also warn about a required context that no job of any workflow produces, for example after a Preset removed or renamed the job: remove the context from the file, or restore the job.

**Require branches to be up to date** (`strict_required_status_checks_policy`) is what makes `pr-auto-rebase.yml` necessary: every push to
`main` marks open pull requests behind, and the workflow rebases them under the App token. That token asks for `contents`, `pull-requests` and
`workflows` write, because GitHub refuses to update a branch whose diff changes a workflow file without the `workflows` permission.

### Checks that are not required, and why

- The `ci` workflow stays triggered on every pull request and gates its expensive jobs (`Checks`, `Baseline render`, `Mutation tests`,
  `Features (Rust) …`, `Rust binary …` and the other non-required jobs) at the job level on the changed-path classifier, so a documentation-only
  pull request skips them and no required check is lost. They are not in the ruleset so that a skipped job never has to be a required context;
  `Build, test, lint` runs the same format, clippy, build and test steps, and `Cargo Deny` covers the dependency gate.
- `PR Agent` is an advisory review, skipped cleanly when no provider key is set; it must not decide whether a pull request merges.
- `Rust binary darwin-arm64` and `Features (Rust) darwin-arm64` run, but are not required: macOS arm64 runners queue for minutes, and the
  darwin feature suite runs on `main` only (see `.github/workflows/ci.yml`).
- `commit-types`, `audit-skill`, `dist-check` and `sync-labels` are path-filtered and do not run on every pull request; none of them is meant to be required. A repository that wants one of them required sets `options.alwaysRun { "<workflow>" }` and re-renders to remove the filter first.

### Before you import either ruleset

You need **admin** access to the repository (or the **Admin** role on it): a write-only collaborator can open the settings page but cannot
save a ruleset. You also need a **local clone** of this repository, because the import dialog reads the file from your computer. The API
steps need the `gh` CLI installed and signed in as that account; check with `gh auth status`.

### Import it

1. Open `https://github.com/pantheon-org/pantheon-scaffold` in a browser.
2. Click **Settings** in the repository's own toolbar, under the repository name (not your account settings).
3. In the left sidebar, under "Code, planning, and automation", open **Rules**, then click **Rulesets**.
4. Open the **New ruleset** dropdown and click **Import a ruleset**.
5. In the file picker, open your local clone of this repository and choose `.github/rulesets/protect-main.json` (the path is relative to
   the repository root).
6. Check the form GitHub shows:
   - **Ruleset name** is "Protect main" and **Enforcement status** is **Active**.
   - **Target branches** lists **Default**.
   - **Bypass list** is empty.
   - **Branch rules** has **Restrict deletions**, **Require a pull request before merging** (required approvals 0,
     **Require conversation resolution before merging** ticked), **Require status checks to pass** (**Require branches to be up to date before
     merging** ticked, with the checks above listed) and **Block force pushes** ticked.
7. Click **Create**. Success is the **Rulesets** page listing "Protect main" as **Active**. An import creates a ruleset; it does not
   update one that is already applied. To change an applied ruleset, see [Update an applied ruleset](#update-an-applied-ruleset).

### Update an applied ruleset

An import is create-only: GitHub does not replace a ruleset that already has the same name, so importing a changed file fails or
creates a second ruleset. To apply a change to one that is already active:

- **Edit it in the UI** (recommended for a small change such as a new required check). Open **Rulesets**, open **Protect main**,
  edit the **Require status checks to pass** rule, add or remove the check and **Save changes**. Protection stays on, and fields
  the JSON file does not model are left as the applied ruleset has them.

- **Update every applied ruleset with one task.** From the repository root, on an up-to-date `main`, with `gh` signed in as an account
  that has the admin access above:

  ```bash
  mise run rulesets:update              # shows what would change, and writes nothing
  mise run rulesets:update -- --apply   # writes it
  ```

  The first command prints a diff for each ruleset that differs from its file, or `already matches`. Success for the second is `updated`
  under each diff; if it says the update was refused, that ruleset is unchanged and the message above it from `gh` says why. The task keeps
  what a file does not say: the live bypass actors when the file names none, so **Protect all tags** keeps the release App, and the rule
  parameters the file does not carry. It does not create a ruleset: for a file with no live ruleset of the same name it fails and names the
  file to import.

- **Delete and import it again** (the fallback). On the **Rulesets** page, click the menu beside "Protect main" and click **Delete
  ruleset**, confirm, then import the file again as in [Import it](#import-it). Protection is off between the two steps, so do it when no
  pull request is open.

### Check it worked

1. Open **Settings**, then **Rules**, then **Rulesets** on the repository. "Protect main" is listed as **Active** beside "Protect all tags".
2. A push straight to `main` is refused, with a message naming the ruleset.
3. The next pull request shows those checks as required, and merges once they pass.
4. Run `gh api repos/pantheon-org/pantheon-scaffold/rulesets` and see the applied ruleset.

### Undo it

On the **Rulesets** page, open "Protect main", then either set **Enforcement status** to **Disabled** and **Save changes**, or use the menu
beside its name and **Delete ruleset**. If a gate is stuck and you need to merge now, add yourself under **Bypass list** for the duration,
then remove yourself.

## Merge a pull request stuck on Agent Policy

Use this only when a pull request cannot get a green `Agent Policy` status, for example one that renames the workflow the gate on `main`
listens for, so the status never arrives. When the gate failed because of what the diff touches, approve it instead with
`mise run pr:approve <number>`. It prints what is flagged and asks before it adds the label; `mise run pr:approve <number> --apply` adds it
without asking, so read the diff first: it approves the newest commit, not the one you last looked at. It is for a person: an agent never
runs it.

You need admin access to the repository, `gh` signed in as that account (`gh auth status`), `jq`, `mise`, and a clone of this repository on
an up-to-date `main`.

1. In a terminal, at the root of the clone, run this with the pull request's number in place of `<number>`:

   ```bash
   mise run pr:merge-without-agent-policy <number>
   ```

2. Read the line naming the pull request, its commit and the state of the check. At `Lift Agent Policy, squash-merge #<number> and put the
   check back? [y/N]`, type `y` and press Enter. Any other answer changes nothing.

Success is `Merged #<number>.` followed by `Agent Policy is required again on "Protect main".` Every other required check stays required
throughout. While the task runs, which is usually seconds, a pull request could be merged without `Agent Policy`.

It refuses before changing anything, and says why:

| It says | Do this |
|---|---|
| `is not open`, `is a draft` or `targets <branch>` | Nothing to lift: reopen it, mark it ready, or merge it the normal way |
| `is behind main` | Update the branch, wait for its checks, run the task again |
| `not green: <check>` | Fix that check, or wait for it to finish |
| `Agent Policy is already green` | Merge it the normal way |
| `Auto-merge is on for #<n>` | Turn auto-merge off on that pull request, run the task, then turn it on again |
| `does not require Agent Policy now` | An earlier run was cut off: run `mise run rulesets:update -- --apply`, then run the task again |

After the lift, `was not merged` means GitHub refused the merge (the message above it says why, for example an unresolved review thread);
the check is put back. `Agent Policy is STILL NOT REQUIRED` means putting it back failed: run `mise run rulesets:update -- --apply` on an
up-to-date `main`, or add the check by hand under **Settings** → **Rules** → **Rulesets** → "Protect main" → **Require status checks to
pass**. The same applies if the computer lost power or the process was killed with `kill -9` while the task ran, which no script can catch:
run `mise run rulesets:update` afterwards and check that it says `already matches`.

## Protect all tags

The ruleset targets all tags and restricts creating, updating and deleting them. While it is active, nobody can create, move or delete a tag
(you, a workflow, or a GitHub release that would make a new tag) except the release App, which is its one bypass actor. `release-please.yml`
tags each release with the App's token.

The file has no bypass actor: an App's actor id belongs to whoever created the App, so it is added by hand after the import (step 7 below).
The App is the organisation's `pantheon-ai-bot` (or the App named by `options.appName` in `.scaffold.pkl`).

### Import it

1. Open `https://github.com/pantheon-org/pantheon-scaffold` in a browser.
2. Click **Settings** in the repository's own toolbar, under the repository name.
3. In the left sidebar, under "Code, planning, and automation", open **Rules**, then click **Rulesets**.
4. Open the **New ruleset** dropdown and click **Import a ruleset**.
5. In the file picker, open your local clone of this repository and choose `.github/rulesets/protect-all-tags.json`.
6. Check the form GitHub shows:
   - **Ruleset name** is "Protect all tags" and **Enforcement status** is **Active**.
   - **Target tags** lists **All tags**.
   - **Tag protections** has **Restrict creations**, **Restrict updates** and **Restrict deletions** ticked.
   - **Bypass list** is empty.
7. Under **Bypass list**, click **Add bypass**, choose the release App, click **Add selected**, and leave it set to **Always allow**.
8. Click **Create**. Success is the **Rulesets** page listing "Protect all tags" as **Active** with the App as its only bypass. An import
   does not update an applied ruleset; to change one, see [Update an applied ruleset](#update-an-applied-ruleset) and keep the App bypass.

### Check it worked

1. Open **Settings**, then **Rules**, then **Rulesets** on the repository. "Protect all tags" is listed as **Active**, with the release App as its only bypass.
2. A tag you push yourself is refused, with a message naming the ruleset.
3. The next release creates its tag and draft release as before.

### If a release goes wrong

A wrong tag can be moved or deleted only by a bypass actor, and you are not one. To fix it, open **Settings** → **Rules** → **Rulesets**
→ "Protect all tags", then:

1. Add yourself under **Bypass list**, and click **Save changes**.
2. Delete the tag (`git push origin --delete refs/tags/vX.Y.Z`) or move it (`git tag --force vX.Y.Z <commit>`, then
   `git push --force origin refs/tags/vX.Y.Z`), with `vX.Y.Z` replaced by the real tag and `<commit>` by the commit it should point at.
   Run these from your clone, with `git` signed in to an account that can push.
3. If its GitHub release was made, delete it: `gh release delete vX.Y.Z`, run with `gh` signed in as the same account.
4. Remove yourself from the **Bypass list** and click **Save changes**.

A release that stopped half-way (a tag without its GitHub release) needs none of this: open **Actions**, click **release** in the left
sidebar, click **Run workflow**, and it finishes it.

### Undo it

On the **Rulesets** page, open "Protect all tags", then either set **Enforcement status** to **Disabled** and **Save changes**, or use the menu
beside its name and **Delete ruleset**.

## Protect adoption data

The ruleset targets the branch `adoption-data`, where `repo-adoption-receiver.yml` keeps one JSON file per consumer per day. It forbids deleting the
branch and force-pushing to it, and nothing else: the receiver still creates the branch when it does not exist and adds commits to it with the
workflow token, because both are fast-forward pushes. The branch was deleted once by hand (20 December 2026), and the receiver started again from
nothing, so the earlier history was lost.

### Import it

1. Open `https://github.com/pantheon-org/pantheon-scaffold` in a browser. You need the admin access and the local clone described under
   [Before you import either ruleset](#before-you-import-either-ruleset).
2. Click **Settings** in the repository's own toolbar, under the repository name.
3. In the left sidebar, under "Code, planning, and automation", open **Rules**, then click **Rulesets**.
4. Open the **New ruleset** dropdown and click **Import a ruleset**.
5. In the file picker, choose `.github/rulesets/protect-adoption-data.json` from your local clone.
6. Check the form GitHub shows:
   - **Ruleset name** is "Protect adoption data" and **Enforcement status** is **Active**.
   - **Target branches** lists `refs/heads/adoption-data`.
   - **Bypass list** is empty.
   - **Branch rules** has **Restrict deletions** and **Block force pushes** ticked and nothing else.
7. Click **Create**. Success is the **Rulesets** page listing "Protect adoption data" as **Active**.

If the branch does not exist yet, the ruleset is still created; it applies once the receiver creates the branch.

### Check it worked

1. Open **Settings**, then **Rules**, then **Rulesets**: "Protect adoption data" is listed as **Active**.
2. On the repository's **Branches** page, the delete icon beside `adoption-data` is greyed out or refused with a message naming the ruleset.
3. The next adoption report is still kept: the **Adoption receiver** run is green and a new commit appears on the branch. If the run is red with a message that the push was rejected, the ruleset is blocking the receiver: disable it and tell the maintainers.

### Undo it

On the **Rulesets** page, open "Protect adoption data", then either set **Enforcement status** to **Disabled** and **Save changes**, or use the menu beside its name and **Delete ruleset**.

## What this repository needs

The rulesets are only half of the settings; these are the rest:

- **The App** installed on this repository with `contents`, `pull-requests` and `workflows` write. The workflows that mint its token are
  `release-please.yml`, `pr-auto-rebase.yml`, `release-automerge.yml`, `release-bump.yml` and the consumer `repo-upgrade-scaffold.yml`; the
  permission is declared per step, so a step asks only for what it uses. [adopting.md](../../docs/adopting.md#tokens-and-secrets) lists the
  options (`appName`, `appClientId`, `appClientIdSecret`, `appPrivateKeySecret`, `appCredentials`) and the secrets they name.
- **The App as the one bypass** of the tag ruleset, added after the import as above; without it the next release cannot create its tag.
- **The key secret** available to the workflows that mint the token (`GH_APP_PRIVATE_KEY` by default), and the App installed on the
  repository. A repository that cannot read the organisation secret sets `appCredentials = "optional"` so its runs stay green until the
  secrets exist.
- **The `update-pins` Environment** with the App's key, so the pin update workflow's write token is minted only from `main`. See
  [workflow-layer.md](../../docs/workflow-layer.md).
- **The checks above** as job names in the workflows. A job that is renamed must be renamed in `protect-main.json` too; the test fails
  until it is.
- **The `RULESET_READ_TOKEN` secret** (a fine-grained token with Administration: read) for `.github/workflows/repo-rulesets.yml`. Without it
  the check still validates the files and warns once that the live comparison was skipped. [adopting.md](../../docs/adopting.md#reading-the-live-rulesets)
  walks through creating the token and storing it.
