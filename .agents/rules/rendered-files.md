# Rendered files

Most workflow, hook and tooling files in this repository are rendered from the Builtins by its own `scaffold.pkl`. Change the Builtin under `pkl/Builtins/`, not the rendered file, then render and commit both:

```bash
cargo run -p scaffold-cli -- render scaffold.pkl --allow-local-package pkl
cargo run -q -p scaffold-cli --locked -- check scaffold.pkl --allow-local-package pkl
```

CI runs `check` and fails when a rendered file drifts. `release.yml` and `release-please-config.json` are hand-written (see `docs/release-process.md`).
