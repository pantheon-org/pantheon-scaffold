Feature: the agnix job as a local action
  `options.localActions` names the builtins whose job steps render as a composite action under `.github/actions/`
  (docs/workflow-layer.md#local-actions). The job keeps its id, name, permissions and checkouts, and calls the action.
  The option is empty by default.

  Scenario: agnix named renders the action, its scripts and the call
    Given a new git repository
    And the project "local-action"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/actions/agnix/action.yml" contains "using: composite\n"
    And the file ".github/actions/agnix/action.yml" contains "name: Lint the base branch\n"
    And the file ".github/actions/agnix/action.yml" contains "shell: bash -e {0}\n"
    And the file ".github/actions/agnix/action.yml" contains "$GITHUB_ACTION_PATH/agnix-file-issues.sh"
    And the file ".github/actions/agnix/action.yml" does not contain ".github/scripts/"
    And the file ".github/actions/agnix/action.yml" does not contain "GITHUB_PATH"
    And the file ".github/actions/agnix/action.yml" contains "default: .agnix.toml\n"
    And the file ".github/actions/agnix/agnix-file-issues.sh" has the mode "755"
    And the file ".github/scripts/agnix-file-issues.sh" does not exist
    And the file ".github/workflows/scan-analysis.yml" contains "uses: ./.github/actions/agnix\n"
    And the file ".github/workflows/scan-analysis.yml" contains "name: agnix\n"
    And the file ".github/workflows/scan-analysis.yml" does not contain "name: Lint the base branch"

  Scenario: without the option the steps stay in the workflow
    Given a new git repository
    And the project "local-action-off"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/actions/agnix/action.yml" does not exist
    And the file ".github/scripts/agnix-file-issues.sh" exists
    And the file ".github/workflows/scan-analysis.yml" contains "name: Lint the base branch\n"

  Scenario: a Preset that amends a step changes it inside the action
    Given a new git repository
    And the project "local-action-preset"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/actions/agnix/action.yml" contains "echo amended-lint"

  Scenario: a builtin that cannot be a local action is refused
    Given a new empty repository
    And the project "local-action-unknown"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.localActions names "zizmor"'

  Scenario: a step that reads a secret is refused
    Given a new empty repository
    And the project "local-action-refused"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'the step "Lint" reads a secret'

  Scenario: turning the option off removes the action and its scripts
    Given a new git repository
    And the project "local-action"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And the project "local-action-off"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/actions/agnix/action.yml" does not exist
    And the file ".github/actions/agnix/agnix-file-issues.sh" does not exist
    And the file ".github/scripts/agnix-file-issues.sh" exists

  Scenario: a workflow that runs a pull request's code with the default branch's token is refused
    Given a new empty repository
    And the project "local-action-trigger"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "runs on pull_request_target"
