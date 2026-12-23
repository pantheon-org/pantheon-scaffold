Feature: render moves a retired layout to .scaffold
  A consumer's root `scaffold.pkl` and root `presets/` are retired (ADR-0062). `render` moves them to `.scaffold/config.pkl` and
  `.scaffold/presets/` with `git mv`, from a clean git tree, before it evaluates the config, and writes the manifest at
  `.scaffold/manifest.json`. The package's own repository is left alone (ADR-0064).

  Scenario: render moves the retired config and Presets, renders the same files, and check then passes
    Given a new git repository
    And the project "layout-retired"
    And I commit everything
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "move      scaffold.pkl -> .scaffold/config.pkl"
    And the output contains "move      presets -> .scaffold/presets"
    And the file "scaffold.pkl" does not exist
    And the file "presets/ci.pkl" does not exist
    And the file ".scaffold/config.pkl" contains 'import "presets/ci.pkl" as ci'
    And the file ".scaffold/presets/ci.pkl" exists
    And the file ".github/workflows/rust-ci.yml" contains "timeout-minutes: 30"
    And the file ".scaffold/manifest.json" exists
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 0

  Scenario: a dry run lists the moves and moves nothing
    Given a new git repository
    And the project "layout-retired"
    And I commit everything
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package> --dry-run"
    Then the exit code is 0
    And the output contains "move      scaffold.pkl -> .scaffold/config.pkl"
    And the file "scaffold.pkl" exists
    And the file ".scaffold/config.pkl" does not exist

  Scenario: a retired Presets folder beside the new one is refused, naming both, and nothing is written
    Given a new git repository
    And the project "layout-retired"
    And I write "function other(base) = base\n" to the file ".scaffold/presets/other.pkl"
    And I commit everything
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 3
    And the error contains "presets/ and .scaffold/presets/ both exist"
    And the file "scaffold.pkl" exists
    And the file ".scaffold/manifest.json" does not exist

  Scenario: a tree with uncommitted changes is not moved, and render says why
    Given a new git repository
    And the project "layout-retired"
    And I commit everything
    And I write "// edited\n" to the file "notes.pkl"
    And I write "function rustCi(base) = base\n" to the file "presets/ci.pkl"
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the error contains "warning: the retired layout was not moved"
    And the file "scaffold.pkl" exists
    And the file ".scaffold/config.pkl" does not exist

  Scenario: the package's own repository keeps its layout and its manifest
    Given a new git repository
    And the project "layout-own-package"
    And I commit everything
    When I run "render <repo>/scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output does not contain "move "
    And the file "scaffold.pkl" exists
    And the file "presets/ci.pkl" exists
    And the file ".pkl-gen/manifest.json" exists
    And the file ".scaffold/manifest.json" does not exist
