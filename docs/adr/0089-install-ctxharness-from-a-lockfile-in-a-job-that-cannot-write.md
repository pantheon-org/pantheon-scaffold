# ADR-0089: Install ctxharness from a committed lockfile, in a job that cannot write

- **Status:** Accepted
- **Date:** 2026-12-27
- **Provenance:** thoroc asked on 2026-12-27 for [#964](https://github.com/pantheon-org/pantheon-scaffold/issues/964) in 0.13.0, after choosing a locked install for aislop ([ADR-0087](0087-install-aislop-from-a-committed-lockfile.md)). The second job was picked by the coordinating agent session on the agent's recommendation, not by thoroc, who sees it at review.

## Context

The ctxharness job ran `npx --yes ctxharness@<version>` with no lockfile, so its dependencies resolved at run time. The same job held `issues: write` (and `pull-requests: write` without the checks summary). A lockfile fixes what is installed, but a package that is already bad when it is locked could still rewrite the script, or a downloaded action, that a later step of the same job runs with the token.

## Decision

The `ctxharness` job installs with `npm ci --ignore-scripts` from a lockfile rendered into `.github/ctxharness/`, outside the checkout, and holds `contents: read` only. The steps that need a write token run in a second job, `ctxharness-report`, on a fresh runner and checkout. It receives the report as an artifact, unpacked outside the checkout, and installs nothing. With nothing to write (`ctxharnessIssues = false` and the checks summary on) there is one job.

## Alternatives considered

- **The locked install only**, as for aislop. Smaller, but it leaves the token within reach of the installed packages.

## Consequences

- A bad package can still falsify the report, and so the text of a drift issue or comment, and read the checkout. It cannot use a write token.
- One more job and an artifact kept for one day. Both jobs are advisory and cancel nothing.
- The package carries a second lockfile to keep fresh, and `Tools.ctxharness` must name the locked version.
- `crates/scaffold-package-tests/tests/ctxharness_lockfile.rs` fails if the job installs another way, or a job that installs may write.

## Evidence

- [#964](https://github.com/pantheon-org/pantheon-scaffold/issues/964), [#949](https://github.com/pantheon-org/pantheon-scaffold/issues/949)
- [`pkl/Builtins/ctxharness/Builtin.pkl`](../../pkl/Builtins/ctxharness/Builtin.pkl)
