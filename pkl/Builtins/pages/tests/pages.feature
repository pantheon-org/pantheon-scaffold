Feature: the pages builtin
  `options.pages` builds a static site with a mise task and deploys it to GitHub Pages. The build runs on every pull
  request and every push to main; the deploy is by hand on main (`deploy = "dispatch"`) or on every push to main
  (`deploy = "push"`). Only the deploy job holds `pages: write` and `id-token: write`, behind the `github-pages`
  environment (docs/workflow-layer.md).

  Scenario: the site is built on every change and deployed by hand on main
    Given a new git repository
    And the project "pages"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-pages.yml" exists
    And the file ".github/workflows/repo-pages.yml" contains "name: 'Repo: Pages'\n"
    And the file ".github/workflows/repo-pages.yml" contains "workflow_dispatch: {}\n"
    And the file ".github/workflows/repo-pages.yml" contains 'mise run "$INSTALL_TASK"'
    And the file ".github/workflows/repo-pages.yml" contains 'mise run "$BUILD_TASK"'
    And the file ".github/workflows/repo-pages.yml" contains "path: public\n"
    And the file ".github/workflows/repo-pages.yml" contains "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'"
    And the file ".github/workflows/repo-pages.yml" contains "pages: write\n"
    And the file ".github/workflows/repo-pages.yml" contains "id-token: write\n"
    And the file ".github/workflows/repo-pages.yml" contains "name: github-pages\n"

  Scenario: push mode deploys on every push to main
    Given a new git repository
    And the project "pages-push"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-pages.yml" contains "github.event_name == 'push' && github.ref == 'refs/heads/main'"

  Scenario: no pages option renders no workflow
    Given a new git repository
    And the project "pages-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-pages.yml" does not exist

  Scenario: pages set while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "pages-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.pages is set but options.without leaves out "pages"'
    And the file ".github/workflows/repo-pages.yml" does not exist

  Scenario: a needs entry that is not a job id fails and names the rule
    Given a new empty repository
    And the project "pages-bad-need"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'the job id "gate job"'
    And the error contains "not a GitHub job id"
    And the file ".github/workflows/repo-pages.yml" does not exist
