Feature: the agent-policy builtin and the scaffold config
  The policy is written once, so one rendered before a config path was added to it lets a change to that config through without
  the check holding it. `check`, `render` and `doctor` name the config and the line to add, and `check --strict` fails
  (docs/workflow-layer.md#the-agent-policy-builtin).

  Scenario: a newly rendered policy flags a config at the root and nothing is warned about
    Given a new git repository
    And the project "agent-policy"
    When I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".scaffold/agent-policy.conf" contains "\npath .scaffold.pkl\n"
    And the error does not contain "does not flag"

  Scenario: an older policy is warned about by render, check and doctor, and fails check --strict
    Given a new git repository
    And the project "agent-policy"
    And I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    And I write "path scaffold.pkl\npath .scaffold/*\n" to the file ".scaffold/agent-policy.conf"
    When I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
    And the error contains "add the line `path .scaffold.pkl`"
    And the file ".scaffold/agent-policy.conf" has the content "path scaffold.pkl\npath .scaffold/*\n"
    When I run "check <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
    When I run "check <repo>/.scaffold.pkl --strict --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "error: --strict: the agent policy does not flag the scaffold config"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
