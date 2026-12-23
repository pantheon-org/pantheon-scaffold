Feature: where the config lives
  The runner finds a repository's config at `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl` in the root, when no config is
  given on the command line. Exactly one may exist (ADR-0062). The config renders the same files from each place.

  Scenario: every command finds the config at scaffold.pkl and it renders the same files, but check fails it as retired
    Given a new empty repository
    And the project "config-at-root"
    When I run "render --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "rust-toolchain.toml" contains "channel = "
    And the file ".github/scripts/hello.sh" has the mode "755"
    And the file ".scaffold/manifest.json" exists
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "scaffold.pkl is retired (ADR-0062): it belongs at .scaffold/config.pkl"
    When I run "contract --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "contract ok:"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the output contains "detached: deleted 0 file(s)"
    And the file "scaffold.pkl" exists

  @upgrade
  Scenario: upgrade reads the pins from the config at scaffold.pkl
    Given I write 'amends "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/Config.pkl"\n' to the file "scaffold.pkl"
    And I write '[tools]\n"github:pantheon-org/pantheon-scaffold" = "0.1.0"\n' to the file ".mise.toml"
    When I run "upgrade 0.1.0 --root <repo>"
    Then the exit code is 1
    And the error contains "already at 0.1.0"

  Scenario: init and migrate refuse a root that already has a config at scaffold.pkl
    Given a new empty repository
    And I write "mine\n" to the file "scaffold.pkl"
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains "scaffold.pkl already exists"
    And the file "mise.toml" does not exist
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains "scaffold.pkl already exists"
    And the file "scaffold.pkl" has the content "mine\n"

  Scenario: every command finds the config at .scaffold.pkl, and it renders the same files
    Given a new empty repository
    And the project "config-dot-scaffold"
    When I run "render --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "rust-toolchain.toml" contains "channel = "
    And the file ".github/scripts/hello.sh" has the mode "755"
    And the file ".scaffold/manifest.json" exists
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    When I run "contract --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "contract ok:"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the output contains "detached: deleted 0 file(s)"
    And the file ".scaffold.pkl" exists

  @upgrade
  Scenario: upgrade reads the pins from the config at .scaffold.pkl
    Given I write 'amends "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/Config.pkl"\n' to the file ".scaffold.pkl"
    And I write '[tools]\n"github:pantheon-org/pantheon-scaffold" = "0.1.0"\n' to the file ".mise.toml"
    When I run "upgrade 0.1.0 --root <repo>"
    Then the exit code is 1
    And the error contains "already at 0.1.0"

  Scenario: init and migrate refuse a root that already has a config at .scaffold.pkl
    Given a new empty repository
    And I write "mine\n" to the file ".scaffold.pkl"
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains ".scaffold.pkl already exists"
    And the file "mise.toml" does not exist
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains ".scaffold.pkl already exists"
    And the file ".scaffold.pkl" has the content "mine\n"

  Scenario: every command finds the config at .scaffold/config.pkl, and it renders the same files
    Given a new empty repository
    And the project "config-in-scaffold-dir"
    When I run "render --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "rust-toolchain.toml" contains "channel = "
    And the file ".github/scripts/hello.sh" has the mode "755"
    And the file ".scaffold/manifest.json" exists
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    When I run "contract --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "contract ok:"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok"
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the output contains "detached: deleted 0 file(s)"
    And the file ".scaffold/config.pkl" exists

  @upgrade
  Scenario: upgrade reads the pins from the config at .scaffold/config.pkl
    Given I write 'amends "package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0#/Config.pkl"\n' to the file ".scaffold/config.pkl"
    And I write '[tools]\n"github:pantheon-org/pantheon-scaffold" = "0.1.0"\n' to the file ".mise.toml"
    When I run "upgrade 0.1.0 --root <repo>"
    Then the exit code is 1
    And the error contains "already at 0.1.0"

  Scenario: init and migrate refuse a root that already has a config at .scaffold/config.pkl
    Given a new empty repository
    And I write "mine\n" to the file ".scaffold/config.pkl"
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains ".scaffold/config.pkl already exists"
    And the file "mise.toml" does not exist
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains ".scaffold/config.pkl already exists"
    And the file ".scaffold/config.pkl" has the content "mine\n"

  Scenario: two configs are an error naming both, and nothing is written
    Given a new empty repository
    And the project "config-at-root"
    And I write "x\n" to the file ".scaffold/config.pkl"
    When I run "render --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "scaffold.pkl and .scaffold/config.pkl are all scaffold configs: keep one and delete the others"
    And the file ".scaffold/manifest.json" does not exist
    When I run "upgrade 0.1.0 --root <repo>"
    Then the exit code is 1
    And the error contains "scaffold.pkl and .scaffold/config.pkl are all scaffold configs"

  Scenario: a config given on the command line is used even when another one exists
    Given a new empty repository
    And the project "config-in-scaffold-dir"
    And I write "x\n" to the file ".scaffold.pkl"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file "rust-toolchain.toml" exists

  Scenario: a root with no config names the three places
    Given a new empty repository
    When I run "check --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "there is no scaffold config here (scaffold.pkl, .scaffold.pkl or .scaffold/config.pkl)"
