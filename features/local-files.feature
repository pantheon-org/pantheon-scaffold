@rust-only
Feature: a repository gives a reason for each workflow and script of its own (options.localFiles, ADR-0100)

  Background:
    Given a new git repository
    And I write 'name: Own\non: pull_request\njobs:\n  own:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hello\n' to the file ".github/workflows/own.yml"
    When I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0

  Scenario: a repository that does not set the option is asked for nothing
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error does not contain "localFiles"

  Scenario: a repository that sets the option is stopped on a file with no reason, and told what to do
    Given I write 'amends "config.pkl"\noptions { localFiles {} }\n' to the file ".scaffold/declared.pkl"
    When I commit everything
    And I run "check <repo>/.scaffold/declared.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "error: .github/workflows/own.yml is not rendered by the scaffold, and localFiles gives no reason for it"
    And the error contains "docs/adopting.md#local-files"
    And the error contains "https://github.com/pantheon-org/pantheon-scaffold/issues/new/choose"

  Scenario: a file with a reason passes, and an entry that covers no file does not
    Given I write 'amends "config.pkl"\noptions { localFiles { [".github/workflows/own.yml"] = "only this repository says hello" } }\n' to the file ".scaffold/declared.pkl"
    When I commit everything
    And I run "check <repo>/.scaffold/declared.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    When I write 'amends "config.pkl"\noptions { localFiles { [".github/workflows/own.yml"] = "only this repository says hello"; [".github/scripts/gone.sh"] = "gone" } }\n' to the file ".scaffold/declared.pkl"
    And I run "check <repo>/.scaffold/declared.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "error: localFiles names .github/scripts/gone.sh, but no tracked file"
    And the error does not contain "own.yml"
