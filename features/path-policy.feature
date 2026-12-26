Feature: changed-path policy of the rendered workflows
  Required checks stay triggered on every pull request and gate their jobs at the job level on the categories the
  changed-paths classifier writes, so a skipped job still reports. A documentation-only change runs no compiling,
  scanning or rendering job; a pkl-only change runs the package gates. `options.alwaysRun` turns a policy off
  (issue #206, docs/workflow-layer.md).

  Scenario: the default render gates required jobs instead of filtering the workflow trigger
    Given a new git repository
    And the project "path-policy"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/changed-paths.sh" exists
    And the file ".github/workflows/ci-rust.yml" contains "  changes:\n"
    And the file ".github/workflows/ci-rust.yml" contains "    if: needs.changes.outputs.rust == 'true' || needs.changes.outputs.deps == 'true'\n"
    And the file ".github/workflows/scan-aislop.yml" contains "    if: needs.changes.outputs.code == 'true'\n"
    And the file ".github/workflows/ci-commit-types.yml" contains "    paths:\n"
    And the file ".github/workflows/pr-conventional-commits.yml" contains "Runs on every change:"

  Scenario: a documentation-only change sets docs and skips every compiling or scanning category
    Given a new git repository
    And the project "path-policy"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And I write "# notes\n" to the file "docs/page.md"
    And I commit everything
    When I run the changed-path classifier against the previous commit
    Then the file ".classifier-output" contains "docs=true\n"
    And the file ".classifier-output" contains "code=false\n"
    And the file ".classifier-output" contains "rust=false\n"
    And the file ".classifier-output" contains "workflows=false\n"

  Scenario: a pkl-only change sets pkl and the package gates and skips Rust
    Given a new git repository
    And the project "path-policy"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    And I write "// changed\n" to the file "pkl/Config.pkl"
    And I commit everything
    When I run the changed-path classifier against the previous commit
    Then the file ".classifier-output" contains "pkl=true\n"
    And the file ".classifier-output" contains "code=true\n"
    And the file ".classifier-output" contains "rust=false\n"
    And the file ".classifier-output" contains "docs=false\n"

  Scenario: alwaysRun removes the job gating and the merged recipe loses its classifier
    Given a new git repository
    And the project "path-policy-always-run"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" does not contain "Changed paths"
    And the file ".github/workflows/ci-rust.yml" does not contain "needs.changes"
    And the file ".github/workflows/scan-analysis.yml" does not contain "Changed paths"
