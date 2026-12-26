Feature: the conflict-markers builtin
  A merge-conflict marker left by a hand-resolved conflict can land with every check green when it sits in a file no other check
  parses. The builtin renders a workflow that fails when a tracked file holds one, the script it runs, and an hk pre-commit step that
  runs the same script on the staged text. The option is off by default (docs/workflow-layer.md#the-conflict-markers-builtin).

  Scenario: conflictMarkers on renders the workflow, the script and the hook step
    Given a new git repository
    And the project "conflict-markers"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-conflict-markers.yml" contains "name: Conflict Markers\n"
    And the file ".github/workflows/ci-conflict-markers.yml" contains "run: bash .github/scripts/check-conflict-markers.sh --tracked"
    And the file ".github/scripts/check-conflict-markers.sh" has the mode "755"
    And the file ".github/hk.shared.pkl" contains 'check = "bash .github/scripts/check-conflict-markers.sh -- {{files}}"'

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "conflict-markers-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-conflict-markers.yml" does not exist
    And the file ".github/scripts/check-conflict-markers.sh" does not exist
    And the file ".github/hk.shared.pkl" does not contain "conflict-markers"

  Scenario: conflictMarkers on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "conflict-markers-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.conflictMarkers is true but options.without leaves out "conflict-markers"'
    And the file ".github/workflows/ci-conflict-markers.yml" does not exist
