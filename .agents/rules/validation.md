# Validation commands

Run these before finishing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --exclude scaffold-features --locked
cargo build -p scaffold-cli && SCAFFOLD_BIN=target/debug/pantheon-scaffold cargo test -p scaffold-features
bash .github/scripts/check-toolchain-version.sh
mise run test:shell
rumdl check .
```

`rumdl` (config in `.rumdl.toml`) is pinned in `mise.toml` (0.3.10), so `mise install --locked` installs the version these commands expect. Rust is 1.96.1. The version is named in `rust-toolchain.toml`, `mise.toml` (or `.mise.toml` where the package owns the pins) and the rustup steps in `.github/workflows/ci.yml`, and the three must agree; `check-toolchain-version.sh` reads `.mise.toml` when it exists and `mise.toml` otherwise, and fails CI when they disagree. Other tools are pinned in `mise.toml` (`mise install --locked`).

When a change touches a workflow Builtin, also run `zizmor --offline --min-severity high .github/workflows` with zizmor at the version in `pkl/Tools.pkl`, as the `zizmor` job does: an audit can crash on an expression with no finding listed, and actionlint does not see it.

These commands are the minimum, not the whole of CI. When a change can alter what a repository renders (anything under `pkl/`, the fixtures or the option matrix), also run the frozen-baseline snapshot and compare, as [rendered-files.md](rendered-files.md#the-frozen-baseline) says. A CI failure that none of these commands reproduces is written down in [failures.md](failures.md).

The contract guard runs inside the workspace tests. `contract.schema.json` is generated from the types in `crates/scaffold-core/src/contract.rs`: change a type, run the generator, and commit what it writes. When the change touches the contract, run the guard alone for a fast loop:

```bash
cargo run -p scaffold-core --example render-contract-schema --features schema
cargo test -p scaffold-core --lib contract_drift --features schema --locked
cargo test -p scaffold-core --lib contract_schema --features schema --locked
cargo test -p scaffold-package-tests --test contract_schema --locked
```

[docs/contract-drift.md](../../docs/contract-drift.md) says what each guard compares, and why the schema, the runner and the package must change together.
