# ADR-0090: Install ctxharness with mise from a locked config, in a job that cannot write

- **Status:** Superseded by [ADR-0092](0092-install-the-ci-tools-from-one-mise-config.md)
- **Date:** 2026-12-27
- **Provenance:** thoroc asked on 2026-12-27 for [#964](https://github.com/pantheon-org/pantheon-scaffold/issues/964) in 0.13.0, then asked why mise was not used and decided: "Switch both aislop and ctxharness to mise before 0.13". The second job was picked by the coordinating agent session on the agent's recommendation, not by thoroc, who sees it at review.

## Context

The ctxharness job ran `npx --yes ctxharness@<version>` with no lockfile, so its dependencies resolved at run time. The same job held `issues: write` (and `pull-requests: write` without the checks summary). A lockfile fixes what is installed, but a package that is already bad when it is locked could still rewrite the script, or a downloaded action, that a later step of the same job runs with the token.

## Decision

The package ships a mise config for the job alone in `.github/ctxharness/`: `mise.toml`, `mise.lock` and the npm dependency graph under `.mise/locks/`. The `ctxharness` job copies it outside the checkout and runs `mise install --locked` there, then runs that copy. It holds `contents: read` only. The steps that need a write token run in a second job, `ctxharness-report`, on a fresh runner and checkout. It receives the report as an artifact, unpacked outside the checkout, and installs nothing. With nothing to write (`ctxharnessIssues = false` and the checks summary on) there is one job.

## Alternatives considered

- **An npm lockfile and `npm ci --ignore-scripts`**, as [ADR-0087](0087-install-aislop-from-a-committed-lockfile.md) did for aislop. Built first, and dropped by the owner before release in favour of mise, which the rendered jobs already use.
- **Add the tool to the repository's own `.mise.toml`.** Each consumer's `mise lock` would choose the dependency versions, every developer would install the tool, and a repository without the `mise` Builtin would need another way.
- **The locked install with no second job.** Smaller, but it leaves the token within reach of the installed packages.

## Consequences

- A bad package can still falsify the report, and so the text of a drift issue or comment, and read the checkout. It cannot use a write token.
- One more job and an artifact kept for one day. Both jobs are advisory and cancel nothing.
- mise records a sha512 for every package and a digest of the graph, refuses an edited or missing graph, and runs no dependency's install script.
- The package carries the lock and graph and must keep them fresh. `Tools.ctxharness` must name the locked version.
- Renovate's current source commits the graph along with `mise.lock`, and needs mise 2026.7.12 or later; no update of this graph has been run yet. A render still has to be committed to its pull request.
- `crates/scaffold-package-tests/tests/ctxharness_lockfile.rs` fails if the job installs another way, a locked package has no hash, or a job that installs may write.

## Evidence

- [#964](https://github.com/pantheon-org/pantheon-scaffold/issues/964), [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949)
- [`pkl/Builtins/ctxharness/Builtin.pkl`](../../pkl/Builtins/ctxharness/Builtin.pkl)
- [mise lock files](https://mise.jdx.dev/dev-tools/mise-lock.html)
