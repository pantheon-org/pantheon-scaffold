Feature: the telemetry builtin
  A consumer that opts in reports its onboarding to pantheon-scaffold: the job sends the report and its GitHub OIDC token to a verifier, which
  posts one comment on the "Adoption reports" issue under the reporter App. The job holds no secret. The option is off by default, so a
  consumer that does not opt in gets no workflow and no script, and sends nothing (docs/adoption.md).

  Scenario: telemetry on renders the workflow and the script
    Given a new git repository
    And the project "telemetry"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-telemetry.yml" exists
    And the file ".github/workflows/repo-telemetry.yml" contains "name: Adoption report\n"
    And the file ".github/workflows/repo-telemetry.yml" contains "id-token: write"
    And the file ".github/workflows/repo-telemetry.yml" contains "ADOPTION_AUDIENCE: pantheon-scaffold-adoption"
    And the file ".github/workflows/repo-telemetry.yml" contains "send-adoption-report.sh --print"
    And the file ".github/scripts/send-adoption-report.sh" exists

  Scenario: the job holds no secret and no App token
    Given a new git repository
    And the project "telemetry"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-telemetry.yml" does not contain "secrets."
    And the file ".github/workflows/repo-telemetry.yml" does not contain "create-github-app-token"
    And the file ".github/workflows/repo-telemetry.yml" does not contain "pantheon-ai-bot"
    And the file ".github/workflows/repo-telemetry.yml" does not contain "pull-requests"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "telemetry-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-telemetry.yml" does not exist
    And the file ".github/scripts/send-adoption-report.sh" does not exist

  Scenario: telemetry on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "telemetry-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.telemetry is true but options.without leaves out "telemetry"'
    And the file ".github/workflows/repo-telemetry.yml" does not exist

  Scenario: the manifest names the Builtin behind each file, so the report can say which Builtins render
    Given a new git repository
    And the project "telemetry"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the file ".scaffold/manifest.json" contains '"builtins": ['
    And the file ".scaffold/manifest.json" contains '"telemetry"'
    And the error does not contain "does not record which Builtin"

  Scenario: the report can be read without the script, before anything is sent
    Given a new git repository
    And the project "telemetry"
    And the environment variable "GITHUB_REPOSITORY" is "octo/demo"
    When I run "telemetry <repo>/.scaffold/config.pkl --print --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains '"repository": "octo/demo"'
    And the output contains '"builtins_present": ['
    And the file ".github/scripts/send-adoption-report.sh" does not exist

  Scenario: render shows the report the first time the option is on
    Given a new git repository
    And the project "telemetry"
    And the environment variable "GITHUB_REPOSITORY" is "octo/demo"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "The report this repository will send:"
    And the output contains '"repository": "octo/demo"'
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the output does not contain "The report this repository will send:"

  Scenario: init writes the answer and shows the report
    Given a new empty repository
    And the environment variable "GITHUB_REPOSITORY" is "octo/demo"
    When I run "init --root <repo> --allow-local-package <package> --telemetry --write"
    Then the exit code is 0
    And the file ".scaffold/config.pkl" contains "telemetry = true"
    And the output contains '"repository": "octo/demo"'
