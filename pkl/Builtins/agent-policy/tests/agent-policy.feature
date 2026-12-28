Feature: the agent-policy builtin's policy and the scaffold config
  `.scaffold/agent-policy.conf` is seeded once and is then the repository's. Up to 0.13 the seeded text did not flag a config at
  `.scaffold.pkl` (#959). `check`, `doctor` and `render` warn about a policy that does not flag the repository's own config and name the
  line to add. None of them writes the file (ADR-0098).

  Scenario: a new policy flags the config, and nothing is said
    Given a new empty repository
    And the project "agent-policy"
    When I run "render --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".scaffold/agent-policy.conf" contains "\npath .scaffold.pkl\n"
    And the error does not contain "agent-policy.conf"
    When I run "check --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error does not contain "agent-policy.conf"

  Scenario: check warns about a policy without the line, and fails under --strict
    Given a new empty repository
    And the project "agent-policy"
    And I run "render --root <repo> --allow-local-package <package>"
    And I write "path .scaffold/*\npath scaffold.pkl\n" to the file ".scaffold/agent-policy.conf"
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
    And the error contains "Add this line to .scaffold/agent-policy.conf: `path .scaffold.pkl`"
    When I run "check --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 4
    And the error contains "error: --strict: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
    When I write "path .scaffold/*\npath .scaffold.pkl\n" to the file ".scaffold/agent-policy.conf"
    And I run "check --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error does not contain "agent-policy.conf"

  Scenario: a pattern that covers the config is enough
    Given a new empty repository
    And the project "agent-policy"
    And I run "render --root <repo> --allow-local-package <package>"
    And I write "path .scaffold*\n" to the file ".scaffold/agent-policy.conf"
    When I run "check --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error does not contain "agent-policy.conf"

  Scenario: doctor lists the warning and still finds the config valid
    Given a new empty repository
    And the project "agent-policy"
    And I write "path .scaffold/*\n" to the file ".scaffold/agent-policy.conf"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    And the output contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"

  Scenario: render says so too, keeps the file and does not refuse under --strict
    Given a new empty repository
    And the project "agent-policy"
    And I write "path .scaffold/*\n" to the file ".scaffold/agent-policy.conf"
    When I run "render --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error contains "warning: .scaffold/agent-policy.conf does not flag .scaffold.pkl"
    And the file ".scaffold/agent-policy.conf" has the content "path .scaffold/*\n"
