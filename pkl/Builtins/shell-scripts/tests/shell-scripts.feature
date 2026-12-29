Feature: the shell-scripts builtin
  A repository's own shell scripts are linted only by a local hook, so a broken one can land with every check green. The builtin renders a
  workflow that runs ShellCheck and the bats tests, the script and the bats helper it uses, and the tasks that run both locally. The
  option is off by default (docs/workflow-layer.md#the-shell-scripts-builtin).

  Scenario: shellScripts on renders the workflow, the script, the helper and the tasks
    Given a new git repository
    And the project "shell-scripts"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-shell-scripts.yml" contains "name: Shell scripts\n"
    And the file ".github/workflows/ci-shell-scripts.yml" contains "run: mise run test:shell"
    And the file ".github/scripts/check-shell-scripts.sh" has the mode "755"
    And the file "tests/shell/test_helper.bash" contains "common_setup() {"
    And the file ".mise.toml" contains "check-shell-scripts.sh --exclude 'fixtures/**'"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "conflict-markers-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-shell-scripts.yml" does not exist
    And the file ".github/scripts/check-shell-scripts.sh" does not exist
    And the file "tests/shell/test_helper.bash" does not exist

  Scenario: shellScripts on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "shell-scripts-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.shellScripts is true but options.without leaves out "shell-scripts"'
    And the file ".github/workflows/ci-shell-scripts.yml" does not exist
