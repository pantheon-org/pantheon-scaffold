Feature: the astro-site builtin
  `options.astroSite` renders a documentation site built with Astro and Starlight from the repository's own Markdown: six files in `site/`, three
  mise tasks and the workflow that builds it. It is off by default, and a repository that already has a site keeps it until its owner decides
  (docs/site.md, ADR-0097). The pages themselves come from `site prepare` (features/site-prepare.feature).

  Scenario: a site is switched on
    Given a new git repository
    And the project "astro-site"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "site/site.json" exists
    And the file "site/astro.config.mjs" exists
    And the file "site/src/content.config.mjs" exists
    And the file "site/package.json" contains '"@astrojs/starlight"'
    And the file "site/package-lock.json" exists
    And the file "site/.gitignore" contains "dist/\n"
    And the file ".mise.toml" contains '[tasks."site:install"]'
    And the file ".mise.toml" contains '[tasks."site:build"]'
    And the file ".mise.toml" contains '[tasks."site:preview"]'
    And the file ".github/workflows/repo-pages.yml" contains "BUILD_TASK: site:build\n"
    And the file ".github/workflows/repo-pages.yml" contains "INSTALL_TASK: site:install\n"
    And the file ".github/workflows/repo-pages.yml" contains "path: site/dist\n"

  Scenario: a repository that does not ask for a site gets none
    Given a new git repository
    And the project "pages-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "site/site.json" does not exist
    And the file "site/package.json" does not exist
    And the file ".github/workflows/repo-pages.yml" does not exist

  Scenario: a repository keeps its own build with the pages option
    Given a new git repository
    And the project "astro-site-own-build"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".mise.toml" contains "bun install --frozen-lockfile"
    And the file ".github/workflows/repo-pages.yml" contains "BUILD_TASK: docs\n"
    And the file ".github/workflows/repo-pages.yml" contains "INSTALL_TASK: docs-install\n"
    And the file ".github/workflows/repo-pages.yml" contains "path: out\n"

  Scenario: a site that is already there stops the render and nothing is written
    Given a new git repository
    And the project "astro-site"
    And I write '{"name": "my-own-site"}' to the file "site/package.json"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 3
    And the error contains "site/package.json"
    And the file "site/package.json" contains "my-own-site"
    And the file "site/site.json" does not exist
    And the file ".mise.toml" does not exist

  Scenario: the option set while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "astro-site-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.astroSite is set but options.without leaves out "astro-site"'
    And the file "site/site.json" does not exist
