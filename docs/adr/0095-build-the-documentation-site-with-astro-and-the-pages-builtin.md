# ADR-0095: Build the documentation site with Astro and deploy it with the pages Builtin

- **Status:** Superseded by [ADR-0097](0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md)
- **Date:** 2026-12-28
- **Provenance:** The owner chose Astro on 2026-12-28 in the Spike #1010, after comparing trial sites built with Astro and mdBook, and accepted the rest of the setup the same day. The agent that ran the trials had recommended mdBook for its lower upkeep.

## Context

Feature #1006 asks for a documentation site on GitHub Pages, built from the Markdown in `docs/` with no second copy of a page. At 18c6310 `docs/` holds 143 Markdown files with no frontmatter, and 172 relative links in 55 of them leave the folder. Astro's documentation theme, Starlight, requires a title in each page's frontmatter, and a site built from `docs/` alone has no page for a link that leaves it. New code here is Rust ([AGENTS.md](../../AGENTS.md)), so a site built with a JavaScript tool needs its reasons recorded.

## Decision

The site is built with Astro and Starlight from a `site/` folder, and deployed by the `pages` Builtin with `deploy = "push"`.

- `site/sidebar.json` is the list of published pages and the navigation. A page that is not in it is not published. It starts with a short landing page and the 14 pages an adopter needs; ADRs, dated design records, evaluations and maintainer pages stay on GitHub.
- A `scaffold-release` subcommand prepares the pages before the build, in a gitignored folder. It takes each title from the page's heading, rewrites a link to an unpublished file into its GitHub address, and fails when a link's target does not exist.
- `starlight-links-validator` fails the build on a broken link or anchor between published pages.
- `site/` holds only the package manifest and lock file, the navigation and two configuration files, written as `.mjs`. The logic stays in Rust. The packages are installed and run with the `bun` the repository already pins.

## Alternatives considered

- **mdBook.** The agent's recommendation. It works on the same pages, is one 11 MB binary with 2 stable releases in 2026, and the same setup built unchanged on three versions from 0.4.52 to 0.5.4. It needs `lychee` to catch broken links, and has no pkl highlighting of its own. The owner chose Astro after seeing both; no further reason was recorded.
- **Zola.** It requires a front matter block in every page, and `docs/` has none. Not trialled.
- **Hugo.** It needs a theme for navigation and search. Not trialled.
- **GitHub's own Markdown view.** It has no search over the documentation alone and no navigation, which is the gap #1006 names.

## Consequences

- The repository takes on about 285 npm packages, used only to build the site.
- Upkeep is the accepted cost. Astro had 114 stable releases in 2026 across three major versions, and the last Astro 6 has 8 known vulnerabilities fixed only in version 7, so a new major has to be taken soon after it ships. Most of those vulnerabilities do not apply to a static site built from this repository's own pages.
- The job that installs and runs those packages holds no deploy permission: only the deploy job has `pages: write` and `id-token: write` ([ADR-0021](0021-add-an-opt-in-pages-builtin-with-the-deploy-permissions-in-one-job.md)).
- A pull request that breaks the build or a link fails the `Build site` job. The job blocks a merge only once the ruleset requires it.
- Each build also compiles `scaffold-release`. The CI jobs that already do so took 43 to 57 seconds.
- A person enables Pages before the workflow merges: `configure-pages` cannot do it with the job's token.
- The published pages keep their current wording, including references to old plan phases.
- Serving HTML documentation is the event that reopens the `llms.txt` decision (#542).

## Evidence

- #1010, #1006
- [The pages Builtin](../workflow-layer.md#the-pages-builtin), `pkl/Builtins/pages/Builtin.pkl`
