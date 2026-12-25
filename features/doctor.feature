Feature: doctor
  `doctor` reports whether a `scaffold.pkl` is valid and internally consistent, without rendering it (docs/doctor.md). It is read-only,
  it never compares the config with the files on disk (that is `check`, exit 4), and it adds no rule of its own: the problems it names are
  the package's own error messages.

  Scenario: a valid config is reported with its options, what it leaves out and what it would render
    Given a new empty repository
    And the project "without-plumber"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    And the output contains "ecosystem: rust"
    And the output contains "plumber (without)"
    And the output contains "would render"

  Scenario: doctor writes nothing
    Given a new empty repository
    And the project "without-plumber"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" does not exist
    And the file ".scaffold/manifest.json" does not exist

  Scenario: a builtin that the ecosystem leaves out is reported as the ecosystem's
    Given a new empty repository
    And the project "testing-merged-typescript"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "ecosystem: typescript"
    And the output contains "cargo-deny (ecosystem)"

  Scenario: the config path may be given instead of read from the root
    Given a new empty repository
    And the project "without-plumber"
    When I run "doctor <repo>/.scaffold/config.pkl --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"

  Scenario: an invalid option is a problem in the package's own words, with exit 1
    Given a new empty repository
    And the project "plumber-gate-bad"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the output contains "doctor found a problem"
    And the output contains "options.plumberMinPoints is 101"
    And the output contains "from 0 to 100"

  Scenario: a missing option name is reported with the way out
    Given a new empty repository
    And the project "doctor-no-toolchain"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the output contains "options.toolchain is required"
    And the output contains "set ecosystem"

  Scenario: a config that has drifted from the files on disk is still valid
    Given a new git repository
    And the project "without-plumber"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I write "mine\n" to the file ".github/workflows/ci-rust.yml"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"

  Scenario: --json prints the whole report, with every file
    Given a new empty repository
    And the project "without-plumber"
    When I run "doctor --root <repo> --json --allow-local-package <package>"
    Then the exit code is 0
    And the output contains '"valid":true'
    And the output contains '"ecosystem":"rust"'
    And the output contains '"path":".github/workflows/ci-testing.yml"'
    And the output contains '"name":"plumber","reason":"without"'

  Scenario: --json for an invalid config says so and keeps the exit code
    Given a new empty repository
    And the project "plumber-gate-bad"
    When I run "doctor --root <repo> --json --allow-local-package <package>"
    Then the exit code is 1
    And the output contains '"valid":false'
    And the output contains "options.plumberMinPoints is 101"

  Scenario: a config that does not exist is an error
    Given a new empty repository
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "scaffold.pkl"

  Scenario: a required check in a path-filtered workflow is a warning naming the file and the option
    Given a new empty repository
    And the project "doctor-required-filtered"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    And the output contains 'warning: required check "Build, test, lint" in .github/rulesets/protect-main.json comes from .github/workflows/rust-ci.yml'
    And the output contains 'options.alwaysRun { "rust-ci" }'
