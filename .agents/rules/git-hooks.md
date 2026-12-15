# Git hooks

Pre-commit runs through `hk` (`hk.pkl`): `rustfmt` on Rust files, `no-cache-files` on every staged file (the script of the `no-cache-files` Builtin, which fails a file under a cache folder such as `target/`), `actionlint` on workflows, `pkl eval` on every package module, `shfmt` on the hand-written scripts under `.github/scripts/`, and the `contract-schema` guard. `rustfmt` and `shfmt` rewrite the files and stage them; the others only check. The package's own scripts are byte-for-byte `pantheon-adr`'s, so they are not formatted.

Pre-push runs `clippy` (`cargo clippy --workspace --all-targets --locked -- -D warnings`) when a `.rs` file, `Cargo.toml` or `Cargo.lock` changed. Both steps are the ones the `hk` Builtin gives a consumer. The Builtin's `test` step is left out on purpose: it runs the whole workspace, and this repository excludes `scaffold-features` and needs a built CLI for it, so the tests stay with [validation.md](validation.md) and CI.

Pre-push also runs `branch-skew` on every push: `.github/scripts/check-branch-skew.sh`, rendered by the `branch-skew` Builtin, fetches `origin main` and refuses the push when `main` changed a file the branch also changes, because CI tests the merged tree and the hook tested the branch alone. Merge `origin/main`, resolve, run the checks again and push. It is silent offline, on `main` and when `origin/main` is already an ancestor ([workflow-layer.md](../../docs/workflow-layer.md#the-branch-skew-builtin)).

Pre-push also runs `skills-audit`, this repository's own step, when a file under `.agents/skills/` changed: `.github/scripts/audit-skills.sh`, the script of CI's `Audit skills` job, which fails on a structure error or a grade below B. `pantheon-skill-auditor` is not pinned in `mise.toml`, so without it or `jq` on the `PATH` the step prints that it is skipping and passes; CI is the gate ([agent-skills.md](../../docs/agent-skills.md#running-the-auditor)).

Hooks are installed with `hk install`, which installs both; run it once per clone, or the checks above do not run. Let every hook run, and bypass one only when explicitly requested.

`hk` is pinned `lazy` in the mise config, because it publishes no Intel macOS build and a hard pin would fail `mise install` for every other tool on that machine. Where it is not installed, install it before relying on the hooks: `mise install --include-lazy`, or `brew install hk` on an Intel Mac.
