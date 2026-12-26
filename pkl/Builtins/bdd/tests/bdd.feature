Feature: the bdd builtin
  A repository that opts in writes an issue's acceptance criteria as Given/When/Then scenarios and runs them as tests. The builtin
  seeds `features/` with an example and its steps, pins the runner, adds the `test:bdd` mise task and renders the `bdd` workflow that
  runs it, so a failing scenario fails the pull request. The option is off by default (#663, ADR-0057).

  Scenario: bdd on for typescript seeds the example, pins cucumber-js and renders the workflow
    Given a new git repository
    And the project "bdd-typescript"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "features/example.feature" exists
    And the file "features/step_definitions/example.steps.cjs" exists
    And the file "features/README.md" exists
    And the file "features/Cargo.toml" does not exist
    And the file ".mise.toml" contains '[tasks."test:bdd"]'
    And the file ".mise.toml" contains '"npm:@cucumber/cucumber" = '
    And the file ".github/workflows/ci-bdd.yml" contains "mise run test:bdd"
    And the file ".github/ISSUE_TEMPLATE/enhancement.yml" contains "- [ ] Given "

  Scenario: bdd on for rust seeds a standalone crate run by cargo
    Given a new git repository
    And the project "bdd-rust"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "features/Cargo.toml" contains "[workspace]"
    And the file "features/tests/bdd.rs" exists
    And the file "features/step_definitions/example.steps.cjs" does not exist
    And the file ".mise.toml" contains "cargo test --manifest-path features/Cargo.toml --test bdd"
    And the file ".mise.toml" does not contain "cucumber-js"
    And the file ".github/workflows/ci-bdd.yml" exists

  Scenario: a features/ file the repository already has is kept
    Given a new git repository
    And the project "bdd-typescript"
    And I write "# Our own scenarios\n" to the file "features/README.md"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "features/README.md" has the content "# Our own scenarios\n"
    And the file "features/example.feature" exists

  Scenario: without the option nothing is rendered
    Given a new git repository
    And the project "bdd-off"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "features/example.feature" does not exist
    And the file ".github/workflows/ci-bdd.yml" does not exist
    And the file ".mise.toml" does not contain "test:bdd"
    And the file ".github/ISSUE_TEMPLATE/enhancement.yml" does not contain "Given "
