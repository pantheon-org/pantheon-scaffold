Feature: the mise-ci builtin
  A repository whose gates are mise tasks lists them in `options.miseTasks`. `Builtins.standardWorkflows` then renders
  `.github/workflows/ci-mise.yml`, one job for each task and named after it, so a ruleset can require each check by
  name. The job installs the pinned tools with mise, runs the install task when `options.miseInstallTask` is set, and
  runs its task. A task flagged `token` gets the job token as `GH_TOKEN`; a task flagged `pullRequest` runs on pull
  requests only, against the base branch, with the whole history. Any ecosystem can use it (docs/workflow-layer.md).

  Scenario: one job per task, named after the task
    Given a new git repository
    And the project "mise-ci"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-mise.yml" exists
    And the file ".github/workflows/ci-mise.yml" contains "  lint:\n"
    And the file ".github/workflows/ci-mise.yml" contains "  test:\n"
    And the file ".github/workflows/ci-mise.yml" contains "  mutation:\n"
    And the file ".github/workflows/ci-mise.yml" contains "name: lint\n"
    And the file ".github/workflows/ci-mise.yml" contains "name: test\n"
    And the file ".github/workflows/ci-mise.yml" contains "name: mutation\n"
    And the file ".github/workflows/ci-mise.yml" contains "MISE_TRUSTED_CONFIG_PATHS: ${{ github.workspace }}\n"
    And the file ".github/workflows/ci-mise.yml" contains 'mise run "$INSTALL_TASK"'
    And the file ".github/workflows/ci-mise.yml" contains 'mise run "$TASK"'

  Scenario: no task renders no workflow
    Given a new git repository
    And the project "mise-ci-no-tasks"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-mise.yml" does not exist

  Scenario: a pull-request-only task runs against the base branch with the whole history
    Given a new git repository
    And the project "mise-ci"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-mise.yml" contains "if: github.event_name == 'pull_request'\n"
    And the file ".github/workflows/ci-mise.yml" contains "fetch-depth: 0\n"
    And the file ".github/workflows/ci-mise.yml" contains 'mise run "$TASK" "origin/$BASE_REF"'
    And the file ".github/workflows/ci-mise.yml" contains "BASE_REF: ${{ github.base_ref }}"

  Scenario: only a task flagged token gets it
    Given a new git repository
    And the project "mise-ci"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-mise.yml" contains "GH_TOKEN: ${{ github.token }}\n"
    And the file ".github/workflows/ci-mise.yml" contains "GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}\n"

  Scenario: a task name that is not a job id fails and names the rule
    Given a new empty repository
    And the project "mise-ci-bad-name"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'the task name "test:unit"'
    And the error contains "not a GitHub job id"
    And the file ".github/workflows/ci-mise.yml" does not exist

  Scenario: tasks configured while the builtin is left out fail and name both options
    Given a new empty repository
    And the project "mise-ci-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.miseTasks is set but options.without leaves out "mise-ci"'
    And the file ".github/workflows/ci-mise.yml" does not exist
