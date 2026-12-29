Feature: the scaffold-first builtin
  An agent that does not know what the scaffold offers builds it again. The builtin renders one agent rule that says to list the Builtins
  first and to propose what is missing. The option is off by default (docs/workflow-layer.md#the-scaffold-first-builtin).

  Scenario: scaffoldFirst on renders the rule
    Given a new git repository
    And the project "scaffold-first"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".agents/rules/scaffold-first.md" contains "pantheon-scaffold builtins"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "conflict-markers-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".agents/rules/scaffold-first.md" does not exist
