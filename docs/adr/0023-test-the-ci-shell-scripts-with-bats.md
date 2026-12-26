# ADR-0023: Test the CI shell scripts with bats

- **Status:** Superseded by [ADR-0042](0042-colocate-each-builtins-tests-with-the-builtin.md) (the location of the tests and the single copy of each script)
- **Date:** 2026-12-06
- **Provenance:** Recommended in the change that adds this file, from issue #245, which asks for it. The owner has not yet confirmed the decision.

## Context

The 17 Shell scripts under `.github/scripts/` (about 1,570 lines) are what the workflows run, and a regression in one of them fails a release, a pin update or a pull request check. They are linted with shellcheck and formatted with shfmt, and `check-inline-scripts.sh` tells contributors to move long workflow logic into scripts "so it can be shellchecked and tested". Six of them (the pin update trio, `release-bump.sh`, `publish-release.sh` and `check-docs-drift.sh`) are exercised by Rust integration tests in `crates/scaffold-package-tests`, which build their stand-ins in Rust; the other eleven had no test. Eleven scripts are also shipped byte for byte as Builtin assets.

## Decision

Every script in `.github/scripts/` has a [bats-core](https://github.com/bats-core/bats-core) test file in `tests/shell/`, with at least its success path and its main failure path. bats is pinned in `mise.toml` and run with `mise run test:shell`. A shared helper stubs `gh` (failing loudly when a call is not expected) and builds throwaway git repositories, so no test touches the network or the GitHub API. The suite runs as the `Shell tests` required check, on every pull request, with no path filter.

The suite tests the repository's own copies of the scripts, and `assets.bats` checks that the Builtin asset copies are byte-identical to them. The suite is not part of the pre-commit hook.

## Alternatives considered

- **Test the asset copies as well as the repository's own.** Rejected in the issue: the assets are the same bytes, so one check that they match is enough.
- **Run the suite in the pre-commit hook.** Rejected in the issue: it is too slow for a hook, so it stays in CI and `mise run`.
- **Rust integration tests for all of them**, as the six above are. Not weighed in the issue. `AGENTS.md` prefers Rust for new code and keeps Shell for the scripts, so a Shell test beside a Shell script is the exception this ADR records.

## Consequences

- Every script has a regression test that runs in seconds, offline, and fails the build.
- A new script needs a new `.bats` file ([tests/shell/README.md](../../tests/shell/README.md)), and a change to a script that is also an asset must change both.
- The six scripts that already have Rust tests are now tested twice, in two languages. Neither suite is removed here; the overlap is a cost this ADR accepts until the owner decides which to keep.
- bats is a new tool in `mise.toml` and `mise.lock`, and `Shell tests` joins the required checks of `protect-main.json`, which is applied by hand (see [.github/rulesets/README.md](../../.github/rulesets/README.md)).

## Evidence

- Issue #245.
- [tests/shell/](../../tests/shell/README.md), [.github/workflows/shell-tests.yml](../../.github/workflows/ci-shell-tests.yml), [mise.toml](../../mise.toml).
- [.agents/rules/ci-scripts.md](../../.agents/rules/ci-scripts.md) and [.agents/rules/validation.md](../../.agents/rules/validation.md).
