# Deploy the adoption verifier

This page puts one small program online: the adoption verifier, a Cloudflare Worker that receives the report of a consumer repository, checks that GitHub vouches for the repository that sent it, and posts the report as a comment on this repository's "Adoption reports" issue. It is the other half of [the reporter App guide](create-reporter-github-app.md) and the reason a consumer needs no secret ([ADR-0045](../adr/0045-verify-adoption-reports-with-github-oidc-in-a-worker.md)). You do it once, and it takes about thirty minutes. It costs nothing: the free Cloudflare plan allows far more requests than a weekly report per repository needs, and no payment card is asked for.

Terms, defined once:

- **Cloudflare Worker**: a program that Cloudflare runs on its network and reaches at a web address. This one is written in Rust and compiled to WebAssembly.
- **wrangler**: Cloudflare's command line tool. It uploads the Worker and stores its secrets.
- **Secret**: a value stored with the Worker that nobody can read back, only replace. The Worker has two: the App ID and the App's private key.
- **workers.dev subdomain**: the middle part of the Worker's address, `https://<worker>.<subdomain>.workers.dev`. It is chosen once per Cloudflare account.

## Where to start

You need, before step 1:

1. The reporter App from [the reporter App guide](create-reporter-github-app.md), steps 1 to 12: the App ID and the `.pem` file the App gave you. The `Adoption reports` issue already exists (#556) and its number is in the code. If you do not have the App ID and the key, stop and do that guide first.
2. A computer where you can run commands, with these installed. Each line shows how to check it; the success is a version number, and a "command not found" means install it.
   - Node.js 20 or newer: `node --version`. Install from `https://nodejs.org`.
   - Rust through rustup: `rustup --version`. Install from `https://rustup.rs`.
   - OpenSSL: `openssl version`. It is already there on macOS and most Linux; on Windows use Git Bash, which ships it.
   - Git: `git --version`.
3. An email address of your own for the Cloudflare account. Use one the organisation can still reach if you leave.

## Steps

1. Create the Cloudflare account. Open `https://dash.cloudflare.com/sign-up`, type the email address and a password, click **Sign up**, then click the link in the confirmation email. Success: the dashboard opens. If a screen offers a paid plan, choose **Free**; nothing here needs more.

2. Read the workers.dev subdomain. In the dashboard's left sidebar click **Workers & Pages**. Under **Account details** (scroll down), the row **Subdomain** shows it, for example `pantheon-ai-reporter.workers.dev`. A new account shows **No projects found** above it: that is expected before the first deploy. If no subdomain is shown, click the pencil beside **Subdomain** and choose one. The consumers' workflow sends reports to `https://pantheon-scaffold-adoption.pantheon-ai-reporter.workers.dev`, so the subdomain must be `pantheon-ai-reporter`. If it is anything else, stop and tell the session working on [#553](https://github.com/pantheon-org/pantheon-scaffold/issues/553), because the address in the `telemetry` Builtin must change to match.

3. Get the code. Open a terminal and type, one line at a time:

   ```bash
   git clone https://github.com/pantheon-org/pantheon-scaffold.git
   cd pantheon-scaffold/crates/scaffold-reporter-worker
   rustup target add wasm32-unknown-unknown
   ```

   Success: the last line prints that the target is installed or already installed.

4. Check the issue numbers. Open `crates/scaffold-reporter-verify/src/project.rs` and read each `issue:` line: it is the number of the open issue titled `Adoption reports` in the repository named above it, which you do not need to change. If such an issue was ever recreated, set the new number there, open a pull request and deploy again once it is merged.

5. Log wrangler in to your account. Type `npx wrangler login`. A browser tab opens; click **Allow**. Success: the terminal says it is logged in. If the browser does not open, copy the address the terminal prints into a browser signed in to the account of step 1.

6. Deploy. Type `npx wrangler deploy`. The first run installs the build tool and compiles the Worker, which takes a few minutes. Success: the last lines print `https://pantheon-scaffold-adoption.<subdomain>.workers.dev`. If it stops with an error about `worker-build` or `wasm-bindgen`, run `cargo install worker-build@0.9.0 --locked` and deploy again.

7. Convert the App's key. GitHub gives a key in the older PKCS#1 form; Cloudflare's crypto reads only PKCS#8. In the folder that holds the downloaded `.pem` file, type the following, replacing `downloaded.pem` with its real name:

   ```bash
   openssl pkcs8 -topk8 -nocrypt -in downloaded.pem -out key-pkcs8.pem
   ```

   Success: `key-pkcs8.pem` exists and its first line is `-----BEGIN PRIVATE KEY-----` (not `BEGIN RSA PRIVATE KEY`).

8. Store the two secrets. In the Worker's folder type the first line, and when it asks for the value paste the App ID and press Enter:

   ```bash
   npx wrangler secret put APP_ID
   npx wrangler secret put APP_KEY < /path/to/key-pkcs8.pem
   ```

   The names must be exactly `APP_ID` and `APP_KEY`: the Worker reads them. Success: each prints that the secret was uploaded. The value is never shown again, which is intended.

9. Remove the key files from the computer. Move `downloaded.pem` into your password manager or encrypted storage, then delete `key-pkcs8.pem` and the copy in your downloads folder. The Worker now holds the only working copy. A key that stays in a downloads folder is the weakest point of this design.

## Check that it worked

1. The Worker answers and refuses what it should. In a terminal, replacing `<subdomain>`:

   ```bash
   curl -i https://pantheon-scaffold-adoption.<subdomain>.workers.dev/
   curl -i -X POST https://pantheon-scaffold-adoption.<subdomain>.workers.dev/
   ```

   The first prints `405` and `"reason":"POST a report"`. The second prints `401` and a reason that asks for the job's OIDC token. Both prove the Worker runs and refuses a caller with no token.

2. The whole path. In a consumer repository that has `telemetry = true` rendered ([adopting.md](../adopting.md)), open **Actions**, pick **Adoption report**, click **Run workflow**. Success: the run is green, its summary shows the payload, and within a minute the `adoption-data` branch of this repository has a new file `<owner>__<name>/<date>.json` with `"verified": true`. The comment the Worker posted is deleted by the receiver, so the issue stays empty.

## If something goes wrong

| You see | The cause | What to do |
|---|---|---|
| The consumer job fails with "the job cannot request an OIDC token" | The workflow lacks `id-token: write` | Run `render` again so the job has the permission the Builtin renders |
| The Worker answers 401 with "the token's audience is not wanted" or "issuer" | The consumer is on an old workflow, or its audience is not in `crates/scaffold-reporter-verify/src/project.rs` as deployed | Re-render the consumer; check the `audience` lines in that file and deploy again |
| 403 "owner is not served" | The project takes reports from listed owners only, and this owner is not listed | Add the owner in `crates/scaffold-reporter-verify/src/project.rs`, merge it and deploy again |
| 403 "not public" | The repository is private or internal, and its report does not agree to name it | Nothing, unless the repository wants to be named: then its report says `"name_private_repository": true` |
| 429 | The repository already reported to this project today (UTC) | Nothing: the next day's report is accepted |
| 503 | The daily limit could not be checked | Run the job again. If it stays, check that `wrangler.toml` still has its `DAILY_GATE` lines and deploy again |
| 400 "repository" | The report names another repository than the one that sent it | The consumer's script was edited; re-render it |
| 502 | GitHub refused the Worker: the App is not installed on the project's repository, the `issue` in `project.rs` is not the number of its open `Adoption reports` issue, or `APP_ID` or `APP_KEY` is wrong | Check the install page of the App, step 4 above, and set the secrets again (steps 7 and 8). `npx wrangler tail` prints the Worker's log while you retry |
| Step 8 says it is not logged in | The login of step 5 lapsed | Run `npx wrangler login` again |
| The deploy says the name is taken | Another Worker in the account uses `pantheon-scaffold-adoption` | Delete or rename it in the dashboard, then deploy again |

## Adding a project

A project is another repository that wants reports about its own users. The Worker serves it beside the scaffold, with the same key ([ADR-0104](../adr/0104-serve-several-projects-from-one-verifier-chosen-by-token-audience.md)). Steps 1 and 2 are a change to the code, which anyone can propose. Steps 3 and 4 need an owner of `pantheon-org` and the Cloudflare account of step 1 above.

`pantheon-skill-auditor` is already in the code, so for that one start at step 3.

1. In the project's repository, open an issue titled exactly `Adoption reports` and note its number. The project also needs a workflow that reads the reports from that issue; [adoption.md](../adoption.md) describes the one this repository uses.

2. In `crates/scaffold-reporter-verify/src/project.rs`, copy the last `Project { ... }` block and change its four values:
   - `audience`: a name no other project uses, such as `pantheon-example-adoption`. The project's reporting job must ask for exactly this name.
   - `repository`: the project's `owner/name`.
   - `issue`: the number from step 1.
   - `reporters`: `Reporters::Owners(&["pantheon-org"])` to take reports from the owners you list, or `Reporters::Anyone` to take them from any repository.

   Add the project to the table in [adoption.md](../adoption.md#other-projects) and to the test `the_audience_selects_the_project_and_its_issue`, then open a pull request. Success: its checks are green and it is merged.

3. Install the reporter App on the project's repository. Open `https://github.com/organizations/pantheon-org/settings/installations`, find `pantheon-scaffold-reporter` and click **Configure**. Under **Repository access**, keep **Only select repositories**, open **Select repositories**, pick the project's repository and click **Save**. Success: the list shows `pantheon-scaffold` and the new repository. If the page is a 404, you are not an owner of the organisation: ask one.

4. Deploy the merged code. In a terminal, in your clone of this repository:

   ```bash
   git switch main
   git pull
   cd crates/scaffold-reporter-worker
   npx wrangler deploy
   ```

   Success: the last lines print the Worker's address, and the list of bindings has `DAILY_GATE`. The two secrets stay as they are. If it says you are not logged in, run `npx wrangler login` and deploy again.

To check it, start the project's reporting job by hand in a repository that opted in. Success: the job is green and the project's page lists that repository.

To remove a project, delete its block, merge and deploy. Its reports are then refused with a 401.

## Rotating the App key

Rotate once a year, when someone who held the key leaves, and at once if it may have leaked.

1. Generate a new key on the App's page ([the reporter App guide](create-reporter-github-app.md#rotating-revoking-and-the-end-of-life)).
2. Convert it as in step 7 and store it as in step 8 (`APP_KEY`).
3. Check as above, then delete the old key on the App's page and the new key's files as in step 9.

Consumers need no change: they hold no key.

## Removing the verifier

To stop collecting reports: opted-in consumers set `telemetry = false` and render, then in the Cloudflare dashboard open **Workers & Pages**, the Worker `pantheon-scaffold-adoption`, **Settings**, **Delete**. The App's secrets go with it. Reports that were already kept stay on the `adoption-data` branch. A consumer that still reports gets a failing job, not a leak.
