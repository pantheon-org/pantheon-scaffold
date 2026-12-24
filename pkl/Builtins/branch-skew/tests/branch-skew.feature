Feature: the branch-skew builtin
  CI tests a pull request merged with main; the hk pre-push hook tests the branch alone. The builtin renders a script that refuses a
  push when origin/main changed a file the branch also changes, and the pre-push step of hk.shared.pkl that runs it. It is on by
  default; leaving it out removes both (docs/workflow-layer.md#the-branch-skew-builtin).

  Scenario: the default renders the script and the pre-push step
    Given a new git repository
    And the project "branch-skew"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/check-branch-skew.sh" contains "git merge origin/main"
    And the file ".github/scripts/check-branch-skew.sh" has the mode "755"
    And the file ".scaffold/hk.shared.pkl" contains '["branch-skew"] {\n        check = "bash .github/scripts/check-branch-skew.sh"\n'

  Scenario: leaving the builtin out renders neither
    Given a new git repository
    And the project "branch-skew-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/check-branch-skew.sh" does not exist
    And the file ".scaffold/hk.shared.pkl" does not contain "branch-skew"
