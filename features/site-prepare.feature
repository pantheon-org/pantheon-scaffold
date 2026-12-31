Feature: site prepare
  `site prepare` turns a repository's own Markdown into the pages the documentation site is built from (docs/site.md, ADR-0097). It reads
  `site/site.json`, writes a git-ignored copy and the values the site's configuration reads, and never changes a file git tracks. It lists
  every problem at once and writes nothing when there is one, so a broken page fails the build rather than being published.

  Background:
    Given a new git repository
    And the environment variable "GITHUB_REPOSITORY" is "example-org/plain-docs"
    And I write "node_modules/\nprepared/\nsrc/content/docs/\n" to the file "site/.gitignore"
    And I write "{}" to the file "site/site.json"
    And I write "# Plain docs\n\nRead the [guide](guide/Set%20Up.md#first-step) or the [licence](../LICENSE).\n" to the file "docs/README.md"
    And I write "# Set up\n\n## First step\n\nBack to [the start](../README.md).\n" to the file "docs/guide/Set Up.md"
    And I write "MIT" to the file "LICENSE"

  Scenario: a repository with only Markdown gets its pages, its menu and its address
    When I run "site prepare --root <repo>"
    Then the exit code is 0
    And the output is "prepared 2 pages in site/src/content/docs for https://example-org.github.io/plain-docs/"
    And the file "site/src/content/docs/index.md" contains 'title: "Plain docs"'
    And the file "site/src/content/docs/guide/set-up.md" contains 'title: "Set up"'
    And the file "site/prepared/site.json" contains '"base": "/plain-docs/"'
    And the file "site/prepared/site.json" contains '"link": "/guide/set-up/"'

  Scenario: a link to a page opens the page, and a link to another file opens it on GitHub
    When I run "site prepare --root <repo>"
    Then the file "site/src/content/docs/index.md" contains "[guide](/plain-docs/guide/set-up/#first-step)"
    And the file "site/src/content/docs/index.md" contains "[licence](https://github.com/example-org/plain-docs/blob/main/LICENSE)"
    And the file "site/src/content/docs/index.md" contains "editUrl: https://github.com/example-org/plain-docs/edit/main/docs/README.md"
    And the file "docs/README.md" contains "[guide](guide/Set%20Up.md#first-step)"

  Scenario: a line of dashes under the title does not hide the text below it
    Given I write "# Rules\n\n---\n\n## Summary\n\nText\n\n---\n\n## More\n" to the file "docs/rules.md"
    When I run "site prepare --root <repo>"
    Then the exit code is 0
    And the file "site/src/content/docs/rules.md" contains "***\n\n## Summary"

  Scenario: the sections choose the pages and the menu
    Given I write '{"home": "README.md", "sections": [{"label": "Start", "pages": [{"path": "docs/guide/*.md", "label": "Begin"}]}]}' to the file "site/site.json"
    And I write "# Hello\n" to the file "README.md"
    And I write "# Set up\n" to the file "docs/guide/Set Up.md"
    When I run "site prepare --root <repo>"
    Then the exit code is 0
    And the file "site/prepared/site.json" contains '"label": "Begin"'
    And the file "site/src/content/docs/index.md" contains 'title: "Hello"'

  Scenario: every problem is listed at once, and nothing is written
    Given I write "# Plain docs\n\n[gone](missing.md)\n\n![gone](missing.png)\n" to the file "docs/README.md"
    And I write "No heading here.\n" to the file "docs/untitled.md"
    When I run "site prepare --root <repo>"
    Then the exit code is 1
    And the error contains "docs/README.md:3: missing.md is not a file or folder of the repository"
    And the error contains "docs/README.md:5: missing.png is not a file or folder of the repository"
    And the error contains "docs/untitled.md: the page has no title"
    And the error contains "3 problems"
    And the file "site/src/content/docs/index.md" does not exist

  Scenario: a menu entry with no page fails
    Given I write '{"sections": [{"label": "Start", "pages": [{"path": "docs/nowhere.md"}]}]}' to the file "site/site.json"
    When I run "site prepare --root <repo>"
    Then the exit code is 1
    And the error contains "docs/nowhere.md matches no Markdown file"

  Scenario: a relative image in raw HTML fails and says how to write it
    Given I write "# Plain docs\n\n<img src='logo.png' alt='Logo'>\n" to the file "docs/README.md"
    When I run "site prepare --root <repo>"
    Then the exit code is 1
    And the error contains "docs/README.md:3: the image logo.png is in raw HTML"
    And the error contains "![text](logo.png)"

  Scenario: a home page that is not there fails
    Given I write '{"home": "docs/start.md"}' to the file "site/site.json"
    When I run "site prepare --root <repo>"
    Then the exit code is 1
    And the error contains "docs/start.md"

  Scenario: a folder git tracks is not overwritten
    Given I write "# Mine\n" to the file "site/src/content/docs/mine.md"
    And I write "node_modules/\n" to the file "site/.gitignore"
    And I commit everything
    When I run "site prepare --root <repo>"
    Then the exit code is 1
    And the error contains "site/src/content/docs/mine.md"
    And the file "site/src/content/docs/mine.md" has the content "# Mine\n"

  Scenario: a folder inside the repository is not a place to run it
    When I run "site prepare --root <repo>/docs"
    Then the exit code is 1
    And the error contains "is not the root of a git repository"
