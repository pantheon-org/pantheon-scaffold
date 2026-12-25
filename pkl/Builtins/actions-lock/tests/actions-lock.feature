Feature: the actions-lock builtin
  A repository that locks its actions with `gh actions-lock` keeps `.github/workflows/actions.lock`. The builtin renders the job
  that verifies the lock, and a step of the consumer upgrade workflow that regenerates it with `--no-narrow`, so the commit pins
  the scaffold renders stay as they are. The option is off by default (docs/workflow-layer.md).

  Scenario: actionsLock on renders the verify workflow and the upgrade step
    Given a new git repository
    And the project "actions-lock"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-actions-lock.yml" exists
    And the file ".github/workflows/ci-actions-lock.yml" contains "name: Verify actions.lock\n"
    And the file ".github/workflows/ci-actions-lock.yml" contains " # verify/v"
    And the file ".github/workflows/repo-upgrade-scaffold.yml" contains "name: Regenerate actions.lock\n"
    And the file ".github/workflows/repo-upgrade-scaffold.yml" contains "args: --no-narrow\n"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "actions-lock-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-actions-lock.yml" does not exist
    And the file ".github/workflows/repo-upgrade-scaffold.yml" does not contain "gh-actions-lock"

  Scenario: actionsLock on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "actions-lock-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.actionsLock is true but options.without leaves out "actions-lock"'
    And the file ".github/workflows/ci-actions-lock.yml" does not exist
