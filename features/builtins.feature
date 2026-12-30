Feature: builtins
  `builtins` lists every Builtin of the package a config uses, what each one does, whether it is on and how to switch it on, so nobody has to
  read the package to learn whether it already does something (docs/builtins.md). It is read-only.

  Scenario: the list says what is on and how to switch on the rest
    Given a new empty repository
    And the project "scaffold-first"
    When I run "builtins --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "On:"
    And the output contains "scaffold-first"
    And the output contains "set `shellScripts = true` in options"
    And the output contains 'not for a repository with ecosystem = "typescript"'
    And the file ".scaffold/manifest.json" does not exist

  Scenario: --json gives the same list to a program
    Given a new empty repository
    And the project "scaffold-first"
    When I run "builtins --json --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains '"name":"shell-scripts"'
    And the output contains '"switchOn":"set `shellScripts = true` in options"'

  Scenario: without a config it says so
    Given a new empty repository
    When I run "builtins <repo>/none.pkl"
    Then the exit code is 1
    And the error contains "there is no config here"
