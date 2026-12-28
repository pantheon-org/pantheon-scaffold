# ADR-0095: Build the documentation site with mdBook and deploy it with the pages Builtin

- **Status:** Proposed
- **Date:** 2026-12-28
- **Provenance:** Recommended by an agent in the Spike #1010, from trial builds of this repository's `docs/` on 2026-12-28. The owner asked for Astro to be considered and has not decided yet.

## Context

Feature #1006 asks for a documentation site on GitHub Pages, built from the Markdown in `docs/` with no second copy of a page. At 18c6310 `docs/` holds 143 Markdown files with no frontmatter, and 172 relative links in 55 of them leave the folder, so a site built from `docs/` alone has no page for them. New code here is Rust ([AGENTS.md](../../AGENTS.md)), and the repository already pins its tools with mise and checks links with `lychee`.

## Decision

The site is built with mdBook, pinned in `mise.toml`, and deployed by the `pages` Builtin with `deploy = "push"`.

- `docs/SUMMARY.md` is the list of published pages and the navigation. A page that is not in it is not published. It starts with a short landing page and the 14 pages an adopter needs; ADRs, dated design records, evaluations and maintainer pages stay on GitHub.
- A `scaffold-release` subcommand, run by mdBook as a preprocessor, rewrites a link to anything that is not a published page into its GitHub address, and fails the build when the target does not exist.
- `lychee` checks the built HTML, anchors included, in the same mise task. mdBook does not fail on a broken link by itself.

## Alternatives considered

- **Astro with Starlight.** It works on the same pages, looks better, highlights pkl, and its link validator fails the build. With the same preparation step in Rust it needs only two short configuration files. It lost on upkeep: 285 npm packages (187 MB) against one 11 MB binary, and 114 stable Astro releases in 2026 across three major versions. The last Astro 6, released in June 2026, has 8 known vulnerabilities fixed only in version 7. Most do not apply to a static site, but they still raise alerts and updates. It is the better choice if the site grows custom pages or components.
- **Zola.** It requires a front matter block in every page, and `docs/` has none. Not trialled.
- **Hugo.** It needs a theme for navigation and search. Not trialled.
- **GitHub's own Markdown view.** It has no search over the documentation alone and no navigation, which is the gap #1006 names.

## Consequences

- No npm dependency and no TypeScript or JavaScript source is added. The new code is one Rust subcommand and its tests.
- A pull request that breaks the build or a link fails the `Build site` job. The job blocks a merge only once the ruleset requires it.
- Each build compiles `scaffold-release`. The CI jobs that already do so took 43 to 57 seconds.
- mdBook has no pkl highlighting. The preprocessor marks pkl blocks as Kotlin, which gives them close enough colours.
- The published pages keep their current wording, including references to old plan phases.
- A person enables Pages before the workflow merges: `configure-pages` cannot do it with the job's token.
- This is the first real use of the `pages` Builtin ([ADR-0021](0021-add-an-opt-in-pages-builtin-with-the-deploy-permissions-in-one-job.md)).
- Serving HTML documentation is the event that reopens the `llms.txt` decision (#542).

## Evidence

- #1010, #1006
- [The pages Builtin](../workflow-layer.md#the-pages-builtin), `pkl/Builtins/pages/Builtin.pkl`
