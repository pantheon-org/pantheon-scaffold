# ADR-0036: Let gh actions-lock own action pinning in rendered workflows

- **Status:** Accepted
- **Date:** 2026-12-15
- **Provenance:** Decided by the owner on 2026-12-15 in the project chat while working issue #306: they said "I would rather leverage the gh action lock" and confirmed that direction after reviewing its impact on the package, runner, release tooling and consumers.

## Context

Two mechanisms claim the `uses:` line of a workflow. The package renders every action pinned to a full commit SHA with a
`# <version>` comment from `pkl/Pins.pkl`, and `check` treats any change to that line as drift. The two repositories in
the census that have not adopted the scaffold (`git-mirror` and `all-lights-green`) instead run `gh actions-lock` and
commit `.github/workflows/actions.lock`.

Today the package can carry a lock beside its SHA pins through the opt-in `options.actionsLock` Builtin (#368): it
renders `actions-lock.yml` and a `Regenerate actions.lock` step in `upgrade-scaffold.yml` that runs
`gh actions-lock --no-narrow` so the CLI leaves the scaffold's commit pins alone. The lock is still the repository's
file, and the package still owns the pin on the line.

GitHub's workflow dependency lockfile pins every direct and transitive action in `.github/workflows/actions.lock` to a
verified commit, and the locked commit is what runs when an onboarded workflow executes. GitHub's documentation says
SHA pinning in the workflow is no longer necessary once a workflow is onboarded, and the lock satisfies the policy that
requires actions to be pinned to a full-length commit SHA. The package and the lock cannot both own the `uses:` line: the
next dependency bump makes them disagree.

## Decision

`gh actions-lock` owns action pinning in the workflows the package renders.

- The package renders each action reference as its release tag (`owner/repo@vX.Y.Z`), with no commit SHA and no
  `# <version>` comment. `pkl/Pins.pkl` holds the action and its release tag; the commit lives in the lock. The
  contract `Pin` type and `contract.schema.json` follow.
- The `actions-lock` Builtin is part of the default rendered set, on unless `options.without` leaves it out. The
  `options.actionsLock` toggle is retired. Every rendered repository gets `.github/workflows/actions-lock.yml` with the
  `Verify actions.lock` job and the `Regenerate actions.lock` step of `upgrade-scaffold.yml`. With full release tags in
  the rendered files the regeneration step runs `gh actions-lock` without `--no-narrow`.
- `.github/workflows/actions.lock` stays the consumer's file, not rendered: creating or regenerating it reads the
  action repositories over the network with a token, and `render` stays offline.
- The change ships with the three parts [consumer-impact.md](../../.agents/rules/consumer-impact.md) requires:
  - **Enforce.** `check` reports drift when an owned workflow on disk still carries the old SHA pins. The `Verify
    actions.lock` job is the gate that fails when the lock and a rendered workflow disagree, or a locked commit no
    longer verifies upstream (`gh actions-lock --verify`).
  - **Warn.** `render`, `check` and `doctor` tell a consumer still on the old shape which rendered workflows carry SHA
    pins or which lock is missing or stale, why it matters, and the command that fixes it (`render` or `upgrade`, then
    `gh actions-lock`). Under `--strict` the warning is a failure.
  - **Migrate.** `upgrade` re-renders the owned workflows to tag references, keeps the consumer's own entries in an
    existing `actions.lock`, and runs `gh actions-lock` after the render and before it commits, so the upgrade pull
    request carries the lock its own verify job expects. `migrate` never deletes or overwrites an existing
    `actions.lock`; because it runs offline it warns and names the one-time `gh actions-lock` command when no lock
    exists. `docs/adopting.md` gets an Upgrading entry and the change carries a `!`.

The package also drops its own commit-pinning machinery: `versions::append_versions` and its `# version` comments,
the SHA-validating pin update in `scaffold-release`, and the SHA allow-list of `.github/scripts/apply-pin-update.sh`.
The mask that lets the frozen baseline and the pin-update check ignore pin moves follows the new tag form.
`scaffold-release update-pins` keeps moving each pin to its latest published release tag, and the pin-update workflow
regenerates this repository's own `actions.lock` in the same pull request.

Rendered `plumber.yaml` turns off `actionsMustBePinnedByCommitSha` (and zizmor's unpinned-uses configuration is
adjusted) so the repository's own gates accept the tag references the lock covers.

## Alternatives considered

- **Keep SHA pins and drop the lock.** The package keeps owning the line and the two repositories already using
  `gh actions-lock` must give it up or maintain stale lock entries by hand. It loses because both non-adopted
  repositories chose the lock, GitHub now treats the lock as the better mechanism that also covers transitive
  dependencies, and the conflict is the one thing in the census where two owners claim the same line.
- **Support both, with the rendered workflows excluded from the lock.** This would keep every existing consumer on SHA
  pins and let a repository lock only its own workflows. It loses because `gh actions-lock` has no exclusion option:
  `--verify` requires an entry for every `uses:` in every workflow, and reaching an exclusion needs a wrapper, a
  per-file patch or an upstream change. The two mechanisms would still disagree about ownership.
- **Keep the opt-in `actionsLock` toggle beside SHA pins.** This is the current state (`--no-narrow`) and still leaves
  two owners on one line; it also lets a repository render movable tag references with no lock if the option is off.

## Consequences

- Every rendered `uses:` line changes, so all four shipped consumers and all 61 frozen-baseline configurations change;
  the baseline snapshot is refreshed in the same change.
- The contract changes (`Pin` no longer carries a commit), `contract.schema.json` is regenerated, and the pin-mask,
  `versions` and pin-update tests and shell scripts are rewritten or removed. `update-pins.yml` and
  `apply-pin-update.sh` must accept and regenerate `.github/workflows/actions.lock` in the pin-update pull request.
- A consumer that upgrades gets tag references and a `Verify actions.lock` job; until its `actions.lock` exists and
  covers every workflow, that job fails with `Not pinned`. `init` cannot run `gh actions-lock` either, so its
  instructions tell the owner to run `gh actions-lock` once and commit the lock with the rendered files.
- Plumber, zizmor and OpenSSF Scorecard no longer see commit SHAs in the rendered workflows. Plumber's
  `actionsMustBePinnedByCommitSha` control and zizmor's unpinned-uses setting are adjusted; the Scorecard
  Pinned-Dependencies score may fall even though the lock pins the commit that runs. That is an accepted cost.
- The lock does not cover reusable workflow calls (`jobs.<id>.uses`), which stay pinned to a full SHA, container images
  (which stay pinned by digest), or local `./` actions with remote steps (which `gh actions-lock` refuses unless
  rewritten to `$/` or ignored).
- `gh actions-lock --verify` needs a token that can read the action repositories; a private or internal action from
  another repository needs a GitHub App installation token, as the verify action documents.

## Evidence

- Issue #306, the census finding in [consumer-census.md](../consumer-census.md#candidates-the-evidence-supports), and
  #368, which added the opt-in `actions-lock` Builtin.
- `pkl/Pins.pkl`, `pkl/Builtins/actions-lock/Builtin.pkl`,
  [workflow-layer.md](../workflow-layer.md#the-actions-lock-builtin) and
  [adopting.md](../adopting.md#locking-the-actions).
- `crates/scaffold-core/src/versions.rs`, `crates/scaffold-core/src/pinmask.rs`,
  `crates/scaffold-release/src/update_pins.rs` and `.github/scripts/apply-pin-update.sh`.
- GitHub's [Workflow dependency lockfiles](https://docs.github.com/en/actions/concepts/security/workflow-dependency-lockfiles).
