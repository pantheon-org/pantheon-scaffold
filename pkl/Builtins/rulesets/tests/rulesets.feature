Feature: the rulesets builtin
  `options.rulesets` compares the repository rulesets kept as importable files under `.github/rulesets/` with the live
  rulesets, on a push to main, weekly and by hand, and warns on every difference. It never fails a run: a ruleset is a
  repository setting an owner changes, not something a pull request can fix. The option is off by default, so a
  consumer that does not opt in gets no workflow and no new secret (docs/workflow-layer.md).

  Scenario: rulesets on renders the weekly check and its script
    Given a new git repository
    And the project "rulesets"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-rulesets.yml" exists
    And the file ".github/workflows/repo-rulesets.yml" contains "name: Repository rulesets\n"
    And the file ".github/workflows/repo-rulesets.yml" contains "schedule:\n"
    And the file ".github/workflows/repo-rulesets.yml" contains "workflow_dispatch: {}\n"
    And the file ".github/workflows/repo-rulesets.yml" contains "bash .github/scripts/check-rulesets.sh\n"
    And the file ".github/workflows/repo-rulesets.yml" contains "${{ secrets.RULESET_READ_TOKEN }}"
    And the file ".github/scripts/check-rulesets.sh" exists

  Scenario: without the option nothing is rendered and no secret is needed
    Given a new git repository
    And the project "rulesets-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-rulesets.yml" does not exist
    And the file ".github/scripts/check-rulesets.sh" does not exist

  Scenario: rulesets on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "rulesets-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.rulesets is true but options.without leaves out "rulesets"'
    And the file ".github/workflows/repo-rulesets.yml" does not exist
