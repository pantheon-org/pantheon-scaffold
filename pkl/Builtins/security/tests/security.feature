Feature: the security builtin
  `SECURITY.md` is seeded once and is then the repository's. Up to 0.12 a Rust library was seeded with the text of the agentic harness
  dev kit, which names that repository's two crates (#997). `render` replaces a copy nobody edited, and `check` and `render` warn about
  any other copy that names them. The dev kit has the crates, so its copy is left alone (ADR-0094).

  Scenario: a new Rust library gets a text that names no crate of another repository
    Given a new git repository
    And the project "security-library"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "seed      SECURITY.md"
    And the file "SECURITY.md" contains "- The source code of this repository."
    And the file "SECURITY.md" does not contain "pahdk"

  Scenario: render replaces the old text where the crates are absent, also under --strict
    Given a new git repository
    And the project "security-library-old-text"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --dry-run"
    Then the exit code is 0
    And the output contains "update    SECURITY.md"
    And the file "SECURITY.md" contains "pahdk-core"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the output contains "update    SECURITY.md"
    And the error does not contain "SECURITY.md"
    And the file "SECURITY.md" does not contain "pahdk"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0

  Scenario: check warns about the old text, and fails under --strict
    Given a new git repository
    And the project "security-library"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And the project "security-library-old-text"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: SECURITY.md line 37 names `pahdk-core` and `pahdk-install` under crates/"
    And the error contains "Run `pantheon-scaffold render`"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 4
    And the error contains "error: --strict: SECURITY.md names crates this repository does not have"

  Scenario: an edited copy is kept, and the person is told what to correct
    Given a new git repository
    And the project "security-library"
    And I write "# Policy\n\n- The `pahdk-core` crate under `crates/`.\n- Ours.\n" to the file "SECURITY.md"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "seed-kept SECURITY.md"
    And the error contains "warning: SECURITY.md line 3 names `pahdk-core` under crates/"
    And the error contains "Correct the text there"
    And the file "SECURITY.md" contains "- Ours."
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 3

  Scenario: the repository that has the crates keeps its text and is told nothing
    Given a new git repository
    And the project "security-library-old-text"
    And I write "" to the file "crates/pahdk-core/Cargo.toml"
    And I write "" to the file "crates/pahdk-install/Cargo.toml"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "seed-kept SECURITY.md"
    And the error does not contain "SECURITY.md"
    And the file "SECURITY.md" contains "pahdk-core"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
