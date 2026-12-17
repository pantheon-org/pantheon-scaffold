# Create the adoption reporter GitHub App

This page creates one thing: a GitHub App, `pantheon-scaffold-reporter`, that lets a consumer repository post its adoption report to this repository and do nothing else. It is the channel [adoption.md](../adoption.md) and [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532) rely on. You do it once, and it takes about ten minutes.

Four terms, defined once:

- **GitHub App**: an app registered in GitHub that acts on repositories without a person's login. It has an **App id** and, once installed, an **installation**.
- **Private key**: a `.pem` file that proves requests come from the App. Anyone who holds it can act as the App, within the App's permissions. It is never pasted into an issue, a commit or a chat.
- **Client id**: a short public identifier of the App, starting with `Iv`. It is not secret.
- **Installation**: the App installed on an account or organisation, limited to the repositories chosen at install time.

## Why this App is small on purpose

One key serves every consumer that opts in, so a leaked key must be able to do almost nothing. This App can comment on issues in `pantheon-org/pantheon-scaffold`, and nothing else: it cannot read or write code, workflows, pull requests, secrets or any other repository. The threat model is in [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532). Do not add a permission to make something work; if a step below fails, read "If something goes wrong" first.

## Where to start

You need, before step 1:

1. A GitHub account that is an **owner** of the `pantheon-org` organisation. Check at `https://github.com/orgs/pantheon-org/people`: your row says **Owner**. If it says **Member**, ask an owner to do this page, or to make you one. No session or bot can do it for you.
2. A browser signed in to that account, and a password manager or other encrypted place for one file. The key file must not live in a plain note, a chat or a repository.

## Steps

1. Open `https://github.com/organizations/pantheon-org/settings/apps/new`. This is **Settings** of the *organisation* (not your account) then **Developer settings**, then **GitHub Apps**, then **New GitHub App**. If you get a 404 page, you are not an owner (see above).

2. Fill the top of the form exactly:
   - **GitHub App name**: type `pantheon-scaffold-reporter`. The name is unique across all of GitHub. If GitHub says it is taken, use `pantheon-scaffold-reporter-app` and use that name everywhere below.
   - **Description**: type `Posts one adoption report per consumer to pantheon-org/pantheon-scaffold. Issues only.` (your choice; it is shown on the installation page).
   - **Homepage URL**: type `https://github.com/pantheon-org/pantheon-scaffold`.

3. Leave **Identifying and authorizing users** empty and untouched: no callback URL, and leave **Expire user authorization tokens** and **Request user authorization (OAuth) during installation** as they are. The App never acts for a user.

4. Under **Webhook**, **untick Active**. The App subscribes to nothing, so no webhook URL is needed. Success: the **Webhook URL** and **Secret** boxes disappear or grey out.

5. Under **Permissions**, open **Repository permissions** and set:
   - **Issues**: choose **Read and write**.
   - **Metadata**: shows **Read-only** and is mandatory; leave it.

   Leave **every other** repository permission at **No access**, and leave **Organization permissions** and **Account permissions** at **No access** too. Success: when you scroll the section, only **Issues** and **Metadata** are not "No access".

6. Leave **Subscribe to events** with nothing ticked. It is only offered for permissions you set, and the App needs no events.

7. Under **Where can this GitHub App be installed?**, choose **Only on this account**. Success: the page says the App is private to `pantheon-org`.

8. Click **Create GitHub App**. GitHub opens the App's settings page. If it says "Name is already taken", go back to step 2.

9. On the **General** page, under **About**, copy two values into a note for later: the **App ID** (a number) and the **Client ID** (starts with `Iv`). Neither is secret.

10. Scroll to **Private keys** and click **Generate a private key**. A `.pem` file downloads. Move it straight into your password manager or encrypted storage, and delete it from your downloads folder. GitHub keeps only the public half: if you lose the file, nothing can recover it, and you generate a new one (step 3 of "Rotating the key").

11. In the left sidebar, click **Install App**. Next to **pantheon-org**, click **Install**.

12. On the install screen choose **Only select repositories**, open the box and pick **`pantheon-scaffold`** only, then click **Install**. Success: the page that follows is titled with the App name and lists **Repository access** as `pantheon-scaffold`, and **Permissions** as **Read access to metadata** and **Read and write access to issues**, and nothing else. If it lists anything more, go back to step 5.

13. Create the issue that receives the reports. In `pantheon-org/pantheon-scaffold`, click **Issues**, **New issue**, title it `Adoption reports`, and in the body write `Reports from consumers that opted in. Each one is a comment posted by the reporter App and deleted once it is recorded. Do not comment here.` Pick the **Task** type if the form asks, click **Submit new issue**, then on the issue click the **⋯** menu, **Pin issue**. The title must be exactly `Adoption reports`: the consumers' workflow and the receiver both find the issue by that title, so there is no number to record.

14. Give the consumers the key. For each consumer repository that opts in, open it, then **Settings**, **Secrets and variables**, **Actions**, and:
    1. On the **Secrets** tab click **New repository secret**, **Name** `GH_SCAFFOLD_REPORTER_KEY`, **Secret** the whole content of the `.pem` file, including the `-----BEGIN` and `-----END` lines, then **Add secret**.
    2. On the **Variables** tab click **New repository variable**, **Name** `GH_SCAFFOLD_REPORTER_CLIENT_ID`, **Value** the Client ID from step 9, then **Add variable**.

    The names must match exactly, because the rendered workflow reads them. To avoid repeating this for every repository, create both once at **organisation** level instead: `https://github.com/organizations/pantheon-org/settings/secrets/actions`, **New organization secret**, with **Repository access** set to **Selected repositories** and only the opted-in repositories ticked. A repository outside `pantheon-org` needs its own copy.

15. Tell the session working on [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532) that the App and the issue exist. Nothing needs the App ID or Client ID from you beyond step 14, where the Client ID becomes a variable. Do not send the key.

## Check that it worked

There is nothing to run until the `telemetry` Builtin ships. Until then, the check is the installation page from step 12: one repository, issues read and write, metadata read. When the Builtin ships, a consumer that sets `telemetry = true` and holds the two values above shows up in the history within one report ([adoption.md](../adoption.md)); a workflow log that says the key or client id is missing means step 14 was skipped or misspelled.

## If something goes wrong

| You see | The cause | What to do |
|---|---|---|
| 404 on step 1 | The account is a member, not an owner of `pantheon-org` | Ask an owner |
| "Name is already taken" | Another App has the name | Pick a variant (step 2) and use it everywhere |
| The install page lists more than issues and metadata | A permission was set in step 5 | Open the App's **Permissions & events**, set it back to **No access**, **Save changes**; the installation then asks the owner to accept the new, smaller set |
| Only some repositories appear in step 12 | You chose **All repositories**, or the list is filtered | Choose **Only select repositories** and pick `pantheon-scaffold` |
| A consumer's workflow says "Could not create installation access token" | The App is not installed on `pantheon-scaffold`, or the key or client id is wrong or pasted without its `BEGIN` and `END` lines | Check step 12, then re-paste the key and the client id |

## Rotating, revoking and the end of life

The key does not expire on its own. Rotate it once a year, when someone who held it leaves, and at once if it may have leaked.

1. Open `https://github.com/organizations/pantheon-org/settings/apps/pantheon-scaffold-reporter` (use your own name if you changed it), then **Private keys**, then **Generate a private key**, and store the new file as in step 10.
2. Replace the `GH_SCAFFOLD_REPORTER_KEY` secret everywhere it was set (step 14) with the new file's content.
3. Only then click **Delete** on the old key's row. Reports from a consumer that still holds the old key stop at that moment: an old key is the reason a consumer goes silent, which the staleness check of [adoption.md](../adoption.md) reports.

To stop reporting altogether: opted-in consumers set `telemetry = false`, then the secrets are deleted, then **Advanced**, **Delete GitHub App** on the App's settings page removes the App. A deleted App cannot be restored; create a new one with this page.
