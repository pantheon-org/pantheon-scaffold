# A documentation site from your own Markdown

Written for someone who wants to publish a repository's Markdown as a website, and for whoever changes how that works. `options.astroSite` renders a site built with [Astro](https://astro.build) and [Starlight](https://starlight.astro.build), and `pantheon-scaffold site prepare` turns the Markdown into its pages. You write no HTML and no JavaScript, and the pages stay readable on GitHub. It is off by default. The decision and what was tried are in [ADR-0097](adr/0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md). How this repository builds its own site is in [own-site.md](own-site.md).

## Switch it on

You need a repository that already uses the scaffold ([adopting.md](adopting.md)), with [mise](https://mise.jdx.dev) installed, and at least one Markdown file: `docs/index.md`, `docs/README.md` or `README.md`. If the repository already has files in `site/`, read [A repository that already has a site](#a-repository-that-already-has-a-site) first.

1. In the scaffold config (`.scaffold/config.pkl`), add this line inside `options { }`:

   ```pkl
   astroSite = new {}
   ```

2. Render the files, from the repository's root:

   ```sh
   mise x -- pantheon-scaffold render
   ```

   Success is exit 0 and a `create` line for each of the six files in `site/`. Exit 3 that names a file in `site/` means that you already have one there, and nothing was written.

3. Update the lock file, because `.mise.toml` now names the site's Node or Bun:

   ```sh
   mise lock
   ```

   If this writes the repository's first `mise.lock`, use the mise version the workflows use: the `version` under `mise-action` in `.github/workflows/repo-pages.yml`. A newer mise can start the file in a format that version does not read, and the pull request then fails with `is not in the lockfile` although everything passes on your machine. If `mise --version` shows another version, run that one for this command only, for example `mise x aqua:jdx/mise@2026.10.25 -- mise lock`.

4. Install the site's packages. This downloads about 300 npm packages into `site/node_modules/`, which git ignores:

   ```sh
   mise run site:install
   ```

5. Build the site:

   ```sh
   mise run site:build
   ```

   Success is exit 0 and `All internal links are valid`. A failure that starts with `site prepare` lists what is wrong in your Markdown, in the words of [the table below](#when-it-fails-exit-1).

6. Look at it. The command prints an address that ends with the repository's name; open it in a browser, and press Ctrl+C in the terminal to stop:

   ```sh
   mise run site:preview
   ```

7. Commit the files in `site/`, `.mise.toml`, `mise.lock`, `.github/workflows/repo-pages.yml`, the scaffold config and the manifest, and open a pull request. The `Repo: Pages` workflow builds the site on it and publishes nothing.

## Publish it

Someone with admin rights on the repository does this once, because the workflow's own token cannot. **A GitHub Pages site is public, even when the repository is private**, unless your organisation is on GitHub Enterprise Cloud and sets the site to private. Check that every published page may be read by anyone.

1. On the repository's page on GitHub, click **Settings**, then **Pages** in the sidebar.
2. Under **Build and deployment**, under **Source**, select **GitHub Actions**. GitHub may suggest workflows: skip them, because the scaffold rendered one.
3. Merge the pull request that switched the site on.
4. Click **Actions**, choose **Repo: Pages** on the left, click **Run workflow** and keep the branch `main`. Success is a green run whose deploy job shows the site's address.

If the step `Configure GitHub Pages` fails, Pages is not turned on: do step 2. To publish on every push to `main` instead of by hand, add `pages = new { deploy = "push" }` to the options and render again.

To stop publishing, open the same Pages settings page, click the menu (three dots) next to **Your site is live at**, and select **Unpublish site**. Then take `astroSite` out of the options and render: `render` deletes the six files, as it does for any Builtin that is switched off.

## The option

Every setting has a default.

| Setting | Default | Meaning |
|---|---|---|
| `title`, `description`, `url`, `home`, `sections` | as in [`site/site.json`](#sitesitejson) | what `render` writes to that file, under the same names |
| `runtime` | `"node"` | `"node"` installs with npm and builds on Node; `"bun"` does both with Bun. Both read the same `package-lock.json`. The version is the scaffold's and belongs to the site's mise tasks only, so the Node or Bun you use for everything else does not change |

A site with a menu of its own, built with Bun:

```pkl
astroSite = new {
  title = "Example docs"
  runtime = "bun"
  sections {
    new { label = "Start"; pages { new { path = "docs/install.md" } } }
    new { label = "Guides"; pages { new { path = "docs/guides/*.md" } } }
  }
}
```

It renders:

| File | What it is |
|---|---|
| `site/site.json` | the settings, read by `site prepare` |
| `site/package.json`, `site/package-lock.json` | the exact versions of Astro, Starlight and the link checker |
| `site/astro.config.mjs`, `site/src/content.config.mjs` | Astro's configuration, the same in every repository |
| `site/.gitignore` | the packages, the prepared pages and the built site stay out of git |
| `.mise.toml` | the tasks `site:install`, `site:build` and `site:preview`, with Astro's telemetry switched off |
| `.github/workflows/repo-pages.yml` | the [`pages` workflow](workflow-layer.md#the-pages-builtin), set to run those tasks and publish `site/dist` |

All of them are the scaffold's: change the options and render, not the files. With `options.biome` the hook step leaves them alone, as it does every file the scaffold owns. With `options.markdownlint` the seeded tasks skip `site/`.

The versions move with the scaffold: `upgrade` brings the ones a release was tested with, and Renovate is off for the two package files. The packages are build tools; the site is static files.

## Change more than the options do

**Add a Starlight setting**, such as your own style sheet, with a [Preset](presets.md). A path in a setting is relative to `site/`, and the file is yours:

```pkl
Presets.amendFile(files, "site/site.json", (f) -> (f) { starlight { ["customCss"] = new Listing { "./brand.css" } } })
```

**Keep a component or front matter fields of your own**, for example a box of facts under the title. Name the component in `starlight`, as above, with `["components"] = new Mapping { ["PageTitle"] = "./src/components/Title.astro" }`. Starlight drops the front matter fields it does not know, so add yours to its schema: write them in a file of yours, here `site/src/page-fields.mjs`, that exports a Zod object as `pageFields`, and change `site/src/content.config.mjs` in the Preset:

```pkl
local function swap(text: String, old: String, replacement: String): String =
  if (text.contains(old)) text.replaceFirst(old, replacement) else throw("the rendered file no longer contains: \(old)")

local const schemaImport = "import { docsSchema } from \"@astrojs/starlight/schema\";"

function apply(files: Mapping<String, GenFiles.GenFile>): Mapping<String, GenFiles.GenFile> =
  Presets.amendFile(files, "site/src/content.config.mjs", (f) -> (f) {
    content =
      let (imported = swap(f.content, schemaImport, schemaImport + "\nimport { pageFields } from \"./page-fields.mjs\";"))
        swap(imported, "docsSchema()", "docsSchema({ extend: pageFields })")
  })
```

`swap` stops the render when a new release changes the line, so your addition cannot disappear unnoticed.

**Redirect an address that changed.** Write the old and new addresses in a file of yours, `site/redirects.mjs`. The new one starts with the site's path, which is `/<repository>/`:

```js
export const redirects = { "/old/page/": "/demo/new/page/" };
```

Then pass them to Astro in the same way, in `site/astro.config.mjs`: import `redirects` from `./redirects.mjs` after the line that imports `starlight-links-validator`, and add `redirects,` after `trailingSlash: "always",`. A redirect is a small page that sends the browser on, because GitHub Pages has no redirects of its own.

**Take over the package versions**, for example to add a Starlight plugin or to have a fix before the next release. The scaffold then leaves both files as they are, and updating them is yours:

```pkl
function apply(files: Mapping<String, GenFiles.GenFile>): Mapping<String, GenFiles.GenFile> =
  List("site/package.json", "site/package-lock.json").fold(files, (all, path) ->
    Presets.amendFile(all, path, (f) -> (f) { `class` = "external" }))
```

With `options.updater = "renovate"`, also take the two paths out of the rule that turns Renovate off, in the same function; `a_repository_can_take_over_the_two_package_files` in `crates/scaffold-package-tests/tests/astro_site.rs` shows it.

**Publish another site with the `pages` workflow.** A `buildTask` you set in `options.pages` wins, with the install task and the folder you set beside it.

**A repository without the `mise` Builtin** (`options.without { "mise" }`) adds the three tasks to its own `mise.toml`. Render once in a copy of the repository with the Builtin on, and copy them from `.mise.toml`.

## A repository that already has a site

Nothing of yours is moved, replaced or deleted: `render` stops with exit 3 while a file of yours is at one of the six paths. To move to the scaffold's site and keep the old one until the new one is right:

1. Rename the old folder, for example `git mv site site-old`, and correct the paths in the workflow that publishes it. An old site in another folder stays where it is.
2. Move the pages that were written inside the old site, such as its landing page, to `docs/`. `site prepare` replaces `site/src/content/docs/` on each run, so nothing of yours can stay there. A link in the front matter, such as a button of the landing page, is copied as it is: write the address on the site there, with the `/<repository>/` in front.
3. If you have a `.mise.toml`, move its tools and tasks to `mise.toml`. The scaffold writes `.mise.toml` itself, and `render` stops with exit 3 while yours is there.
4. Follow [Switch it on](#switch-it-on). List your pages in `sections` when the menu matters. A glob publishes every page it matches, and there is no way to leave one of them out.
5. Build both, and compare every address of the old site's `sitemap-0.xml` with `site/dist/`. An address that changes breaks links from other sites, so [redirect it](#change-more-than-the-options-do).
6. Compare the text of the pages too, not only the addresses. A build can pass with every link valid and still leave text out. In 0.13.6 a page with a `---` line straight after its title lost the text up to the next `---`.
7. Take out the old publishing workflow in the pull request that publishes the new site, because two workflows that deploy to Pages replace each other's site.
8. Delete the old folder last.

A `mise.toml` that was seeded before the site was switched on keeps its old lint tasks. With `options.markdownlint`, add `'#site'` to both `markdownlint-cli2` lines yourself, or `mise run lint` reads the installed packages. A `biome check .` of your own needs `"!site"` in `files.includes` of `biome.json`.

## `site prepare`

`mise run site:build` runs this command first. It is also useful alone, to check the pages without installing anything. From the repository's root:

```sh
pantheon-scaffold site prepare
```

Success is exit 0 and one line, for example `prepared 14 pages in site/src/content/docs for https://example-org.github.io/plain-docs/`. The command needs git, and no pkl and no network. `--root <dir>` names another repository; it has to be the root of one.

| It reads | It writes |
|---|---|
| `site/site.json`, the Markdown files and the images they show | `site/src/content/docs/`: a copy of each page, and the images under `_images/` |
| `GITHUB_REPOSITORY`, or else the `origin` remote, for the repository's name | `site/prepared/site.json`: the address, the title, the menu and the Starlight settings, for `astro.config.mjs` |

Each run replaces both folders. It never changes a file git tracks: it stops when git tracks a file in either folder, or does not ignore one of them. `site/.gitignore` needs the lines `prepared/` and `src/content/docs/`.

## `site/site.json`

Every setting is optional, so `{}` is a site of every page in `docs/`. A name that is not in this table is an error.

| Setting | Default | Meaning |
|---|---|---|
| `title` | the repository's name | the title of the site |
| `description` | none | the description search engines show |
| `url` | `https://<owner>.github.io/<repository>/` | the site's address. A repository named `<owner>.github.io` has no path after the host. Set it for your own domain or a private Pages address |
| `home` | the first that exists of `docs/index.md`, `docs/README.md` and `README.md` | the first page. It has the site's own address, whatever its path is |
| `sections` | none | the pages and the menu: a list of `{"label": "Guides", "pages": [{"path": "docs/guides/*.md"}, {"path": "docs/a.md", "label": "Start"}]}` |
| `starlight` | none | any other [Starlight setting](https://starlight.astro.build/reference/configuration/), passed on as it is. Paths in it are relative to `site/`. `title`, `description` and `sidebar` are refused here, because the settings above write them |

A `path` is a file, or a glob in which `*` stays inside one folder and `**` crosses folders. A `label` replaces the page's title in the menu, so it cannot go with a glob that matches several pages.

With no sections, the menu is the home page, then the pages directly in `docs/`, then one group for each folder below it, in path order. The home page is always published, even when no section lists it. A file git ignores is never published.

## What happens to a page

- **Its address** is its path in lower case, without a leading `docs/` and without `.md`. `README.md` and `index.md` take their folder's address. Each run of characters other than letters, digits, `_`, `-` and `/` becomes one `-`, so `docs/guide/Set Up.md` is at `guide/set-up/`. A `slug` in the front matter is ignored.
- **Its title** is `title` in the front matter, or else its first level-one heading. Starlight prints the title, so that heading is left out of the copy, whichever of the two the title came from. A link to that heading's own anchor therefore has nowhere to go, and the build reports it: link to the page instead. A heading with no text, such as one that holds only an image, gives no title and stays in the copy.
- **A line of dashes that comes first** in what is left (`---`, straight after the title) is written as `***` in the copy, which draws the same line. Astro would read `---` there as the start of more front matter and drop the text below it.
- **Its other front matter** is kept. An `editUrl` is replaced by the address where GitHub edits the source file.
- **A link** to a published page, or to a folder whose `README.md` or `index.md` is published, becomes the address on the site. A link to any other file or folder of the repository becomes its address on GitHub, on `main`. A path that starts with `/` starts at the repository's root, as on GitHub.
- **An image** of the repository is copied and shown from the copy.
- **Text inside code** is left alone, and so is raw HTML.

GitHub's note boxes (`> [!NOTE]`) show as plain quotes, and Mermaid blocks show as code.

## When it fails (exit 1)

The command lists every problem at once, with the file and the line where there is one, and writes nothing. An earlier copy stays as it was. The last line counts the problems.

| It says | Do this |
|---|---|
| `... is not a file or folder of the repository` | Correct the link or the image. A file git ignores counts as missing, because nobody else has it |
| `the image ... is in raw HTML` | Write it as `![text](path)`, or give its full address. The path in an `<img>` tag is not changed for the site, and Astro would publish the page with a broken image and report success |
| `the page has no title` | Start the page with `# Title`, or set `title` in its front matter |
| `the front matter is ...` | Correct the YAML between the two `---` lines at the top of the page |
| `... have the same address` | Rename one of the two files, or list the pages in `sections` and leave one out |
| `... is listed twice` | Leave the page in one section. A glob also lists the pages it matches |
| `... matches no Markdown file` | Correct the `path` in `sections`. Only files ending in `.md` are pages |
| `the site has no home page`, or `the home page ... is not a Markdown file` | Write one of the three files, or set `home` to a page that exists |
| `the site has no address`, or `the repository on GitHub is not known` | Set `GITHUB_REPOSITORY` to `owner/name`, or add an `origin` remote on github.com. `url` alone is not enough, because links to the repository's files need its name |
| `... is a link to a file outside what git lists` | Replace the symbolic link with the file. Following it would publish something git does not hold |
| `git tracks ...` or `git does not ignore ...` | The command would overwrite that folder. Move your own pages to `docs/`, or add the line it names to `site/.gitignore` |
| `... is not the root of a git repository` | Run it from the root, or set `--root` to it |

A broken link or a missing heading between two pages is found by `starlight-links-validator` when Astro builds the site, not by this command.

## How it is checked

- `crates/scaffold-package-tests/tests/astro_site.rs`: what is rendered with the option on and off, the tasks, the workflow, the linters' exclusions, the Preset and the takeover above, and an existing site left alone.
- `crates/scaffold-package-tests/tests/site_builds.rs`: real builds on Node and on Bun with npm packages, the linters after a build, and an upgrade from older versions. The `Site builds` job of CI runs it; a plain test run skips it.
- `pkl/Builtins/astro-site/tests/astro-site.feature` and `features/site-prepare.feature`: the same behaviour through the runner.
