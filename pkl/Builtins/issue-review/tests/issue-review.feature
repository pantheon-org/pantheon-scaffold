Feature: the issue-review builtin
  A repository that opts in reviews each new issue and sets its Readiness field (#684, ADR-0060). The builtin renders the
  workflow, its three scripts and the review checklist, and adds the `needs-human` label to the labels file. With
  `backlogReadiness`, the backlog page ranks only Ready issues. The option is off by default, because it sends issue text to a
  model provider and writes to the tracker (docs/workflow-layer.md).

  Scenario: issueReview on renders the workflow, the scripts, the checklist and the label
    Given a new git repository
    And the project "issue-review"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-issue-review.yml" exists
    And the file ".github/scripts/issue-review-prompt.sh" exists
    And the file ".github/scripts/issue-review-model.sh" exists
    And the file ".github/scripts/issue-review-apply.sh" exists
    And the file ".github/issue-review-checklist.md" exists
    And the file ".github/workflows/repo-issue-review.yml" contains "FIELD_ID: '51745934'\n"
    And the file ".github/labels.txt" contains "needs-human|"

  Scenario: backlogReadiness gates the published backlog page
    Given a new git repository
    And the project "issue-review"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-backlog-issue.yml" contains "run: mise x -- pantheon-scaffold backlog publish --readiness 'Readiness'\n"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "actions-lock-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-issue-review.yml" does not exist
    And the file ".github/scripts/issue-review-apply.sh" does not exist

  Scenario: issueReview set while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "issue-review-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.issueReview is set but options.without leaves out "issue-review"'
    And the file ".github/workflows/repo-issue-review.yml" does not exist
