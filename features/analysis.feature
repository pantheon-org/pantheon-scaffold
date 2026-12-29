Feature: the merged analysis workflow
  zizmor, agnix, aislop, plumber and ctxharness are the jobs of one workflow, `scan-analysis.yml`, by default. `options.workflowLayout["analysis"] =
  "separate"` renders one workflow for each instead. `options.without` still switches each tool off, by the tool's name. A render moves the
  separate files it wrote before; one edited by hand is kept and warned about. The scenarios start from small projects in features/projects,
  copied into a git repository (docs/workflow-layer.md).

  Scenario: by default the tools are the jobs of one workflow
    Given a new git repository
    And the project "without-none"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" contains "name: ctxharness\n"
    And the file ".github/workflows/scan-zizmor.yml" does not exist
    And the file ".github/workflows/scan-plumber.yml" does not exist
    And the file ".github/workflows/ci-agent-docs.yml" does not exist

  Scenario: separate, each tool keeps its own workflow
    Given a new git repository
    And the project "layout-separate"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-zizmor.yml" exists
    And the file ".github/workflows/scan-agnix.yml" exists
    And the file ".github/workflows/scan-aislop.yml" exists
    And the file ".github/workflows/scan-plumber.yml" exists
    And the file ".github/workflows/ci-agent-docs.yml" exists
    And the file ".github/workflows/scan-analysis.yml" does not exist

  Scenario: merged, the four tools are the jobs of one workflow
    Given a new git repository
    And the project "analysis-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" exists
    And the file ".github/workflows/scan-zizmor.yml" does not exist
    And the file ".github/workflows/scan-agnix.yml" does not exist
    And the file ".github/workflows/scan-aislop.yml" does not exist
    And the file ".github/workflows/scan-plumber.yml" does not exist
    And the file ".github/workflows/scan-analysis.yml" contains "name: zizmor\n"
    And the file ".github/workflows/scan-analysis.yml" contains "name: agnix\n"
    And the file ".github/workflows/scan-analysis.yml" contains "name: aislop quality gate\n"
    And the file ".github/workflows/scan-analysis.yml" contains "name: Plumber Score\n"

  Scenario: merged, the workflow holds no write permission and the jobs that need one hold their own
    Given a new git repository
    And the project "analysis-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" contains "permissions:\n  contents: read\nconcurrency:"
    And the file ".github/workflows/scan-analysis.yml" contains "      issues: write\n"
    And the file ".github/workflows/scan-analysis.yml" does not contain "pull-requests: write"
    And the file ".github/workflows/scan-analysis.yml" contains "      security-events: write\n"

  Scenario: merged, plumber's schedule runs plumber alone
    Given a new git repository
    And the project "analysis-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" contains "cron: 41 3 * * 1"
    And the file ".github/workflows/scan-analysis.yml" contains "(needs.changes.outputs.code == 'true' || needs.changes.outputs.workflows == 'true' || needs.changes.outputs.skills == 'true') && (github.event_name != 'schedule')\n"
    And the file ".github/workflows/scan-analysis.yml" contains "(needs.changes.outputs.code == 'true' || needs.changes.outputs.workflows == 'true' || needs.changes.outputs.skills == 'true') && ((github.event_name != 'schedule') && (github.event_name == 'push' || github.event.pull_request.head.repo.fork == false))\n"

  Scenario: merged, a pull request cancels its own older run and no other run is cancelled
    Given a new git repository
    And the project "analysis-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" contains "group: ${{ github.workflow }}-${{ github.event_name == 'pull_request' && github.ref || github.run_id }}"
    And the file ".github/workflows/scan-analysis.yml" contains "cancel-in-progress: ${{ github.event_name == 'pull_request' }}"

  Scenario: merged, leaving a tool out removes its job and keeps the others
    Given a new git repository
    And the project "analysis-merged-without-zizmor"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" exists
    And the file ".github/workflows/scan-analysis.yml" does not contain "name: zizmor\n"
    And the file ".github/workflows/scan-analysis.yml" contains "name: agnix\n"
    And the file ".github/workflows/scan-zizmor.yml" does not exist

  Scenario: merged without plumber has no schedule and no guard
    Given a new git repository
    And the project "analysis-merged-without-plumber"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" exists
    And the file ".github/workflows/scan-analysis.yml" does not contain "schedule"
    And the file ".github/workflows/scan-analysis.yml" does not contain "!= 'schedule'"

  Scenario: merged with every tool left out renders no analysis workflow
    Given a new git repository
    And the project "analysis-merged-without-all"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" does not exist

  Scenario: merged, leaving a tool out keeps the Dependabot entry that scans the repository's own workflow
    Given a new git repository
    And the project "analysis-merged-without-zizmor"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/dependabot.yml" contains "package-ecosystem: github-actions"
    And the file ".github/dependabot.yml" contains "- .github/workflows/scan-analysis.yml"

  Scenario: switching from separate to merged deletes the four workflows and writes the new one
    Given a new git repository
    And the project "layout-separate"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And the project "analysis-merged"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-analysis.yml" exists
    And the file ".github/workflows/scan-zizmor.yml" does not exist
    And the file ".github/workflows/scan-plumber.yml" does not exist

  Scenario: a separate workflow edited by hand is kept, and render and check say it runs twice
    Given a new git repository
    And the project "layout-separate"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I write "mine\n" to the file ".github/workflows/scan-zizmor.yml"
    And I commit everything
    And the project "without-none"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/scan-zizmor.yml" has the content "mine\n"
    And the file ".github/workflows/scan-agnix.yml" does not exist
    And the error contains ".github/workflows/scan-zizmor.yml is still there, and .github/workflows/scan-analysis.yml now runs zizmor, so it runs twice"
    # The kept file is the repository's own now, so the render and the check after it agree on watching its action pins.
    And the file ".github/dependabot.yml" contains "package-ecosystem: github-actions"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "so it runs twice"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 4

  Scenario: check fails while the separate workflows are still the rendered ones
    Given a new git repository
    And the project "layout-separate"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And the project "without-none"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "so it runs twice"

  Scenario: a Preset that amends a moved workflow is told the merged workflow and the job
    Given a new git repository
    And the project "preset-moved-key"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'workflow "zizmor" is now the job "zizmor" of the workflow "analysis"'

  Scenario: a layout key that is not a recipe fails and lists the recipes
    Given a new empty repository
    And the project "analysis-bad-recipe"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains '"analyses", which is not a workflow recipe of this package version'
    And the error contains "analysis"
    And the file ".github/workflows/scan-analysis.yml" does not exist
