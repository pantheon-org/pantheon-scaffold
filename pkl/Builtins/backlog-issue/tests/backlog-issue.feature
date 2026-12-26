Feature: the backlog-issue builtin
  A repository that opts in keeps its backlog order in one pinned issue. The builtin renders the workflow that runs
  `pantheon-scaffold backlog publish` when an issue changes and nightly, and adds the `needs-human` label to the labels file. The
  option is off by default, because it writes to the tracker (docs/workflow-layer.md).

  Scenario: backlogIssue on renders the publish workflow and the label
    Given a new git repository
    And the project "backlog-issue"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-backlog-issue.yml" exists
    And the file ".github/workflows/repo-backlog-issue.yml" contains "run: mise x -- pantheon-scaffold backlog publish\n"
    And the file ".github/workflows/repo-backlog-issue.yml" contains "issues: write\n"
    And the file ".github/labels.txt" contains "needs-human|"

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "actions-lock-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/repo-backlog-issue.yml" does not exist
    And the file ".github/labels.txt" does not contain "needs-human"

  Scenario: backlogIssue on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "backlog-issue-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.backlogIssue is true but options.without leaves out "backlog-issue"'
    And the file ".github/workflows/repo-backlog-issue.yml" does not exist
