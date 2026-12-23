Feature: the pr-issue builtin
  A pull request names the issue it serves and fills in the pull request template. GitHub has no ruleset rule for a linked issue, so the gate is a job that fails and
  `.github/rulesets/protect-main.json` requires as `Pull Request Issue`; the local half is the branch name, which the `hk`
  pre-push hook checks. The option is off by default, so a consumer that does not opt in gets no workflow, no script and no
  hook step (docs/workflow-layer.md). The template check is a second step of the same job, on unless `options.prTemplate` is `off`; the Refs rule of the issue step is set by `options.prIssueRefs`.

  Scenario: prIssue on renders the gate and its scripts
    Given a new git repository
    And the project "pr-issue"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/pr-issue.yml" exists
    And the file ".github/workflows/pr-issue.yml" contains "name: Pull Request Issue\n"
    And the file ".github/workflows/pr-issue.yml" contains "bash .github/scripts/check-pr-issue.sh\n"
    And the file ".github/workflows/pr-issue.yml" contains "${{ github.event.pull_request.body }}"
    And the file ".github/workflows/pr-issue.yml" contains "bash .github/scripts/check-pr-template.sh\n"
    And the file ".github/workflows/pr-issue.yml" contains "PR_TEMPLATE_MODE: enforce"
    And the file ".github/workflows/pr-issue.yml" contains "PR_ISSUE_REFS_MODE: enforce"
    And the file ".github/workflows/pr-issue.yml" contains "issues: read"
    And the file ".github/scripts/check-pr-issue.sh" exists
    And the file ".github/scripts/check-pr-template.sh" exists
    And the file ".github/scripts/check-branch-issue.sh" exists

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "pr-issue-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/pr-issue.yml" does not exist
    And the file ".github/scripts/check-pr-issue.sh" does not exist
    And the file ".github/scripts/check-pr-template.sh" does not exist
    And the file ".github/scripts/check-branch-issue.sh" does not exist

  Scenario: prIssue on while the builtin is left out fails and names both options
    Given a new empty repository
    And the project "pr-issue-left-out"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.prIssue is true but options.without leaves out "pr-issue"'
    And the file ".github/workflows/pr-issue.yml" does not exist

  Scenario: prTemplate set while prIssue is off fails and names both options
    Given a new empty repository
    And the project "pr-template-without-pr-issue"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.prTemplate is "warn" but options.prIssue is false'
    And the file ".github/workflows/pr-issue.yml" does not exist

  Scenario: prIssueRefs set while prIssue is off fails and names both options
    Given a new empty repository
    And the project "pr-issue-refs-without-pr-issue"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'options.prIssueRefs is "warn" but options.prIssue is false'
    And the file ".github/workflows/pr-issue.yml" does not exist
