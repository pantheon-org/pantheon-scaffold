@rust-only
Feature: migrate
  `migrate` brings an existing repository under the scaffold. It renders the Builtins in memory for the options it is given
  (the flags of `init`) and compares each rendered file with the file already in the repository. It is a dry run unless given
  --write, and it never reads a file it does not render.

  Each file gets one class, printed as the class padded to ten columns, then the path:

    identical   same as the Builtin. A YAML file (.yml, .yaml) is compared by the YAML equality rule of `check`, so quoting,
                comments and layout do not count. Any other file must match byte for byte.
    drifted     the path is a Builtin's and the content differs. The differences follow, one per line.
    new         a Builtin file the repository does not have.
    per-repo    a file the Builtins do not render, in .github/ or at the top of the repository. Files elsewhere (src/, docs/)
                are not listed.

  They were written ahead of the command (plan task 5.2) and pass since task 5.3. The TypeScript runner has no migrate.

  # The project has a workflow of its own (ci.yml), so dependabot.yml is new: it keeps that file's action pins moving (#979).
  Scenario: migrate with no ecosystem defaults to typescript and renders no Rust files
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "per-repo   rust-toolchain.toml"
    And the output contains "new        mise.toml"
    And the output does not contain "new        .github/workflows/ci-rust.yml"
    And the output does not contain "new        .github/workflows/scan-cargo-deny.yml"
    And the output contains "new        .github/dependabot.yml"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: the dry run classifies every file and writes nothing
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem rust --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "identical  rust-toolchain.toml"
    And the output contains "identical  .github/workflows/repo-sync-labels.yml"
    And the output contains "drifted    .github/workflows/pr-conventional-commits.yml"
    And the output contains "new        mise.toml"
    And the output contains "per-repo   README.md"
    And the output contains "per-repo   .github/workflows/ci.yml"
    And the output contains "2 identical, 1 drifted, "
    And the output contains "Nothing was written."
    And the file ".scaffold/config.pkl" does not exist
    And the file "mise.toml" does not exist
    And the file ".scaffold/manifest.json" does not exist

  Scenario: the dry run prints as one JSON document
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --json"
    Then the exit code is 0
    And the output contains '"schema_version": 1'
    And the output contains '"class": "drifted"'
    And the output contains '"own_files": ['
    And the output contains '"switch_on": "set `shellScripts = true` in options"'
    And the output does not contain "Nothing was written."
    And the file ".scaffold/config.pkl" does not exist

  Scenario: a workflow that differs only in quoting, comments and layout is identical
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "identical  .github/workflows/repo-sync-labels.yml"
    And the output does not contain "drifted    .github/workflows/repo-sync-labels.yml"
    And the output contains "equal as YAML, different text: --write replaces it with the render's text"

  Scenario: a workflow with one changed value is drifted, and the difference is shown
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "drifted    .github/workflows/pr-conventional-commits.yml"
    And the output contains "what differs, yours against the scaffold's file:"
    And the output contains "timeout-minutes` is 20 in yours and 5 in the scaffold's"

  Scenario: a workflow nested too deeply is a drift entry, not a crash
    # 8,000 levels is the document on #277: 16,002 bytes of valid YAML, which used to abort the process inside the parser.
    Given the project "migrate-mixed"
    And a YAML file nested 8000 levels deep at ".github/workflows/repo-sync-labels.yml"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "drifted    .github/workflows/repo-sync-labels.yml"
    And the output contains "not valid YAML: invalid YAML: nested deeper than 128 levels"

  Scenario: a file that is not YAML is identical only when it matches byte for byte
    Given a new empty repository
    And I write '# The toolchain of this repository, for the shells and tools that go through rustup rather than mise;\n# .mise.toml pins the same version for mise. Without this file, cargo resolves whatever rustup `stable`\n# happens to be installed, which can be older than the lockfile needs.\n[toolchain]\nchannel = "1.96.1"\ncomponents = ["rustfmt", "clippy"]\n' to the file "rust-toolchain.toml"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "identical  rust-toolchain.toml"
    When I write '# The toolchain of this repository, for the shells and tools that go through rustup rather than mise;\n# .mise.toml pins the same version for mise. Without this file, cargo resolves whatever rustup `stable`\n# happens to be installed, which can be older than the lockfile needs.\n[toolchain]\nchannel   = "1.96.1"\ncomponents = ["rustfmt", "clippy"]\n' to the file "rust-toolchain.toml"
    And I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "drifted    rust-toolchain.toml"

  Scenario: a file the Builtins do not render is per-repo, and is never touched
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "per-repo   README.md"
    And the file "README.md" has the content "# Example\n"
    And the file "src/main.rs" has the content "fn main() {}\n"

  Scenario: a file outside .github and the top of the repository is not listed
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output does not contain "src/main.rs"

  Scenario: a Builtin file the repository lacks is new
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "new        mise.toml"
    And the output contains "0 identical, 0 drifted, "

  Scenario: an existing scaffold.pkl is refused and nothing is written
    Given a new empty repository
    And I write "mine\n" to the file ".scaffold/config.pkl"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 3
    And the error contains ".scaffold/config.pkl already exists"
    And the file ".scaffold/config.pkl" has the content "mine\n"

  Scenario: migrate needs a toolchain only for the Rust ecosystem
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem rust"
    Then the exit code is 2
    And the error contains "migrate needs --toolchain with --ecosystem rust, for example --toolchain 1.96.1"

  Scenario: the report is the same when it is run twice
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    And I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "2 identical, 1 drifted, "

  Scenario: --write is refused while any file is drifted, and nothing is written
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains "drifted"
    And the error contains ".github/workflows/pr-conventional-commits.yml"
    And the file ".scaffold/config.pkl" does not exist
    And the file "mise.toml" does not exist

  Scenario: after a migrate with --write, detach leaves every file in place and removes the manifest
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 0
    And the file ".scaffold/config.pkl" exists
    And the file ".scaffold/manifest.json" exists
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the file ".scaffold/manifest.json" does not exist
    And the file ".scaffold/config.pkl" exists
    And the file "mise.toml" exists

  Scenario: --write adopts an identical YAML file with the render's text, and leaves the repository's own files alone
    Given the project "migrate-adopt"
    And a new git repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 0
    And the output contains "Wrote .scaffold/config.pkl and "
    And the output contains "Next: run mise lock, then commit."
    And the file ".scaffold/config.pkl" exists
    And the file ".github/workflows/repo-sync-labels.yml" contains "# Creates the labels in .github/labels.txt"
    And the file "README.md" has the content "# Example\n"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the output contains "written 0 file(s), deleted 0"

  Scenario: --as-presets in a dry run lists the Preset each drifted file would become, and writes nothing
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --as-presets"
    Then the exit code is 0
    And the output contains "preset     presets/pr-conventional-commits.pkl  keeps .github/workflows/pr-conventional-commits.yml"
    And the output contains "           adds beyond the scaffold's file:"
    And the output contains "timeout-minutes` = 20 (the scaffold's: "
    And the output contains "file an issue (migrate-repository skill, "
    And the output contains "Nothing was written. Run again with --write to write scaffold.pkl, 1 Preset(s) and the new files."
    And the file ".scaffold/presets/pr-conventional-commits.pkl" does not exist
    And the file ".scaffold/config.pkl" does not exist

  Scenario: a drifted workflow is kept as a Preset, and check, render and detach then behave as for any Preset
    Given the project "migrate-mixed"
    And a new git repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write --as-presets"
    Then the exit code is 0
    And the output contains "Wrote .scaffold/config.pkl, 1 Preset(s) and "
    And the file ".scaffold/config.pkl" contains 'presets/pr-conventional-commits.pkl'
    And the file ".scaffold/presets/pr-conventional-commits.pkl" contains "// What differed when this was written:"
    And the file ".scaffold/presets/pr-conventional-commits.pkl" contains "timeout-minutes: 20"
    And the file ".github/workflows/pr-conventional-commits.yml" contains "timeout-minutes: 20"
    And the file ".github/workflows/repo-sync-labels.yml" contains "# Creates the labels in .github/labels.txt"
    And the file "README.md" has the content "# Example\n"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "preset presets/pr-conventional-commits.pkl"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the output contains "written 0 file(s), deleted 0"
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the file ".scaffold/manifest.json" does not exist
    And the file ".scaffold/presets/pr-conventional-commits.pkl" exists
    And the file ".github/workflows/pr-conventional-commits.yml" contains "timeout-minutes: 20"

  Scenario: a drifted file that is not YAML, and has no final newline, is kept exactly
    Given a new git repository
    And I write '[toolchain]\nchannel   = "1.96.1"' to the file "rust-toolchain.toml"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write --as-presets"
    Then the exit code is 0
    And the file "rust-toolchain.toml" has the content '[toolchain]\nchannel   = "1.96.1"'
    And the file ".scaffold/presets/rust-toolchain.pkl" exists
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0

  Scenario: a Preset never takes the name of a file already under presets/
    Given the project "migrate-mixed"
    And I write "mine\n" to the file ".scaffold/presets/pr-conventional-commits.pkl"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write --as-presets"
    Then the exit code is 0
    And the file ".scaffold/presets/pr-conventional-commits.pkl" has the content "mine\n"
    And the file ".scaffold/presets/pr-conventional-commits-2.pkl" exists
    And the file ".scaffold/config.pkl" contains 'presets/pr-conventional-commits-2.pkl'

  Scenario: --as-presets with no drift writes no Preset
    Given the project "migrate-adopt"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write --as-presets"
    Then the exit code is 0
    And the output does not contain "Preset"
    And the file ".scaffold/config.pkl" does not contain "presets"

  Scenario: the plain --write refusal names --as-presets
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains "--keep <path> keeps it as a Preset"
    And the error contains "--overwrite <path> replaces it"

  Scenario: --as-presets belongs to migrate, not to init
    Given a new empty repository
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --as-presets"
    Then the exit code is 2
    And the error contains "--as-presets belongs to migrate"

  Scenario: migrate takes the same options as init, so the dry run renders what the repository sets
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --composite-action --git-dependency-ignore pahdk-core --write"
    Then the exit code is 0
    And the file ".scaffold/config.pkl" contains "compositeAction = true"
    And the file ".github/dependabot.yml" contains "dependency-name: pahdk-core"

  # --accept-builtins (follow-up 1, docs/migrate-accept-builtins-design.md). It replaces every drifted file with the render, and
  # only in a git work tree whose tracked tree is clean, so the git diff of the adoption commit is the full record.

  Scenario: --accept-builtins in a dry run lists what it would replace, reports the git check and writes nothing
    Given the project "migrate-mixed"
    And a new git repository
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins"
    Then the exit code is 0
    And the output contains "drifted    .github/workflows/pr-conventional-commits.yml"
    And the output contains "git guard: ok, 1 file(s) to replace are tracked and the tree is clean"
    And the output contains "would replace 1 file(s)"
    And the output contains "Nothing was written."
    And the file ".scaffold/config.pkl" does not exist
    And the file "mise.toml" does not exist

  Scenario: --accept-builtins in a dry run outside git says a write would be refused
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins"
    Then the exit code is 0
    And the output contains "git guard: a write would be refused"
    And the output contains "not a git repository"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: --accept-builtins --write replaces the drifted file in a clean git tree, and only the reasons for its own files are missing
    Given the project "migrate-mixed"
    And a new git repository
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    Then the exit code is 0
    And the output contains "replaced by --accept-builtins (the git diff of the adoption commit is the full record):"
    And the output contains "  .github/workflows/pr-conventional-commits.yml"
    And the file ".scaffold/config.pkl" exists
    And the file ".scaffold/manifest.json" exists
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error does not contain "drift in"
    And the error contains "error: .github/workflows/ci.yml is not rendered by the scaffold, and localFiles gives no reason for it"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the output contains "written 0 file(s), deleted 0"

  Scenario: a second migrate on an adopted repository is still refused
    Given the project "migrate-mixed"
    And a new git repository
    And I commit everything
    And I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    Then the exit code is 3
    And the error contains ".scaffold/config.pkl already exists"

  Scenario: --accept-builtins --write is refused while the tracked tree has uncommitted changes, and nothing is written
    Given the project "migrate-mixed"
    And a new git repository
    And I commit everything
    And I write "# edited\n" to the file "README.md"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    Then the exit code is 3
    And the error contains "not clean"
    And the file ".scaffold/config.pkl" does not exist
    And the file "mise.toml" does not exist
    And the file ".scaffold/manifest.json" does not exist

  Scenario: --accept-builtins --write is refused for a drifted file git does not track, and nothing is written
    Given the project "migrate-mixed"
    And a new git repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    Then the exit code is 3
    And the error contains ".github/workflows/pr-conventional-commits.yml: not tracked by git"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: --accept-builtins --write is refused outside a git repository, and nothing is written
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --write"
    Then the exit code is 3
    And the error contains "not a git repository"
    And the file ".scaffold/config.pkl" does not exist
    And the file "mise.toml" does not exist

  Scenario: --accept-builtins cannot be combined with --as-presets
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --as-presets"
    Then the exit code is 2
    And the error contains "--accept-builtins cannot be used with --as-presets"

  Scenario: --accept-builtins belongs to migrate, not to init
    Given a new empty repository
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins"
    Then the exit code is 2
    And the error contains "--accept-builtins belongs to migrate"

  Scenario: --accept-builtins with nothing drifted replaces nothing
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins"
    Then the exit code is 0
    And the output contains "no file has drifted, so --accept-builtins replaces nothing"

  Scenario: the --write refusal and the dry-run summary both name --accept-builtins
    Given the project "migrate-mixed"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the output contains "--accept-builtins"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 3
    And the error contains "--accept-builtins"
    And the error contains "--keep <path> keeps it as a Preset"
    And the error contains "--overwrite <path> replaces it"

  # A choice per drifted file (issue 438). --keep and --overwrite name one file each; --as-presets and --accept-builtins stand for
  # the drifted files nobody named. A drifted file with no choice refuses --write, and every drifted file is explained in words.

  Scenario: a drifted file is explained in words, with what each choice does to it
    Given the project "migrate-two-drifted"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "drifted    rust-toolchain.toml"
    And the output contains "yours has the line `channel = "
    And the output contains "`, which the scaffold's file does not; an overwrite removes it"
    And the output contains "the scaffold's file has the line `channel = "
    And the output contains "`, which yours does not"
    And the output contains "--keep rust-toolchain.toml: your file stays, as a Preset, and no longer follows the scaffold"
    And the output contains "--overwrite rust-toolchain.toml: the scaffold's file replaces yours; git must hold yours"

  Scenario: one file kept and one overwritten, each by its own flag, leaves only the reasons for its own files missing
    Given the project "migrate-two-drifted"
    And a new git repository
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --keep rust-toolchain.toml --overwrite .github/workflows/pr-conventional-commits.yml --write"
    Then the exit code is 0
    And the output contains "preset     presets/rust-toolchain.pkl  keeps rust-toolchain.toml"
    And the output does not contain "preset     presets/pr-conventional-commits.pkl"
    And the output contains "  .github/workflows/pr-conventional-commits.yml"
    And the file "rust-toolchain.toml" contains "1.90.0"
    And the file ".github/workflows/pr-conventional-commits.yml" does not contain "timeout-minutes: 20"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error does not contain "drift in"
    And the error contains "error: .github/workflows/ci.yml is not rendered by the scaffold, and localFiles gives no reason for it"

  Scenario: a file named by a flag takes its choice, and the bulk flag covers the others
    Given the project "migrate-two-drifted"
    And a new git repository
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --accept-builtins --keep rust-toolchain.toml"
    Then the exit code is 0
    And the output contains "would replace 1 file(s)"
    And the output contains "preset     presets/rust-toolchain.pkl  keeps rust-toolchain.toml"

  Scenario: --write is refused for a drifted file nobody chose for, and nothing is written
    Given the project "migrate-two-drifted"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --keep rust-toolchain.toml --write"
    Then the exit code is 3
    And the error contains "1 drifted file(s) have no choice"
    And the error contains "  .github/workflows/pr-conventional-commits.yml"
    And the file ".scaffold/config.pkl" does not exist
    And the file ".scaffold/presets/rust-toolchain.pkl" does not exist

  Scenario: a choice for a file that has not drifted, or named twice, is a usage error
    Given the project "migrate-two-drifted"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --keep .github/workflows/repo-sync-labels.yml"
    Then the exit code is 2
    And the error contains "--keep .github/workflows/repo-sync-labels.yml: that file has not drifted"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --keep rust-toolchain.toml --overwrite rust-toolchain.toml"
    Then the exit code is 2
    And the error contains "rust-toolchain.toml is named by both --keep and --overwrite"

  Scenario: --keep and --overwrite belong to migrate, not to init
    Given a new empty repository
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --keep rust-toolchain.toml"
    Then the exit code is 2
    And the error contains "--keep and --overwrite belong to migrate"

  Scenario: --features all is written to the config by migrate and reaches the Rust CI workflow
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --features all --write"
    Then the exit code is 0
    And the file ".scaffold/config.pkl" contains 'features = "all"'
    And the file ".github/workflows/ci-testing.yml" contains "--all-features"

  Scenario: migrate refuses a --features value other than default or all, and writes nothing
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --features other --write"
    Then the exit code is 2
    And the error contains "--features must be default or all"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: a root renovate.json5 is moved into a Preset instead of stopping the dry run
    # Renovate reads renovate.json5 before .github/renovate.json5, so the Renovate Builtin refuses to render beside it (#437).
    Given the project "migrate-renovate"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "move       renovate.json5  Renovate reads it before .github/renovate.json5"
    And the output contains "carried: 2 package rule(s)"
    And the output contains "carried: schedule, replacing the one the Builtin renders"
    And the output does not contain "per-repo   renovate.json5"
    And the output contains "Nothing was written."
    And the file "renovate.json5" exists
    And the file ".scaffold/presets/renovate.pkl" does not exist
    And the file ".github/renovate.json5" does not exist

  Scenario: --write keeps the rules in a Preset, deletes the old file, and check passes
    Given the project "migrate-renovate"
    And a new git repository
    When I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0
    And the output contains "deleted renovate.json5: its rules are in presets/renovate.pkl"
    And the file "renovate.json5" does not exist
    And the file ".scaffold/config.pkl" contains 'presets/renovate.pkl'
    And the file ".github/renovate.json5" contains "      // GitHub merges it once the checks are green."
    And the file ".github/renovate.json5" contains "  schedule: ['* 6-9 * * 1'],"
    And the file ".github/renovate.json5" contains "The files the scaffold renders"
    And the file ".github/renovate.json5" contains "matchCurrentVersion: '!/^0\\./',"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "preset presets/renovate.pkl"

  Scenario: a file that is not JSON5 stops the run before anything is written
    Given the project "migrate-renovate"
    And I write "{ a: [1, 2\n" to the file "renovate.json5"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "renovate.json5: not valid JSON5 at line"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: a repository that already lints Markdown with markdownlint keeps it and gets no second linter
    Given the project "migrate-own-tools"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "tool       markdown lint: markdownlint (.markdownlint.yaml): markdownlint = true: the scaffold runs it and leaves its rumdl out. To move to rumdl, the scaffold's default, set markdownlint = false, remove .markdownlint.yaml and fix what rumdl reports"
    And the output contains "tool       typescript lint and format: Biome (biome.json): biome = true: the scaffold runs it"
    And the output does not contain "new        .rumdl.toml"

  Scenario: --write turns the options on in scaffold.pkl and check passes without a second linter
    Given the project "migrate-own-tools"
    And a new git repository
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 0
    And the file ".scaffold/config.pkl" contains "markdownlint = true"
    And the file ".scaffold/config.pkl" contains "biome = true"
    And the file ".mise.toml" contains "markdownlint-cli2"
    And the file ".github/hk.shared.pkl" contains "biome check"
    And the file ".rumdl.toml" does not exist
    And the file ".markdownlint.yaml" contains "MD013: false"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0

  Scenario: a Rust repository's own tools are reported, found by a config file or by a workflow
    # #766: nakkash ran all five and the dry run printed no tool line.
    Given the project "migrate-rust-tools"
    When I run "migrate --root <repo> --allow-local-package <package> --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "tool       spelling: typos (_typos.toml): kept as it is, the scaffold has no Builtin for it"
    And the output contains "tool       toml lint and format: taplo (taplo.toml): kept as it is, the scaffold has no Builtin for it"
    And the output contains "tool       rust unused dependencies: cargo-machete (.github/workflows/checks.yml): the scaffold has no Builtin for it, so keep the step that runs it"
    And the output contains "tool       rust test runner: cargo-nextest (.github/workflows/checks.yml): the scaffold has no Builtin for it, so keep the step that runs it"
    And the output contains "tool       rust coverage: cargo-llvm-cov (.github/workflows/checks.yml): the scaffold has no Builtin for it, so keep the step that runs it"

  Scenario: a repository adopted with both Markdown linters is warned, and the warning gives the way out
    Given a new git repository
    When I run "init --root <repo> --allow-local-package <package> --toolchain 1.96.1 --write"
    Then the exit code is 0
    When I write 'default: true\n' to the file ".markdownlint.yaml"
    And I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: markdownlint (.markdownlint.yaml) and the scaffold's rumdl both do markdown lint"
    And the error contains "Fix: move to rumdl, the scaffold's default: fix what it reports, then remove .markdownlint.yaml"
    And the error contains 'Or keep markdownlint: add `markdownlint = true` to options in the scaffold config, which leaves rumdl out'

  Scenario: migrate continues the release line and the release type the repository already has
    # #535: claude-code-personalities was at v1.2.2 and passed release-type node inline; the seed used to start again at 0.0.0, simple.
    Given a new git repository
    And I write '{"name": "demo", "version": "1.2.2"}\n' to the file "package.json"
    And I write 'name: release-please\non:\n  push:\n    branches: [main]\njobs:\n  release-please:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: googleapis/release-please-action@v4\n        with:\n          release-type: node\n' to the file ".github/workflows/release-please.yml"
    And I commit everything
    And I tag the last commit "v1.2.2"
    When I run "migrate --root <repo> --allow-local-package <package> --accept-builtins --write"
    Then the exit code is 0
    And the output contains "release    .github/release-please-manifest.json starts at 1.2.2: the latest release tag is v1.2.2"
    And the output contains "release    .github/release-please-config.json gets release-type node: it is set in .github/workflows/release-please.yml"
    And the file ".github/release-please-manifest.json" has the content '{\n  ".": "1.2.2"\n}\n'
    And the file ".github/release-please-config.json" contains '"release-type": "node"'
    And the file ".scaffold/config.pkl" contains 'seedReleaseVersion = "1.2.2"'
    And the file ".scaffold/config.pkl" contains 'seedReleaseType = "node"'
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the output does not contain "older than the latest release tag"
    When I write '{".": "0.0.0"}\n' to the file ".github/release-please-manifest.json"
    And I run "doctor --root <repo> --allow-local-package <package>"
    Then the output contains ".github/release-please-manifest.json is at 0.0.0, older than the latest release tag v1.2.2"

  Scenario: migrate continues from the latest stable tag, not a newer pre-release
    # #878: RunWield/runwield had v0.16.2-rc.1 above v0.16.1.
    Given a new git repository
    And I write 'r\n' to the file "README.md"
    And I commit everything
    And I tag the last commit "v0.16.1"
    And I tag the last commit "v0.16.2-rc.1"
    When I run "migrate --root <repo> --allow-local-package <package> --accept-builtins --write"
    Then the exit code is 0
    And the output contains "release    .github/release-please-manifest.json starts at 0.16.1: the latest release tag is v0.16.1"
    And the output contains "release    v0.16.2-rc.1 is a newer pre-release tag, so it is not used"
    And the file ".github/release-please-manifest.json" has the content '{\n  ".": "0.16.1"\n}\n'
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the output does not contain "older than the latest release tag"

  Scenario: migrate warns when simple would not bump the Cargo.toml version and when a second tool writes releases
    # #762: nakkash keeps its version in [workspace.package], releases from a tag-triggered workflow and writes CHANGELOG.md from changelog.d/.
    Given a new git repository
    And I write '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "1.0.0"\n' to the file "Cargo.toml"
    And I write 'name: Release\non:\n  push:\n    tags: ["v*"]\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: gh release create "$GITHUB_REF_NAME"\n' to the file ".github/workflows/release.yml"
    And I write 'Added a thing.\n' to the file "changelog.d/one.md"
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem rust --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "release    .github/release-please-manifest.json starts at 1.0.0: there is no release tag, and Cargo.toml holds 1.0.0"
    And the output contains "release    .github/release-please-config.json gets release-type simple: no release-please workflow or config sets one"
    And the output contains "warning    .github/release-please-config.json gets release-type simple, which does not bump the version in Cargo.toml [workspace.package]. Fix: after --write, add"
    And the output contains "warning    .github/workflows/release.yml runs on a tag push, and release-please also creates the tag and a published GitHub release"
    And the output contains "warning    changelog.d/ holds changelog fragments, and release-please also writes CHANGELOG.md from the commit messages"
    And the file "scaffold.pkl" does not exist

  Scenario: migrate warns when simple would not bump the package.json version and names the node type as the fix
    # #826: rewrite-anything publishes to npm and sets no release type, so its package.json would have kept the old version.
    Given a new git repository
    And I write '{"name": "demo", "version": "2.0.0"}\n' to the file "package.json"
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem typescript"
    Then the exit code is 0
    And the output contains "release    .github/release-please-config.json gets release-type simple: no release-please workflow or config sets one"
    And the output contains 'warning    .github/release-please-config.json gets release-type simple, which does not bump the version in package.json. Fix: after --write, set "release-type": "node" for the "." package, and seedReleaseType = "node" in the scaffold config'
    And the file "scaffold.pkl" does not exist

  Scenario: migrate warns when the history does not use conventional commits
    # #825: none of the last 15 subjects of farisbasha/rewrite-anything was conventional, and the dry run did not say so.
    Given a new git repository
    And I write 'r\n' to the file "README.md"
    And I commit everything with the message "Posters: logos or text for every technology"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "new        .github/workflows/pr-conventional-commits.yml"
    And the output contains "warning    0 of the last 1 commit subjects start with a conventional commit type"
    And the output contains 'leave both out with `without { "conventional-commits"; "commit-types"; "release-please" }`'

  Scenario: migrate says nothing about a history that uses conventional commits
    Given a new git repository
    And I write 'r\n' to the file "README.md"
    And I commit everything with the message "feat: add the readme"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output does not contain "commit subjects start with"

  Scenario: migrate says nothing about the history of a repository with no commits
    Given a new git repository
    And I write 'r\n' to the file "README.md"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output does not contain "commit subjects start with"

  Scenario: with --binary migrate leaves out the Cargo.toml and tag warnings, which cargo-dist covers
    Given a new git repository
    And I write '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "1.0.0"\n' to the file "Cargo.toml"
    And I write 'name: Release\non:\n  push:\n    tags: ["v*"]\njobs: {}\n' to the file ".github/workflows/release.yml"
    And I write 'Added a thing.\n' to the file "changelog.d/one.md"
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem rust --toolchain 1.96.1 --binary --crate-name demo"
    Then the exit code is 0
    And the output does not contain "which does not bump the version in Cargo.toml"
    And the output does not contain "runs on a tag push"
    And the output contains "warning    changelog.d/ holds changelog fragments"

  Scenario: with no release history migrate says so and seeds 0.0.0 and simple
    Given a new empty repository
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "release    .github/release-please-manifest.json starts at 0.0.0: there is no release tag and no version in package.json, Cargo.toml or pyproject.toml"
    And the output contains "release    .github/release-please-config.json gets release-type simple: no release-please workflow or config sets one"
    And the file ".scaffold/config.pkl" does not exist

  Scenario: the scripts a replaced workflow ran are reported as orphaned, and --remove-orphans deletes them
    # #536: claude-code-personalities kept three plumber scripts that the rendered plumber.yml no longer runs.
    Given a new git repository
    And I write 'name: Sync labels\non: push\njobs:\n  sync:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bash .github/workflows/scripts/one.sh\n      - run: bash .github/workflows/scripts/two.sh\n      - run: bash .github/workflows/scripts/three.sh\n' to the file ".github/workflows/repo-sync-labels.yml"
    And I write 'echo one\n' to the file ".github/workflows/scripts/one.sh"
    And I write 'echo two\n' to the file ".github/workflows/scripts/two.sh"
    And I write 'echo three\n' to the file ".github/workflows/scripts/three.sh"
    And I commit everything
    When I run "migrate --root <repo> --allow-local-package <package> --accept-builtins"
    Then the exit code is 0
    And the output contains "orphaned   .github/workflows/scripts/one.sh: named by .github/workflows/repo-sync-labels.yml, which the scaffold's file replaces, and by nothing that stays"
    And the output contains "orphaned   .github/workflows/scripts/two.sh: named by .github/workflows/repo-sync-labels.yml"
    And the output contains "orphaned   .github/workflows/scripts/three.sh: named by .github/workflows/repo-sync-labels.yml"
    And the output contains "--remove-orphans with --write deletes the 3 orphaned file(s); git must hold them"
    When I run "migrate --root <repo> --allow-local-package <package> --accept-builtins --remove-orphans --write"
    Then the exit code is 0
    And the output contains "deleted    .github/workflows/scripts/one.sh: orphaned by .github/workflows/repo-sync-labels.yml"
    And the file ".github/workflows/scripts/one.sh" does not exist
    And the file ".github/workflows/scripts/two.sh" does not exist
    And the file ".github/workflows/scripts/three.sh" does not exist

  Scenario: a kept hk.pkl that writes its steps out is told that hk.shared.pkl is unused, by migrate, check and doctor
    # #570: claude-code-personalities kept its own hk.pkl, and the rendered hk.shared.pkl that nothing imports never ran.
    Given a new git repository
    And I write 'amends "package://github.com/jdx/hk/releases/download/v1.0.0/hk@1.0.0#/Config.pkl"\nlocal preCommit = new Mapping { ["fmt"] { check = "cargo fmt --check" } }\nhooks { ["pre-commit"] { steps = preCommit } }\n' to the file "hk.pkl"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "seed-kept  hk.pkl"
    And the output contains "warning    hk.pkl is the repository's own and does not import .github/hk.shared.pkl, so the scaffold's hook steps in .github/hk.shared.pkl never run"
    And the output contains "docs/adopting.md#one-off-hkpkl"
    When I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the error contains "warning: hk.pkl is the repository's own and does not import .github/hk.shared.pkl"
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the output contains "hk.pkl is the repository's own and does not import .github/hk.shared.pkl"

  Scenario: a workflow of the repository's own that runs a Builtin's tools is a duplicate for migrate and check, and fails check --strict
    # #577: claude-code-personalities kept ai-hygiene.yml, which runs ctxharness and aislop through mise tasks, beside the aislop and agent-docs workflows.
    Given a new git repository
    And I write 'name: AI hygiene\non: pull_request\njobs:\n  hygiene:\n    runs-on: ubuntu-latest\n    steps:\n      - run: mise run ctx\n      - run: mise run slop:check\n' to the file ".github/workflows/ai-hygiene.yml"
    And I write '[tasks.ctx]\nrun = "ctxharness run"\n\n[tasks."slop:check"]\nrun = "bunx aislop ci"\n' to the file "mise.toml"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "per-repo   .github/workflows/ai-hygiene.yml"
    And the output contains "duplicate  .github/workflows/ai-hygiene.yml runs aislop and ctxharness in job `hygiene`, which the aislop and ctxharness Builtins also run"
    And the output contains "Job `hygiene` fits the analysis domain: add what it still needs there, in scan-analysis.yml, with"
    And the output contains "Presets.amendWorkflow(workflows, "
    And the output contains "Or keep .github/workflows/ai-hygiene.yml: add"
    And the output contains "to duplicateIgnore in the options of the scaffold config"
    When I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: .github/workflows/ai-hygiene.yml runs aislop and ctxharness in job `hygiene`"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 4
    And the error contains "error: --strict: 1 workflow(s) of the repository's own duplicate a Builtin, so `check` fails"

  Scenario: a workflow that runs the tool of a Builtin that is off is told about it, with the scaffold's preferred tool first
    # #1104: pantheon-skill-auditor built its own shell check, and nothing said the scaffold covered the tool.
    Given a new git repository
    And I write 'name: Lint\non: pull_request\njobs:\n  md:\n    runs-on: ubuntu-latest\n    steps:\n      - run: npx markdownlint-cli2 .\n  sh:\n    runs-on: ubuntu-latest\n    steps:\n      - run: shellcheck x.sh\n' to the file ".github/workflows/own-lint.yml"
    When I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0
    And the output contains "own-lint.yml runs markdownlint-cli2 in job `md`, and the scaffold prefers rumdl for that work. Move to rumdl: run it in job `md` instead"
    And the output contains "Or keep markdownlint and have the scaffold pin it and run it in the git hooks: set `markdownlint = true` in options and render."
    And the output contains "own-lint.yml runs shellcheck in job `sh`, which the scaffold offers as the shell-scripts Builtin, off in this repository. Use the Builtin: set `shellScripts = true` in options"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: .github/workflows/own-lint.yml runs markdownlint-cli2 in job `md`"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 4

  Scenario: a job that runs a tool the scaffold runs only in the git hooks is no duplicate
    Given a new git repository
    And I write 'name: Docs\non: pull_request\njobs:\n  md:\n    runs-on: ubuntu-latest\n    steps:\n      - run: rumdl check .\n' to the file ".github/workflows/own-docs.yml"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output does not contain "duplicate  "

  Scenario: a duplicate of a Builtin in no workflow recipe names no domain
    Given a new git repository
    And I write 'name: Secrets\non: pull_request\njobs:\n  docs:\n    runs-on: ubuntu-latest\n    steps:\n      - run: betterleaks git .\n' to the file ".github/workflows/own-docs.yml"
    When I run "migrate --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "duplicate  .github/workflows/own-docs.yml runs betterleaks in job `docs`"
    And the output does not contain "domain"

  Scenario: migrate --ignore-duplicate writes duplicateIgnore, and migrate and check leave the file alone
    Given a new git repository
    And I write 'name: AI hygiene\non: pull_request\njobs:\n  hygiene:\n    runs-on: ubuntu-latest\n    steps:\n      - run: mise run ctx\n' to the file ".github/workflows/ai-hygiene.yml"
    And I write '[tasks.ctx]\nrun = "ctxharness run"\n' to the file "mise.toml"
    When I run "migrate --root <repo> --allow-local-package <package> --ignore-duplicate .github/workflows/ai-hygiene.yml --write"
    Then the exit code is 0
    And the output does not contain "duplicate  "
    And the file ".scaffold/config.pkl" contains 'duplicateIgnore { ".github/workflows/ai-hygiene.yml" }'
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package> --strict"
    Then the exit code is 0
    And the error does not contain "duplicate"

  Scenario: a workflow at the file name it had before 0.12.0 is compared as the file it moves to
    Given a new empty repository
    And I write 'name: CI\n' to the file ".github/workflows/sync-labels.yml"
    When I run "migrate --root <repo> --allow-local-package <package> --ecosystem rust --toolchain 1.96.1"
    Then the exit code is 0
    And the output contains "move       .github/workflows/sync-labels.yml -> .github/workflows/repo-sync-labels.yml"
    And the output contains "drifted    .github/workflows/repo-sync-labels.yml"
    And the file ".github/workflows/repo-sync-labels.yml" does not exist

  Scenario: migrate says which files need a reason and what the scaffold offers, and check fails until they have one (ADR-0102)
    Given a new git repository
    And I write 'echo hello\n' to the file ".github/scripts/own.sh"
    When I commit everything
    And I run "migrate --root <repo> --allow-local-package <package> --write"
    Then the exit code is 0
    And the output contains "localFiles is on: `check` fails until each of these 1 file(s) of your own has a reason"
    And the output contains "  .github/scripts/own.sh"
    And the output contains "Builtins this repository does not use, and how to switch each one on:"
    And the output contains "set `shellScripts = true` in options"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "error: .github/scripts/own.sh is not rendered by the scaffold, and localFiles gives no reason for it"
