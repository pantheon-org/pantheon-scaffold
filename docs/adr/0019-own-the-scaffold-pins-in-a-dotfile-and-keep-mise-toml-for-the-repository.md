# ADR-0019: Own the scaffold pins in `.mise.toml` and keep `mise.toml` for the repository

- **Status:** Proposed
- **Date:** 2026-12-04
- **Provenance:** Inferred on 2026-12-06 from the commit message of #214, [tooling-layer.md](../tooling-layer.md) (wave B) and [runner-install.md](../runner-install.md). The owner merged the change; the reasoning below is the commit's, not a separate statement of the owner's.

## Context

The `mise` Builtin owned the whole of `mise.toml`. A repository whose `mise.toml` is its build could therefore only leave the Builtin out, and then the pins the scaffold keeps current (the runner, the lockfile policy, the shared tools) were no longer rendered.

## Decision

The file is split the way `hk.pkl` is split (`hk.shared.pkl` owned, `hk.pkl` seeded):

- `mise.toml` is a **seed**, written once and then the repository's: its own tools, hooks and tasks.
- `.mise.toml` is **owned** by the runner: the scaffold's tool pins, the `[settings]` lockfile policy and minimum release age, `HK_MISE`, and the hooks.
- `mise.lock` stays **external**, written by mise. Both files share the one root lock.

mise reads both files and `.mise.toml` wins a conflict. `mise use` still writes to `mise.toml`. The runner pin moves with the pins: `upgrade` edits `.mise.toml`, and `check-toolchain-version.sh` reads the Rust pin there, falling back to `mise.toml` when `.mise.toml` is absent (this repository does not render `miseFiles`). `init` writes both files. A repository with an older owned `mise.toml` keeps it as `seed-kept` while `.mise.toml` is written. The old `.mise/conf.d/repo.toml` seed is gone; an existing copy is kept.

## Alternatives considered

- **Leave the `mise` Builtin out.** The only choice before this change; it loses the pins.
- **Put the scaffold pins under `.mise/conf.d/`.** Rejected in [tooling-layer.md](../tooling-layer.md): mise writes a lockfile beside the config file that declares the tools, so pins there would put their tools in a second `.mise/mise.lock`.

## Consequences

- Breaking for consumers (`feat!`): a repository that already has the older owned `mise.toml` moves its own tools into it by hand, deletes the scaffold pins from it, and runs `mise lock`. No repository has adopted the package yet, and each owner decides when ([adopting.md](../adopting.md)).
- A repository can add tools, tasks and hooks but cannot override a shared pin or the lockfile policy, because `.mise.toml` wins.
- The seeded tasks (`setup`, `lint`, `lint-fix`, `fmt`, `check`) belong to the repository after the first write and do not follow later changes to which Builtins are present.
- The toolchain check had to learn the fallback; that moved 52 of the 61 frozen baseline configurations in one script ([ADR-0015](0015-freeze-a-baseline-render-to-catch-unintended-changes.md)).

## Evidence

- [tooling-layer.md](../tooling-layer.md), [runner-install.md](../runner-install.md), [runner-upgrade.md](../runner-upgrade.md)
- #214; `crates/scaffold-package-tests/tests/mise.rs`, `crates/scaffold-core/src/pins.rs`
