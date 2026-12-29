# Set up a GitHub account for agents

Nothing here is switched on. The repository keeps Agent Policy
([not-doing](not-doing.md), [#1110](https://github.com/pantheon-org/pantheon-scaffold/issues/1110)). Follow this page only
if that decision is reopened.

A **machine account** is a second GitHub account that only software uses. Agents that act through it have their own name
and fewer rights than the owner, so the owner can review and approve their pull requests and they cannot approve their
own. GitHub's [terms](https://docs.github.com/en/site-policy/github-terms/github-terms-of-service) allow one free machine
account per person, set up by a person, not by a program.

These steps come from GitHub's and Claude's documentation. Nobody has run them for this repository, so treat the checks
at the end as required.

## Before you start

- You need to be an owner of the `pantheon-org` organisation, or an admin of every repository agents work in.
- You need an email address that no GitHub account uses, a password manager and an authenticator app on your phone.
- Know the effect: connecting the account to Claude changes who **all** your Claude cloud sessions act as, in every
  project and repository.

## Create the account

1. Open a private (incognito) browser window, so that you are not signed in to GitHub.
2. Go to <https://github.com/signup>.
3. Enter the new email address, a password and a username. The username is your choice, for example `thoroc-agent`.
4. Enter the code GitHub sends to that email address. You are then signed in as the new account.

## Turn on two-factor authentication

1. In the same window, click the profile picture in the upper-right corner, then **Settings**.
2. In the "Access" section of the sidebar, click **Password and authentication**.
3. In the "Two-factor authentication" section, click **Enable two-factor authentication**.
4. Scan the code with your authenticator app and enter the six digits it shows.
5. Save the recovery codes in your password manager. Without them and the app, the account is lost.

## Give it write access

Do this for every repository agents work in, signed in as **yourself**, in your normal browser window.

1. Open the repository's main page, then **Settings** on the repository's own toolbar.
2. In the "Access" section of the sidebar, click **Collaborators & teams**.
3. To the right of "Manage access", click **Add people**.
4. Type the machine account's username and click it in the list.
5. Under "Choose a role", select **Write**. Never **Maintain** or **Admin**.
6. Click the **Add … to …** button.
7. Accept the invitation in the private window, from the email GitHub sends the machine account.

Success is the account listed under "Manage access" with the role `Write`. If **Add people** is missing, you are not an
admin of that repository. Do not add the account to the `*` line of `CODEOWNERS`: its approvals must not count.

## Connect it to Claude

1. In the private window, still signed in to GitHub as the machine account, go to
   <https://claude.ai/connect-github> and sign in to **your own** Claude account.
2. Authorise the Claude GitHub App when GitHub asks. Check that the account it names is the machine account.

If the page says GitHub is already connected, it still holds your own account: disconnect it there first. If you cannot
find a way to, revoke the Claude app from your own GitHub account under **Settings**, **Applications**, then connect
again. The wording of these two screens has not been checked.

Agents that run on your computer (OpenCode, Claude Code in a terminal) do not use this connection. They use your local
`gh` sign-in until you give them a token of the machine account.

## Check that it worked

1. Start a new cloud session and ask it to open a pull request with a one-line change.
2. The pull request's author must be the machine account. If it shows your name, the session still uses your connection.
3. Open the pull request as yourself. **Files changed**, **Review changes** must offer **Approve**.
4. Ask the session to run `gh api repos/OWNER/REPO --jq '.permissions.admin or .permissions.maintain'`. It must print `false`.

Then test the review rule itself on a throwaway repository, as listed under "Not verified" in the
[findings](https://github.com/pantheon-org/pantheon-scaffold/issues/1110#issuecomment-8192134555).

## When you stop using it

Connect your own account again at <https://claude.ai/connect-github>, then remove the machine account under
"Manage access" (the **Remove** button) in every repository. Removing access stops its pushes; pull requests it already
opened stay.
