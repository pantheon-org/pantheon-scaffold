Feature: the pr-conflict-label builtin
  GitHub's pull request list does not show a merge conflict. The builtin renders a workflow that adds a `conflict` label to every open pull
  request that cannot merge and removes it from one that can, the script it runs, and the label line that `sync-labels` creates. It is on by
  default; leaving it out removes all three (docs/workflow-layer.md#the-pr-conflict-label-builtin).

  Scenario: the default renders the workflow, the script and the label
    Given a new git repository
    And the project "pr-conflict-label"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/pr-conflict-label.yml" contains "name: Label conflicting PRs\n"
    And the file ".github/workflows/pr-conflict-label.yml" contains "bash .github/scripts/label-conflicts.sh\n"
    And the file ".github/scripts/label-conflicts.sh" has the mode "755"
    And the file ".github/labels.txt" contains "conflict|b60205|"

  Scenario: leaving the builtin out renders none of them
    Given a new git repository
    And the project "pr-conflict-label-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/pr-conflict-label.yml" does not exist
    And the file ".github/scripts/label-conflicts.sh" does not exist
    And the file ".github/labels.txt" does not contain "conflict"
