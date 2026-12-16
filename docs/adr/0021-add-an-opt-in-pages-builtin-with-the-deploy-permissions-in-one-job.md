# ADR-0021: Add an opt-in `pages` Builtin that keeps the deploy permissions in one job

- **Status:** Proposed
- **Date:** 2026-12-06
- **Provenance:** Inferred on 2026-12-06 from [workflow-layer.md](../workflow-layer.md), `pkl/Config.pkl`, `pkl/Builtins/pages/tests/pages.feature` and `crates/scaffold-package-tests/tests/pages.rs`. The commit message of #223 has no body, so no reason was recorded; the design below is read from what was built. The owner should confirm why a `pages` Builtin was wanted.

## Context

A repository that builds a static site and publishes it to GitHub Pages needs a workflow for it, and the package had none.

## Decision

`Builtins.pages(options)` renders `.github/workflows/pages.yml`, and renders nothing until `options.pages` is set to a `Pages` value. It is not a toggle.

- A mise task builds the site (`buildTask`, default `build`; an optional `installTask` runs first), and the folder it writes (`artifactPath`, default `public`) is uploaded.
- The build runs on every pull request, every push to `main` and by hand. The deploy is by hand on `main` (`deploy = "dispatch"`, the default) or on every push to `main` (`deploy = "push"`).
- Only the deploy job holds `pages: write` and `id-token: write`, behind the `github-pages` environment. The build configures and uploads the site only when a deploy runs, so a pull request builds without touching Pages storage.
- `needs` names jobs of the same workflow that the build waits for. A job another workflow renders is not in `pages.yml`, so a repository that wants a gate adds one with a [Preset](0006-customise-builtins-with-presets.md) and lists its id.
- The three Pages actions are new entries in `pkl/Pins.pkl`, each the commit of a release tag, so `update-pins` keeps them current. `Job.environment` is new in the typed job class.
- A `pages` value with `"pages"` left out by `options.without` is an error ([ADR-0020](0020-leave-builtins-out-with-options-without.md)).

## Alternatives considered

None recorded.

## Consequences

- The permission split follows [ADR-0018](0018-build-release-tooling-in-a-job-with-no-token.md): the job that runs the build holds no deploy token.
- Pins are checked by `update-pins` ([workflow-layer.md](../workflow-layer.md)), so the three actions move with the rest.
- The Builtin is tested by structure (`pages.rs`, including `actionlint`) and by `pkl/Builtins/pages/tests/pages.feature`. No repository has adopted the package yet, so no real site has been deployed with it.

## Evidence

- [workflow-layer.md](../workflow-layer.md#the-pages-builtin), [feature-toggles.md](../feature-toggles.md)
- #223; `pkl/Builtins/pages/Builtin.pkl`, `crates/scaffold-package-tests/tests/pages.rs`, `pkl/Builtins/pages/tests/pages.feature`
