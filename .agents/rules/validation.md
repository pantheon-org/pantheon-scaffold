# Validation commands

Run these before finishing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --exclude scaffold-features --locked
cargo build -p scaffold-cli && SCAFFOLD_BIN=target/debug/pantheon-scaffold cargo test -p scaffold-features
rumdl check .
```

`rumdl` (config in `.rumdl.toml`) is not pinned in `mise.toml`: install it yourself. Rust is 1.96.1. The version is named in `rust-toolchain.toml`, `mise.toml` and the rustup steps in `.github/workflows/ci.yml`, and the three must agree. Other tools are pinned in `mise.toml` (`mise install --locked`).
