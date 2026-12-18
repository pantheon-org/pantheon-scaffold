Feature: the telemetry builtin
  A consumer that opts in reports its onboarding to pantheon-scaffold: one comment on the "Adoption reports" issue, posted under a token of the
  reporter App. The option is off by default, so a consumer that does not opt in gets no workflow and no script, and sends nothing
  (docs/adoption.md). The token the job asks for is narrower than the App's own: Issues write, one repository.

  Scenario: telemetry on renders the workflow and the script
    Given a new git repository
    And the project "telemetry"
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/telemetry.yml" exists
    And the file ".github/workflows/telemetry.yml" contains "name: Adoption report\n"
    And the file ".github/workflows/telemetry.yml" contains "permission-issues: write"
    And the file ".github/workflows/telemetry.yml" contains "repositories: pantheon-scaffold"
    And the file ".github/workflows/telemetry.yml" contains "owner: pantheon-org"
    And the file ".github/workflows/telemetry.yml" contains "secrets.GH_SCAFFOLD_REPORTER_KEY"
    And the file ".github/workflows/telemetry.yml" contains "vars.GH_SCAFFOLD_REPORTER_CLIENT_ID"
    And the file ".github/workflows/telemetry.yml" contains "send-adoption-report.sh --print"
    And the file ".github/scripts/send-adoption-report.sh" exists

  Scenario: the token asks for nothing but Issues write
    Given a new git repository
    And the project "telemetry"
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/telemetry.yml" contains "permission-issues: write"
    And the file ".github/workflows/telemetry.yml" does not contain "permission-contents"
    And the file ".github/workflows/telemetry.yml" does not contain "permission-pull-requests"
    And the file ".github/workflows/telemetry.yml" does not contain "permission-workflows"
    And the file ".github/workflows/telemetry.yml" does not contain "pantheon-ai-bot"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "telemetry-none"
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/telemetry.yml" does not exist
    And the file ".github/scripts/send-adoption-report.sh" does not exist

  Scenario: telemetry on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "telemetry-left-out"
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.telemetry is true but options.without leaves out "telemetry"'
    And the file ".github/workflows/telemetry.yml" does not exist
