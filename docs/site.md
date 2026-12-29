# `site prepare`: the pages of a documentation site

Written for someone whose repository has a documentation site built with Astro and Starlight, and for whoever changes the command. `pantheon-scaffold site prepare` turns the repository's own Markdown into the pages that site is built from. The decision and what was tried are in [ADR-0097](adr/0097-offer-the-astro-documentation-site-as-an-opt-in-builtin.md).

The package does not render a site yet: the `astro-site` Builtin and its option are the next part of [#1031](https://github.com/pantheon-org/pantheon-scaffold/issues/1031). Until then the command is only of use to a repository that has the files below by hand.

## Run it

From the repository's root, with the runner installed ([runner-install.md](runner-install.md)):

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
- **Its title** is `title` in the front matter, or else its first level-one heading. Starlight prints the title, so that heading is left out of the copy, whichever of the two the title came from. A link to that heading's own anchor therefore has nowhere to go, and the build reports it: link to the page instead.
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
