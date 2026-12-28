# ADR-0097: Offer the Astro documentation site as an opt-in Builtin

- **Status:** Accepted
- **Date:** 2026-12-28
- **Provenance:** The owner chose Astro in the Spike #1010 and asked for an opt-in Builtin in place of a setup for this repository alone. On 2026-12-28 they answered the seven questions of the Spike #1030 one at a time. They took the agent's recommendation in five. In the other two, they put the files in `site/`, where the agent had recommended `.scaffold/site/`, and added Bun as an option beside Node. They accepted this ADR the same day. Supersedes [ADR-0095](0095-build-the-documentation-site-with-astro-and-the-pages-builtin.md).

## Context

ADR-0095 chose Astro with its Starlight theme and described a hand-written setup for this repository, with the page preparation in `scaffold-release`, which consumers do not receive. #1028 asks for the same site in any repository that switches it on. Starlight needs a title in each page's front matter, and a link to a file outside the published pages has no page to open. Five public repositories of the organisation already have their own Astro sites, on three major versions.

## Decision

The `astro-site` Builtin builds a site with Astro and Starlight from a repository's own Markdown. It renders nothing until `options.astroSite` is set.

### Files

The Builtin renders six files, all [owned](0008-classify-files-and-guard-writes-and-deletes.md):

| File in `site/` | Holds |
|---|---|
| `package.json`, `package-lock.json` | Astro, Starlight and `starlight-links-validator`, at exact versions |
| `astro.config.mjs`, `src/content.config.mjs` | The Astro setup, the same in every repository |
| `site.json` | What the options say, and any extra Starlight settings |
| `.gitignore` | The installed packages, the prepared pages and the built site |

The two `.mjs` files read their values from what the prepare command writes. The logic stays in Rust.

A repository's Markdown, styles and images stay where they are. A [Preset](0006-customise-builtins-with-presets.md) can change any of the six files. `site.json` keeps its settings as a typed value, as `.scaffold/mise/mise.toml` does, so a Preset adds Starlight settings such as `customCss`, `logo`, `social` or `components` without editing text. Paths in those settings are relative to `site/`.

### Page list and navigation

| Option | Default |
|---|---|
| `title` | the repository's name |
| `description` | none |
| `url` | worked out from the repository, see [Publishing](#publishing) |
| `home` | the first that exists of `docs/index.md`, `docs/README.md` and `README.md` |
| `sections` | empty: every Markdown file in `docs/` |
| `runtime` | `"node"` |

A section has a label and a list of pages. A page is a repository path or a glob, with an optional menu label that replaces its title. The sections are both the list of published pages and the menu, and the home page is always published. A file git ignores is never published. With no sections, the menu lists the pages directly in `docs/`, then one group for each folder, in path order.

A page's address is its path in lower case, without a leading `docs/` and without `.md`. `README.md` and `index.md` take their folder's address, and a run of characters other than letters, digits, `_`, `-` and `/` becomes one `-`. A `slug` in the page's front matter is ignored.

### Page preparation

`pantheon-scaffold site prepare` reads `site/site.json` and writes a git-ignored copy of the pages to `site/src/content/docs/`. It never changes a file git tracks, and it needs no pkl and no network.

- The title comes from the front matter, or else from the first level-one heading. That heading is left out of the copy, because Starlight prints the title. Other front matter is kept.
- A link to a published page becomes its address on the site. A link to any other file or folder of the repository becomes its GitHub address on `main`. Images are copied beside the pages.
- Links are found with a Markdown parser, so text inside code is left alone.
- Each page's edit link opens its source file on GitHub.

It lists every problem at once and fails on any of them: a link or image whose file does not exist, a page with no title, two pages with one address, a page listed twice, a path or glob that matches no Markdown file, no home page, or no address for the site. `starlight-links-validator` then fails the build on a broken link or anchor between pages.

GitHub's note boxes (`> [!NOTE]`) show as plain quotes, and Mermaid blocks show as code.

### Versions

The package ships the versions and the lock file, and they move with the scaffold.

- In this repository they are real npm files in the Builtin's `assets/`, so Renovate can propose updates, with minor and patch updates in one pull request and each major in its own. Renovate does not merge them: a person refreshes the rendered copy and the frozen baseline in the same pull request.
- A consumer gets them through `upgrade`, by hand or from the weekly workflow. Renovate is off for the rendered `package.json` and `package-lock.json`, as for every rendered pin.
- A new Astro major ships as a breaking release, with an entry under Upgrading in [adopting.md](../adopting.md). A security fix ships in the next release.
- A repository that needs other packages takes over the two package files: a Preset sets their class to `external` and removes them from the Renovate rule. It then updates them itself.

### Tools

mise installs the runtime, and the mise tasks `site:install`, `site:build` and `site:preview` use it. `site:build` runs `site prepare` first. The tasks are added to `.mise.toml` as `test:bdd` is.

| | `runtime = "node"` (default) | `runtime = "bun"` (this repository) |
|---|---|---|
| Install | `npm ci --ignore-scripts` | `bun install --frozen-lockfile --ignore-scripts` |
| Build | Astro on Node | Astro on Bun (`bun --bun`) |
| Pin | `Tools.node`, which exists | `Tools.bun`, which is new |

Both read the same `package-lock.json`. The runtime is declared on the tasks (`tools`), not under `[tools]`, so a repository keeps the version it already uses for everything else. The tasks start Astro from `site/node_modules/.bin`, not through `npx`. After switching the site on, a repository refreshes and commits its `mise.lock`. A repository without the `mise` Builtin adds the three tasks to its own `mise.toml`, as this one does.

### Publishing

Setting `astroSite` also renders the [`pages` workflow](0021-add-an-opt-in-pages-builtin-with-the-deploy-permissions-in-one-job.md), which installs with `site:install`, builds with `site:build` and uploads `site/dist`. Every pull request builds the site, and a person starts the publication by hand.

- `options.pages` still sets `deploy = "push"` and `needs`. Its `buildTask`, `installTask` and `artifactPath` become optional, and take the site's values when `buildTask` is unset. Without a site they keep today's defaults.
- A `buildTask` the repository sets wins, so a site it already publishes is not replaced.
- `options.without` can leave `pages` out, for a repository that publishes another way.
- The address is `options.astroSite.url`, or else `https://<owner>.github.io/<repository>/`, from `GITHUB_REPOSITORY` or the `origin` remote. A repository named `<owner>.github.io` has no base path. A repository with its own domain, or with a private Pages address, sets `url`.
- A person with admin rights turns GitHub Pages on once, because the job's token cannot.

### Existing sites

Nothing is moved, replaced or deleted. When a file of the repository is at a path the Builtin renders, `render` stops with exit 3 and names it, as it does for any file it did not write. The adoption guide gives the steps: rename the old folder, switch the option on, list the pages, build and compare, then remove the old site and its publishing workflow last.

### This repository

It sets `runtime = "bun"`, lists a landing page and the 14 pages named in #1010, and publishes with `deploy = "push"`. A Preset builds the runner from the checkout in the `pages` workflow, as `presets/scaffold-check.pkl` does for `check`. ADRs, dated design records, evaluations and maintainer pages stay on GitHub.

## Alternatives considered

The choice of generator is not reopened: ADR-0095 records why Astro was chosen over mdBook, and what was said of Zola, Hugo and GitHub's own view.

- **Files in `.scaffold/site/`.** The agent's recommendation, because no existing site uses that folder. It was tried and works. The owner chose `site/`; no reason was recorded.
- **Files written once, then the repository's.** The setups would drift apart, which is the problem #1028 describes.
- **A page list that is always required, or kept in a separate file.** The first means that one switch does not give a site. The second adds a file beside the config for the same facts.
- **Site addresses in the menu, as Starlight has them.** Astro built the site with a menu entry that led nowhere. A file path can be checked.
- **A prepare command that warns and carries on.** It would publish broken pages.
- **Turning GitHub's note boxes into Starlight's.** No page of this repository uses one.
- **Versions owned by each repository, updated by its own Renovate.** Fixes would arrive sooner, but versions would drift apart and an update could break a site that nobody had tested.
- **Bun only, as in ADR-0095.** It would be a new tool for every consumer, where the package already pins Node.
- **Node only.** The agent's recommendation. The owner wants this repository to use Bun.
- **The repository sets up `pages` itself.** One that forgets has no broken-link check on its pull requests.
- **A command that moves an existing site.** The five sites differ too much: custom components, diagrams, generated pages, and one that does not use Starlight.

## Consequences

- A repository that opts in gets a searchable site from its Markdown and takes on about 300 npm packages, used only to build it. The lock file is 233 KB.
- `agentic-context` keeps its site in `site/`, so it has to rename that folder before it opts in.
- With no sections, a new file in `docs/` is published at the next deployment. A repository that keeps notes there lists its pages.
- A security fix waits for a scaffold release, then for the consumer's upgrade. On 2026-12-28 `npm audit` flagged 8 of the packages tried, all through two packages under `svgo`, and offered no fix short of going back to Astro 5. Those advisories concern hostile input, and the site is built from the repository's own files.
- GitHub can still open a security pull request against the rendered lock file. Merging it is drift, which `check` reports.
- Supporting two runtimes means that both are tested on every version update.
- The job that installs and runs the packages holds no deploy permission.
- A pull request that breaks the site fails `Build site`, which blocks a merge only once the ruleset requires it.
- Raw HTML is not rewritten. A relative link in it fails the build.
- Serving HTML documentation is the event that reopens the `llms.txt` decision (#542).

## Evidence

Tried on 2026-12-28 on an Apple silicon Mac, with Astro 7.4.13, Starlight 0.43.2, `starlight-links-validator` 0.27.1, Node 24.24.0 and Bun 1.5.0. A script stood in for `site prepare`. Nothing was published.

| Tried | Result |
|---|---|
| A repository with 6 Markdown pages | Built in about 4 seconds, with menu, search, images and links working under `/plain-docs/` in a browser |
| The same with a root address | Built, with links from `/` |
| All 146 pages of this repository, and 62 of `agentic-context` | Built with every link valid. The second used its own stylesheet and left out its custom page header |
| A missing page, file or image, a page with no title, two pages with one address | Each stopped the script |
| A missing anchor, a relative link in raw HTML | Each failed the build |
| A menu entry with an address that does not exist | Astro built it and reported success |
| No pages in the folder Astro reads | Astro built an empty site and reported success |
| Pages kept outside `src/content/docs/` | Built, but the link check reported valid anchors as broken |
| Node and Bun from one lock file | Both built the site. Every version Bun installed was in the lock, and both refused a lock that did not match `package.json` |
| Node declared on a mise task | Used by that task only, and locked, with the mise version the package pins |
| The files as owned files, with a Preset | `check` passed after a build, and failed after a hand edit of `package.json` |
| `package.json` set to `external` | `check` passed after an edit |
| `render` over an existing `site/package.json` | Exit 3, and the file was unchanged |

Not tested: a build on Linux or on GitHub, a live Pages site, an upgrade between Astro versions, a Renovate update of the package files, the typed `site.json` value, Bun declared on a mise task, a relative image in raw HTML, and the site inside a repository whose linters read `site/`.

- #1010, #1028, #1030, #1031
- [The pages Builtin](../workflow-layer.md#the-pages-builtin), [`pkl/Builtins/mise/Ci.pkl`](../../pkl/Builtins/mise/Ci.pkl), [`pkl/Builtins/renovate/Builtin.pkl`](../../pkl/Builtins/renovate/Builtin.pkl)
