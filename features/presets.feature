Feature: Presets
  A Preset is a pkl file in the repository's presets/ directory that takes a Builtin and returns a changed one
  (docs/presets-design.md). The scenarios start from a small project in features/projects, copied into an empty
  repository. The two `upgrade` scenarios of the design record (a compatible Preset, an incompatible one) cannot be
  written black-box, because they need a published package with a renamed job; they are integration tests of task 4.3, in
  crates/scaffold-cli/tests/upgrade.rs, which has the fake gh and mise.

  Scenario: a Preset overrides one field of a Builtin and nothing else changes
    Given a new empty repository
    And the project "preset-override"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "timeout-minutes: 30"
    And the file ".github/workflows/ci-rust.yml" contains "name: 'CI: Rust'"
    And the file ".github/workflows/ci-rust.yml" contains "cargo clippy"

  Scenario: a Preset replaces the steps of a Builtin's job
    Given a new empty repository
    And the project "preset-replace-steps"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "Only step"
    And the file ".github/workflows/ci-rust.yml" contains "echo only"
    And the file ".github/workflows/ci-rust.yml" does not contain "cargo clippy"

  Scenario: a Preset adds a workflow that is not a Builtin
    Given a new empty repository
    And the project "preset-add"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/nightly.yml" contains "name: Nightly"
    And the file ".github/workflows/nightly.yml" contains "echo hello"

  Scenario: a Preset file edited by hand changes the render, so check reports drift until the next render
    Given a new empty repository
    And the project "preset-override"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I write "function rustCi(base) = base\n" to the file ".scaffold/presets/ci.pkl"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4

  Scenario: detach after a Preset keeps the rendered files and leaves presets/ alone
    Given a new git repository
    And the project "preset-add"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I commit everything
    When I run "detach --root <repo>"
    Then the exit code is 0
    And the file ".github/workflows/nightly.yml" exists
    And the file ".scaffold/presets/extra.pkl" exists
    And the file ".scaffold/manifest.json" does not exist

  Scenario: the helpers amend a workflow and one of its jobs, and the config names the Preset it applies
    Given a new empty repository
    And the project "preset-helpers"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "timeout-minutes: 30"
    And the file ".github/workflows/scan-cargo-deny.yml" exists

  Scenario: a Preset that names a job the workflow does not have fails and says which jobs exist
    Given a new empty repository
    And the project "preset-missing-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "build" does not exist in workflow "CI: Rust". Jobs: build-test'
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: a config that lists a Preset outside presets/ is refused by the contract
    Given a new empty repository
    And the project "preset-bad-path"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "#/presets/0: does not match"
    And the file ".scaffold/manifest.json" does not exist

  Scenario: a Preset that names a workflow the Builtins do not have fails and writes nothing
    Given a new empty repository
    And the project "preset-missing"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: workflow "rust-cii" is not a builtin of this package version'
    And the error contains "rust-ci"
    And the file ".github/workflows/ci-rust.yml" does not exist
    And the file ".scaffold/manifest.json" does not exist

  Scenario: the file helper adds to a rendered file
    Given a new empty repository
    And the project "preset-file"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".gitignore" contains "my-own-entry/"
    And the file ".gitignore" contains "target/"

  Scenario: a Preset that names a file the Builtins do not render fails and says which files exist
    Given a new empty repository
    And the project "preset-missing-file"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: file ".gitignorr" is not rendered by the builtins of this package version. Files: '
    And the error contains ".gitignore"

  Scenario: the step helpers add a step before a named step and change a named step
    Given a new empty repository
    And the project "preset-steps"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "name: Set up pkl"
    And the file ".github/workflows/ci-rust.yml" contains "run: echo replaced"
    And the file ".github/workflows/ci-rust.yml" does not contain "cargo test --workspace"
    And the file ".github/workflows/ci-rust.yml" contains "cargo clippy"

  Scenario: a Preset that names a step the job does not have fails and says which steps exist
    Given a new empty repository
    And the project "preset-missing-step"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: step "Tset" does not exist in job "Build, test, lint". Steps: '
    And the error contains "Test"

  @rust-only
  Scenario: the manifest records every Preset as an input
    Given a new empty repository
    And the project "preset-override"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".scaffold/manifest.json" contains '"presets"'
    And the file ".scaffold/manifest.json" contains "presets/ci.pkl"

  @rust-only
  Scenario: check lists the Presets in use and warns about one that nothing applies
    Given a new empty repository
    And the project "preset-unused"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "preset presets/ci.pkl"
    And the error contains "presets/forgotten.pkl is not applied by .scaffold/config.pkl"

  @rust-only
  Scenario: a Preset that the config lists but that is not there stops the render before anything is written
    Given a new empty repository
    And the project "preset-listed-missing"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains "preset presets/ghost.pkl is listed by .scaffold/config.pkl but the file does not exist"
    And the file ".scaffold/manifest.json" does not exist

  @rust-only
  Scenario: check warns about a Preset that changed since the last render, even when the files it renders are the same
    Given a new empty repository
    And the project "preset-unused"
    And I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    And I write "// edited\nfunction rustCi(base) = base\n" to the file ".scaffold/presets/ci.pkl"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "presets/ci.pkl changed since the last render"

  Scenario: the context helper replaces a template's variable, and the file is rendered with it
    Given a new empty repository
    And the project "preset-context"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/scripts/check-no-cache-files.sh" contains 'cache_dirs="node_modules .cache"'
    And the file ".github/scripts/check-no-cache-files.sh" does not contain "mutants.out"

  Scenario: a Preset that names a context key the template does not have fails and says which keys exist
    Given a new empty repository
    And the project "preset-context-bad-key"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: context key "cacheDirsX" does not exist in the template ".github/scripts/check-no-cache-files.sh". Keys: '
    And the error contains "cacheDirs"
    And the file ".github/scripts/check-no-cache-files.sh" does not exist

  Scenario: a Preset cannot replace the flags that say which builtins are present
    Given a new empty repository
    And the project "preset-context-flags"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: context key "present" says which builtins and tools are present'
    And the error contains "change options.without instead"
    And the file ".github/scripts/check-no-cache-files.sh" does not exist

  Scenario: a Preset that calls the context helper on a generated config fails and points to the file helper
    Given a new empty repository
    And the project "preset-context-not-template"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: file ".github/deny.toml" is not a template, so it has no context. Change its content with amendFile, or replace the file.'
    And the file ".github/deny.toml" does not exist

  Scenario: a Preset replaces a whole built-in job, render writes it, and check names the replacement
    # #576: replaceJob swaps the job for one of the Preset's own; check passes on it and lists it.
    Given a new git repository
    And the project "preset-replace-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "make build-our-way"
    And the file ".github/workflows/ci-rust.yml" does not contain "cargo clippy"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "replaced   build-test in .github/workflows/ci-rust.yml by a Preset"
    When I write 'name: Rust CI\n' to the file ".github/workflows/ci-rust.yml"
    And I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4

  Scenario: a Preset that replaces a job the workflow does not have fails and says which jobs exist
    Given a new empty repository
    And the project "preset-replace-missing-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "build" does not exist in workflow "CI: Rust". Jobs: build-test'
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: a Preset adds a job of its own, which gets the gate and a watcher, and check names it
    # #773: addJob adds a job beside the built-in ones; the path gate wraps its own if, and it and build-test now each get a watcher.
    Given a new git repository
    And the project "preset-add-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "make extra-check"
    And the file ".github/workflows/ci-rust.yml" contains "&& (github.actor != 'renovate[bot]')"
    And the file ".github/workflows/ci-rust.yml" contains "Cancel the run (extra failed)"
    And the file ".github/workflows/ci-rust.yml" contains "Cancel the run (build-test failed)"
    And the file ".github/workflows/ci-rust.yml" contains "cargo clippy"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "added     extra in .github/workflows/ci-rust.yml by a Preset"
    And the output does not contain "replaced"
    When I write 'name: Rust CI\n' to the file ".github/workflows/ci-rust.yml"
    And I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4

  Scenario: a Preset adds two jobs to the merged testing workflow, and check names both
    Given a new git repository
    And the project "preset-add-job-merged"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" contains "make extra-check"
    And the file ".github/workflows/ci-testing.yml" contains "make docs-check"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "added     extra in .github/workflows/ci-testing.yml by a Preset"
    And the output contains "added     docs in .github/workflows/ci-testing.yml by a Preset"

  Scenario: a Preset that adds a job under a key the workflow has fails and says which jobs exist
    Given a new empty repository
    And the project "preset-add-existing-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "build-test" already exists in workflow "CI: Rust". Jobs: build-test. Use amendJob or replaceJob to change it'
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: a job a Preset added and then replaced stays named as added
    # replacedJobs names built-in jobs only, so check does not call the Preset's own job replaced.
    Given a new git repository
    And the project "preset-add-then-replace-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "make extra-check-v2"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "added     extra in .github/workflows/ci-rust.yml by a Preset"
    And the output does not contain "replaced"

  Scenario: a Preset removes a built-in job, its watcher goes with it, and check names it
    # #774: removeJob drops inline-scripts and its watcher; the two jobs left run beside each other and keep their watchers.
    Given a new git repository
    And the project "preset-remove-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" contains "# A Preset removed: inline-scripts."
    And the file ".github/workflows/ci-testing.yml" does not contain "  inline-scripts:"
    And the file ".github/workflows/ci-testing.yml" does not contain "  inline-scripts-cancel-run:"
    And the file ".github/workflows/ci-testing.yml" contains "  build-test:"
    And the file ".github/workflows/ci-testing.yml" contains "  check:"
    And the file ".github/workflows/ci-testing.yml" contains "  build-test-cancel-run:"
    And the file ".github/workflows/ci-testing.yml" contains "  check-cancel-run:"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "removed    inline-scripts in .github/workflows/ci-testing.yml by a Preset"
    And the output does not contain "replaced"
    And the output does not contain "added"

  Scenario: a Preset that removes a job another job needs fails and names both
    Given a new empty repository
    And the project "preset-remove-needed-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "check" in workflow "CI: Testing" is needed by extra. Amend or remove those jobs first'
    And the file ".github/workflows/ci-testing.yml" does not exist

  Scenario: a Preset that removes a job the workflow does not have fails and says which jobs exist
    Given a new empty repository
    And the project "preset-remove-missing-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "lint" does not exist in workflow "CI: Rust". Jobs: build-test'
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: a Preset that removes the only job of a workflow fails and points at options.without
    Given a new empty repository
    And the project "preset-remove-only-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "build-test" is the only job of workflow "CI: Rust". Leave its Builtin out with options.without'
    And the file ".github/workflows/ci-rust.yml" does not exist

  Scenario: a Preset that removes a watcher by its id fails and says watchers come from cancelOnFailure
    Given a new empty repository
    And the project "preset-remove-watcher-job"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 1
    And the error contains 'preset: job "check-cancel-run" does not exist in workflow "CI: Testing". Jobs: build-test, check, inline-scripts. Watchers come from cancelOnFailure'

  Scenario: add then remove nets out, remove then add is a replace, and replace then remove is a removal
    Given a new git repository
    And the project "preset-remove-sequences"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" contains "make inline-check"
    And the file ".github/workflows/ci-testing.yml" contains "# A Preset removed: check."
    And the file ".github/workflows/ci-testing.yml" does not contain "make extra-check"
    And the file ".github/workflows/ci-testing.yml" does not contain "  check:"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "replaced   inline-scripts in .github/workflows/ci-testing.yml by a Preset"
    And the output contains "removed    check in .github/workflows/ci-testing.yml by a Preset"
    And the output does not contain "added"
    And the output does not contain "extra"

  Scenario: a Preset removes a job from a workflow with no watchers
    Given a new git repository
    And the project "preset-remove-job-no-watchers"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-testing.yml" does not contain "  inline-scripts:"
    And the file ".github/workflows/ci-testing.yml" does not contain "-cancel-run:"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "removed    inline-scripts in .github/workflows/ci-testing.yml by a Preset"

  Scenario: a Preset under .scaffold/presets/ is applied, hashed and reported like one under presets/
    Given a new empty repository
    And the project "preset-scaffold-dir"
    When I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "timeout-minutes: 30"
    And the file ".scaffold/manifest.json" contains '".scaffold/presets/ci.pkl"'
    When I run "check <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "preset .scaffold/presets/ci.pkl"
    And the error contains ".scaffold/presets/forgotten.pkl is not applied by .scaffold.pkl"

  Scenario: check warns about a Preset under .scaffold/presets/ that changed since the last render
    Given a new empty repository
    And the project "preset-scaffold-dir"
    And I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    And I write "// edited\nfunction rustCi(base) = base\n" to the file ".scaffold/presets/ci.pkl"
    When I run "check <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the error contains ".scaffold/presets/ci.pkl changed since the last render"

  Scenario: a config at .scaffold/config.pkl lists its Presets as presets/, which is .scaffold/presets/
    Given a new empty repository
    And the project "preset-scaffold-config"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-rust.yml" contains "timeout-minutes: 30"
    When I run "check <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "preset presets/ci.pkl"

  Scenario: a repository with both presets/ and .scaffold/presets/ is refused by render, naming both, and failed by check, and nothing is written
    Given a new empty repository
    And the project "preset-scaffold-dir"
    And I write "function old(base) = base\n" to the file "presets/old.pkl"
    When I run "render <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 3
    And the error contains "presets/ and .scaffold/presets/ both exist"
    And the file ".scaffold/manifest.json" does not exist
    When I run "check <repo>/.scaffold.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 4
    And the error contains "presets/ is retired (ADR-0062): it belongs at .scaffold/presets/"
