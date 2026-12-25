Feature: the no-cache-files builtin
  A cache or dependency folder must not be committed. The builtin renders a workflow that fails when a tracked file sits under one,
  and the script it runs, with the folder list of the ecosystem. It is on by default, so a repository that already tracks such a
  folder would go red on its first pull request after the upgrade: `render` (which `upgrade` ends in) and `doctor` warn first, name
  the folder and give the fix (docs/workflow-layer.md#the-no-cache-files-builtin).

  Scenario: the default renders the workflow and the script
    Given a new git repository
    And the project "no-cache-files"
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-no-cache-files.yml" contains "name: No Cache Files\n"
    And the file ".github/scripts/check-no-cache-files.sh" contains 'cache_dirs="node_modules dist coverage .cache .pkl-gen/cache .rumdl_cache"\n'
    And the file ".github/scripts/check-no-cache-files.sh" has the mode "755"
    And the error does not contain "no-cache-files check"

  Scenario: render warns about a tracked cache folder before it writes, and still renders
    Given a new git repository
    And the project "no-cache-files"
    And I write "module.exports = 1\n" to the file "node_modules/left-pad/index.js"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error contains "warning: node_modules/ is tracked by git, and the no-cache-files check fails on it"
    And the error contains "git rm -r --cached node_modules && echo 'node_modules/' >> .gitignore"
    And the file ".github/workflows/ci-no-cache-files.yml" exists

  Scenario: doctor warns about a tracked cache folder and the config is still valid
    Given a new git repository
    And the project "no-cache-files"
    And I write "x\n" to the file "packages/app/dist/main.js"
    And I commit everything
    When I run "doctor --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the output contains "doctor ok: .scaffold/config.pkl"
    And the output contains "warning: packages/app/dist/ is tracked by git"

  Scenario: a folder that is not tracked is not named
    Given a new git repository
    And the project "no-cache-files"
    And I write "node_modules/\n" to the file ".git/info/exclude"
    And I write "x\n" to the file "node_modules/left-pad/index.js"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the error does not contain "no-cache-files check"

  Scenario: leaving the builtin out renders nothing and warns about nothing
    Given a new git repository
    And the project "no-cache-files-left-out"
    And I write "x\n" to the file "node_modules/left-pad/index.js"
    And I commit everything
    When I run "render <repo>/.scaffold/config.pkl --root <repo> --allow-local-package <package>"
    Then the exit code is 0
    And the file ".github/workflows/ci-no-cache-files.yml" does not exist
    And the file ".github/scripts/check-no-cache-files.sh" does not exist
    And the error does not contain "no-cache-files check"
