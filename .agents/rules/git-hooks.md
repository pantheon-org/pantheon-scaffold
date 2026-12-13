# Git hooks

Pre-commit runs through `hk` (`hk.pkl`): `rustfmt` on Rust files, `actionlint` on workflows, `pkl eval` on every package module, `shfmt` on the hand-written scripts under `.github/scripts/`, and the `contract-schema` guard. `rustfmt` and `shfmt` rewrite the files and stage them; the others only check. The package's own scripts are byte-for-byte `pantheon-adr`'s, so they are not formatted.

Pre-push runs `clippy` (`cargo clippy --workspace --all-targets --locked -- -D warnings`) when a `.rs` file, `Cargo.toml` or `Cargo.lock` changed. Both steps are the ones the `hk` Builtin gives a consumer. The Builtin's `test` step is left out on purpose: it runs the whole workspace, and this repository excludes `scaffold-features` and needs a built CLI for it, so the tests stay with [validation.md](validation.md) and CI.

Hooks are installed with `hk install`, which installs both; run it once per clone, or the checks above do not run. Let every hook run, and bypass one only when explicitly requested.

`hk` is pinned `lazy` in the mise config, because it publishes no Intel macOS build and a hard pin would fail `mise install` for every other tool on that machine. Where it is not installed, install it before relying on the hooks: `mise install --include-lazy`, or `brew install hk` on an Intel Mac.
