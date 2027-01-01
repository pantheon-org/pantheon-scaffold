Feature: the file-size builtin
  A pull request may not grow a file past the larger of its limit and the size it had on the base branch. The builtin renders the
  workflow, the script it runs and limits the repository owns. The option is off by default
  (docs/workflow-layer.md#the-file-size-builtin).

  Scenario: fileSizeLimits on renders the workflow, the script and the limits
    Given a new git repository
    And the project "file-size"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-file-size.yml" contains "run: bash .github/scripts/check-file-sizes.sh HEAD^1"
    And the file ".github/scripts/check-file-sizes.sh" has the mode "755"
    And the file ".github/file-size-limits.conf" contains "1000 **/*.rs"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "file-size-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-file-size.yml" does not exist
    And the file ".github/file-size-limits.conf" does not exist
