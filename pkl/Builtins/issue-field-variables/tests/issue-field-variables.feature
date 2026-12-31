Feature: the issue-field-variables builtin
  The workflows that open issues read the ids of the Priority and Effort fields from two repository variables, and nothing set those. The
  builtin renders a script that looks the ids up and sets the variables, and the mise task that runs it. The option is off by default
  (docs/workflow-layer.md#the-issue-field-variables-builtin).

  Scenario: issueFieldVariables on renders the script and the task
    Given a new git repository
    And the project "issue-field-variables"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/issue-field-variables.sh" has the mode "755"
    And the file ".mise.toml" contains 'run = "bash .github/scripts/issue-field-variables.sh"'

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "conflict-markers-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/issue-field-variables.sh" does not exist

  Scenario: issueFieldVariables on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "issue-field-variables-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.issueFieldVariables is true but options.without leaves out "issue-field-variables"'
    And the file ".github/scripts/issue-field-variables.sh" does not exist
