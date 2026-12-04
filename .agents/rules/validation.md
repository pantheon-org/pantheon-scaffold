# Validation commands

Run these before finishing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --exclude scaffold-features --locked
cargo build -p scaffold-cli && SCAFFOLD_BIN=target/debug/pantheon-scaffold cargo test -p scaffold-features
bash .github/scripts/check-toolchain-version.sh
rumdl check .
```

`rumdl` (config in `.rumdl.toml`) is not pinned in `mise.toml`: install it yourself. Rust is 1.96.1. The version is named in `rust-toolchain.toml`, `mise.toml` (or `.mise.toml` where the package owns the pins) and the rustup steps in `.github/workflows/ci.yml`, and the three must agree; `check-toolchain-version.sh` reads `.mise.toml` when it exists and `mise.toml` otherwise, and fails CI when they disagree. Other tools are pinned in `mise.toml` (`mise install --locked`).

These commands are the minimum, not the whole of CI. When a change can alter what a repository renders (anything under `pkl/`, the fixtures or the option matrix), also run the frozen-baseline snapshot and compare, as [rendered-files.md](rendered-files.md#the-frozen-baseline) says. A CI failure that none of these commands reproduces is written down in [failures.md](failures.md).
