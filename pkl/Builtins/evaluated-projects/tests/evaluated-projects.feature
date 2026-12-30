Feature: the evaluated-projects builtin
  An evaluation of an outside project is written once, and nothing says when the project has changed since. The builtin renders a workflow
  and a script that list the changed ones in one issue, four times a year. The option is off by default, because it writes to the tracker
  (docs/workflow-layer.md#the-evaluated-projects-builtin).

  Scenario: evaluatedProjects on renders the workflow and the script
    Given a new git repository
    And the project "evaluated-projects"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-evaluated-projects.yml" contains "run: bash .github/scripts/evaluated-projects.sh"
    And the file ".github/scripts/evaluated-projects.sh" has the mode "755"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "conflict-markers-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-evaluated-projects.yml" does not exist
    And the file ".github/scripts/evaluated-projects.sh" does not exist

  Scenario: evaluatedProjects on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "evaluated-projects-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.evaluatedProjects is true but options.without leaves out "evaluated-projects"'
    And the file ".github/workflows/repo-evaluated-projects.yml" does not exist
