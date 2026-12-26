Feature: the Plumber score gate
  By default only a Critical finding blocks a pull request: the Plumber action runs with `soft-fail` and
  `continue-on-error`. `options.plumberMinPoints` turns the action's own score gate back on, so a score under the
  minimum blocks too. A Critical finding still blocks (docs/workflow-layer.md).

  Scenario: a minimum score makes a score under it block
    Given a new git repository
    And the project "plumber-gate"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-plumber.yml" contains "min-points: '90'\n"
    And the file ".github/workflows/scan-plumber.yml" contains "soft-fail: 'false'\n"
    And the file ".github/workflows/scan-plumber.yml" contains "name: Gate on Critical findings\n"
    And the file ".github/workflows/scan-plumber.yml" does not contain "continue-on-error"

  Scenario: a score outside 0 to 100 fails and names the option
    Given a new empty repository
    And the project "plumber-gate-bad"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "options.plumberMinPoints is 101"
    And the error contains "from 0 to 100"
    And the file ".github/workflows/scan-plumber.yml" does not exist

  Scenario: a minimum score while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "plumber-gate-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.plumberMinPoints is set but options.without leaves out "plumber"'
    And the file ".github/workflows/scan-plumber.yml" does not exist
