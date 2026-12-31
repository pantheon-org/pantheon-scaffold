# This repository's own documentation site

Written for a maintainer who wants to see, change or fix the documentation site of `pantheon-scaffold` itself. To give another repository a site, read [site.md](site.md); this page only says what is different here. This page is not on the site.

The site is built by the `astro-site` Builtin from Markdown in `docs/`, as a consumer's is ([ADR-0097](adr/0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md)). `options.astroSite` in `.scaffold.pkl` holds the title, the published pages and the menu. Every push to `main` publishes it at <https://pantheon-org.github.io/pantheon-scaffold/>.

## Build it and look at it

You need a clone of this repository with [mise](https://mise.jdx.dev) installed and `mise install --locked` run once. The clone needs an `origin` remote on github.com, because the links to files that are not on the site use its name. Run the commands from the repository's root.

1. Install the site's packages, about 300 npm packages in `site/node_modules/`, which git ignores:

   ```sh
   mise run site:install
   ```

   Success is a line that ends with `packages installed`. Do this again when `site/package-lock.json` changes.

2. Build the site. The first time, this also compiles the runner, which takes a few minutes:

   ```sh
   mise run site:build
   ```

   Success is exit 0, a line that starts with `prepared 15 pages`, and `All internal links are valid`. The site is in `site/dist/`, which git ignores too.

3. Serve what you built:

   ```sh
   mise run site:preview
   ```

   Open <http://localhost:4321/pantheon-scaffold/> in a browser. If port 4321 is in use, the command prints another address. The preview shows the last build, so run step 2 again after a change.

4. Stop the preview: press Ctrl+C in its terminal.

## Add, move or remove a page

1. In `.scaffold.pkl`, change the lists in `sections` of `astroSite`. A page that is in no section is not published, and a link to it opens the file on GitHub.
2. Change the same list in `crates/scaffold-package-tests/tests/own_site.rs`, which fails when the two differ.
3. Render, and refresh the frozen baseline, as [rendered-files.md](../.agents/rules/rendered-files.md) says.
4. Build the site and commit the source, the rendered files and the baseline together.

The site is for people who adopt the scaffold. ADRs, dated design records, evaluations and pages for maintainers stay on GitHub.

## When the build fails

| It says | Do this |
|---|---|
| `site prepare: ... nothing was written`, after a list of files and lines | Correct each line in the Markdown it names. [The table in site.md](site.md#when-it-fails-exit-1) explains each message. A link to a file that does not exist is found here |
| `Found ... invalid link`, from `starlight-links-validator` | A link between two published pages names a heading that does not exist. Correct the part after `#` |
| The problem is in `docs/cli-reference.md` | That page is generated. Change `crates/scaffold-cli/src/cli.rs` and regenerate the page ([validation.md](../.agents/rules/validation.md)) |
| `node_modules/.bin/astro` is not found | Run step 1 |
| `the site has no address`, or `the repository on GitHub is not known` | Add the `origin` remote, or set `GITHUB_REPOSITORY` to `pantheon-org/pantheon-scaffold` |

## When publishing fails

The `Repo: Pages` workflow publishes the site after every push to `main`, because `.scaffold.pkl` sets `pages = new { deploy = "push" }`. When a run fails, the site stays as the last good run left it.

1. On the repository's page on GitHub, click **Actions**, then **Repo: Pages** on the left, and open the newest run on `main` started by a push. Do not use an older run: it would publish an older version of the site.
2. If the step `Configure GitHub Pages` failed, GitHub Pages is off. Someone with admin rights turns it on, as steps 1 and 2 of [site.md](site.md#publish-it) say.
3. Click **Re-run jobs**, then **Re-run all jobs**. Success is a green run whose `Deploy to GitHub Pages` job shows the site's address.

**Run workflow** does not publish: a run started by hand only builds the site, and it cancels a publication that is in progress on `main`. Two merges close together also cancel the first publication; the second one publishes both changes.

To stop publishing, first merge a change that removes the `pages` line from `.scaffold.pkl`, then unpublish the site as [site.md](site.md#publish-it) says. The other way round, the next push publishes it again.

## What is different from a consumer's site

- **The runner is built from the checkout.** The `site:build` task runs `cargo run`, where a consumer's runs the released `pantheon-scaffold`. `presets/site-runner.pkl` gives the `Build site` job the Rust toolchain it needs.
- **The three tasks are written by hand** in `mise.toml`, because this repository leaves out the `mise` Builtin. Bun comes from `[tools]` there. `own_site.rs` fails when the tasks differ from the Builtin's in anything else, or when Bun is not the version in `pkl/Tools.pkl`: change both pins together.

The `Repo: Pages` workflow builds the site on every pull request, in the job `Build site`. The [ruleset](../.github/rulesets/README.md#protect-main) requires that job, so a pull request that breaks the site cannot merge. The job downloads packages and tools, and nothing re-runs it after an outage: when a download failed, open the run from the pull request's checks and click **Re-run jobs**, then **Re-run failed jobs**.
