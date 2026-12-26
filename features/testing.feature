Feature: the merged testing workflow
  rust-ci, inline-scripts and scaffold-check are the jobs of one workflow, `ci-testing.yml`, by default;
  `options.workflowLayout["testing"] = "separate"` renders three workflows instead. The jobs keep their ids and names, so the status checks do not change, and scaffold-check keeps its pull-request-only
  condition because the merged workflow also runs on push. `options.without` and the ecosystem still decide which jobs are present. See docs/workflow-layer.md.

  Scenario: by default the three checks are the jobs of one workflow
    Given a new git repository
    And the project "without-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" exists
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: separate, each check keeps its own workflow
    Given a new git repository
    And the project "layout-separate"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" exists
    And the file ".github/workflows/ci-inline-scripts.yml" exists
    And the file ".github/workflows/ci-scaffold-check.yml" exists
    And the file ".github/workflows/ci-testing.yml" does not exist

  Scenario: merged, the three checks are the jobs of one workflow
    Given a new git repository
    And the project "testing-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" exists
    And the file ".github/workflows/ci-rust.yml" does not exist
    And the file ".github/workflows/ci-inline-scripts.yml" does not exist
    And the file ".github/workflows/ci-scaffold-check.yml" does not exist
    And the file ".github/workflows/ci-testing.yml" contains "name: Build, test, lint\n"
    And the file ".github/workflows/ci-testing.yml" contains "name: Inline Scripts\n"
    And the file ".github/workflows/ci-testing.yml" contains "name: Scaffold check\n"

  Scenario: merged, scaffold-check keeps its pull-request-only condition
    Given a new git repository
    And the project "testing-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" contains "&& (github.event_name == 'pull_request')\n"

  Scenario: merged, leaving scaffold-check out removes its job and its condition
    Given a new git repository
    And the project "testing-merged-without-scaffold-check"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" exists
    And the file ".github/workflows/ci-testing.yml" does not contain "name: Scaffold check\n"
    And the file ".github/workflows/ci-testing.yml" does not contain "github.event_name == 'pull_request'"
    And the file ".github/workflows/ci-scaffold-check.yml" does not exist

  Scenario: merged, a repository that is not Rust has the checks it has
    Given a new git repository
    And the project "testing-merged-typescript"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" exists
    And the file ".github/workflows/ci-rust.yml" does not exist
    And the file ".github/workflows/ci-testing.yml" does not contain "name: Build, test, lint\n"
    And the file ".github/workflows/ci-testing.yml" contains "name: Inline Scripts\n"
    And the file ".github/workflows/ci-testing.yml" contains "name: Scaffold check\n"

  Scenario: switching from separate to merged deletes the three workflows and writes the new one
    Given a new git repository
    And the project "layout-separate"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And the project "testing-merged"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" exists
    And the file ".github/workflows/ci-rust.yml" does not exist
    And the file ".github/workflows/ci-inline-scripts.yml" does not exist
    And the file ".github/workflows/ci-scaffold-check.yml" does not exist

  Scenario: a layout key that is not a recipe fails and lists both recipes
    Given a new empty repository
    And the project "testing-bad-recipe"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains '"test", which is not a workflow recipe of this package version'
    And the error contains "analysis, testing"
    And the file ".github/workflows/ci-testing.yml" does not exist
