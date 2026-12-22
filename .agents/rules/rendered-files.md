# Rendered files

Most workflow, hook and tooling files in this repository are rendered from the Builtins by its own `.scaffold/config.pkl`. Change the Builtin under `pkl/Builtins/`, not the rendered file, then render and commit both:

```bash
cargo run -p scaffold-cli -- render .scaffold/config.pkl --allow-local-package pkl
cargo run -q -p scaffold-cli --locked -- check .scaffold/config.pkl --allow-local-package pkl
```

CI runs `check` and fails when a rendered file drifts. `release.yml` and `release-please-config.json` are hand-written (see `docs/release-process.md`).

## The frozen baseline

The `Baseline render` job renders 61 configurations — this repository, every `crates/scaffold-package-tests/fixtures/*/scaffold.pkl` and an option matrix — and compares them with `crates/scaffold-release/baseline/baseline.json`. A change that deliberately alters what one of them renders fails that job until the snapshot is refreshed in the same commit:

```bash
cargo build -p scaffold-release
rm -rf /tmp/candidate
./target/debug/scaffold-release baseline snapshot . target/debug/pantheon-scaffold /tmp/candidate
./target/debug/scaffold-release baseline compare crates/scaffold-release/baseline/baseline.json /tmp/candidate
./target/debug/scaffold-release baseline freeze /tmp/candidate > crates/scaffold-release/baseline/baseline.json
./target/debug/scaffold-release baseline compare crates/scaffold-release/baseline/baseline.json /tmp/candidate
```

The last `compare` must report `0 differences`. The `compare` before the freeze names the configurations and files that moved, which is the evidence to check that nothing else did. Add a sentence to the refresh history in `crates/scaffold-release/baseline/README.md` saying how many configurations changed and in which files, and the same in the pull request's Notes. When the change is not intended, the same output is the bug report.
