Feature: the release dry run of a repository with a binary
  The release-please pull request builds every cargo-dist target before it is merged, so a build that breaks turns that pull request red
  before the tag exists and a version is burned. The workflow takes its matrix from `dist plan`, the same one the generated release.yml
  builds from, so a target added to dist-workspace.toml is built with no change to the workflow. It runs the job on the release-please
  pull request only and publishes nothing (ADR-0056). It is on with `binary`, and `options.releaseDryRun = false` leaves it out.

  Scenario: a repository with a binary gets the workflow
    Given a new git repository
    And the project "release-dry-run"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/release-dry-run.yml" contains "name: 'Release: Dry run'\n"
    And the file ".github/workflows/release-dry-run.yml" contains "if: startsWith(github.head_ref, 'release-please--')\n"
    And the file ".github/workflows/release-dry-run.yml" contains "dist plan --output-format=json"
    And the file ".github/workflows/release-dry-run.yml" contains "matrix: ${{ fromJson(needs.plan.outputs.matrix) }}\n"

  Scenario: the dry run publishes, attests and tags nothing
    Given a new git repository
    And the project "release-dry-run"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/release-dry-run.yml" contains "permissions:\n  contents: read\n"
    And the file ".github/workflows/release-dry-run.yml" does not contain "id-token"
    And the file ".github/workflows/release-dry-run.yml" does not contain "attest-build-provenance"
    And the file ".github/workflows/release-dry-run.yml" does not contain "upload-artifact"
    And the file ".github/workflows/release-dry-run.yml" does not contain "gh release"

  Scenario: check fails when the workflow is edited by hand
    Given a new git repository
    And the project "release-dry-run"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I write "name: edited\n" to the file ".github/workflows/release-dry-run.yml"
    And I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains ".github/workflows/release-dry-run.yml: different"

  Scenario: releaseDryRun = false leaves the workflow out
    Given a new git repository
    And the project "release-dry-run-off"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/release-dry-run.yml" does not exist
    And the file ".github/workflows/release-dist-check.yml" exists

  Scenario: a repository without a binary has no dry run
    Given a new git repository
    And the project "release-dry-run-no-binary"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/release-dry-run.yml" does not exist
