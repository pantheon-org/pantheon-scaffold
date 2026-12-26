Feature: the Plumber findings issue and pull request comment
  The Plumber gate blocks only a Critical finding; the High, Medium and Low findings stay in the Security tab, where nobody
  reads them during review. `options.plumberComments` (on by default) shows them in one rolling issue for what is on main and
  in one comment on each pull request from the same repository (docs/workflow-layer.md).

  Scenario: by default the job may write issues, only reads pull requests, and the two scripts are rendered
    Given a new git repository
    And the project "plumber-comments"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-plumber.yml" contains "      issues: write\n"
    And the file ".github/workflows/scan-plumber.yml" contains "      pull-requests: read\n"
    And the file ".github/workflows/scan-plumber.yml" contains "run: bash .github/scripts/plumber-file-issues.sh results.json\n"
    And the file ".github/workflows/scan-plumber.yml" contains "run: bash .github/scripts/plumber-assemble-comment.sh results.json\n"
    And the file ".github/scripts/plumber-file-issues.sh" has the mode "755"
    And the file ".github/scripts/plumber-assemble-comment.sh" has the mode "755"

  Scenario: with the option off the job and the files are what they were
    Given a new git repository
    And the project "plumber-comments-off"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-plumber.yml" does not contain "issues: write"
    And the file ".github/workflows/scan-plumber.yml" does not contain "pull-requests: write"
    And the file ".github/scripts/plumber-file-issues.sh" does not exist
    And the file ".github/scripts/plumber-assemble-comment.sh" does not exist
