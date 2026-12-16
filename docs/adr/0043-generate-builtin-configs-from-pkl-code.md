# ADR-0043: Generate Builtin config files from Pkl code

- **Status:** Proposed
- **Date:** 2026-12-16
- **Provenance:** Recommended in the change that adds this file, from issues [#496](https://github.com/pantheon-org/pantheon-scaffold/issues/496) and [#497](https://github.com/pantheon-org/pantheon-scaffold/issues/497). The owner has not yet confirmed the decision.

## Context

A Builtin config was generated two ways. `dependabot`, `renovate` and `release-please` build their
config as Pkl values rendered with `JsonRenderer` or `YamlRenderer`, and `pr-agent` builds its TOML as a
Pkl string. Twenty-two other config templates across fourteen Builtins were `.j2` assets shipped as
`template` + `context` and rendered by the Rust runner with minijinja ([ADR-0007](0007-render-builtin-templates-with-minijinja.md)).
The template split puts each config in three places (the `.j2` asset, the Pkl context mapping and the
runner's minijinja pass), keeps the branching logic in Jinja outside Pkl's type checker, and makes
configs inconsistent across Builtins. Pkl 0.32.2 has `JsonRenderer` and `YamlRenderer` but no
`TomlRenderer` (`new TomlRenderer {}` fails with `Cannot find type TomlRenderer`).

## Decision

A structured config file a Builtin ships is generated in its Pkl module as
`GenFiles.GenFile { content = ... }` and shipped as `content`, not as `template` + `context`. JSON and
YAML configs model their values in Pkl and use `JsonRenderer` / `YamlRenderer` where that preserves the
document; TOML is built as a Pkl string with string-returning helpers that keep the comments, key
order, spacing and values exactly. Script and Markdown `.j2` assets stay Jinja templates rendered by
the runner for now.

This supersedes the structured-config part of [ADR-0007](0007-render-builtin-templates-with-minijinja.md).
Rendered bytes stay identical where practical, so a conversion needs no rendered-file migration. A
Preset changes a converted file with `Presets.amendFile`; `Presets.amendContext` fails because the file
is not a template.

## Alternatives considered

- **Keep the structured configs as `.j2` templates.** Rejected in issue #496: the config stays split
  across an asset, a context mapping and the runner, and its branch logic sits in Jinja outside Pkl's
  type checker.
- **Render TOML with a Pkl `TomlRenderer`.** Unavailable in Pkl 0.32.2 (`new TomlRenderer {}` fails with
  `Cannot find type TomlRenderer`), so TOML is built as a Pkl string instead.

## Consequences

- Config logic lives in the Builtin's Pkl module and is type-checked with the package; there is no
  separate context mapping to keep in step.
- The runner still needs minijinja for the script and Markdown `.j2` assets.
- `Presets.amendContext` on a converted file fails and names `amendFile`; `docs/presets.md` and the
  `docs/adopting.md` Upgrading entry tell consumers to use `amendFile`.
- Rendered bytes are unchanged, and `crates/scaffold-package-tests/tests/templates.rs` asserts the
  converted files carry `content` and no `template` or `context`.

## Evidence

- Issues [#496](https://github.com/pantheon-org/pantheon-scaffold/issues/496) and
  [#497](https://github.com/pantheon-org/pantheon-scaffold/issues/497).
- [`pkl/Builtins/rust-toolchain/Builtin.pkl`](../../pkl/Builtins/rust-toolchain/Builtin.pkl),
  [`pkl/Builtins/rumdl/Builtin.pkl`](../../pkl/Builtins/rumdl/Builtin.pkl),
  [`pkl/Builtins/release/Builtin.pkl`](../../pkl/Builtins/release/Builtin.pkl) and
  [`pkl/Builtins/secrets/Builtin.pkl`](../../pkl/Builtins/secrets/Builtin.pkl).
- [`docs/presets.md`](../presets.md), [`docs/adopting.md`](../adopting.md),
  [`crates/scaffold-package-tests/tests/templates.rs`](../../crates/scaffold-package-tests/tests/templates.rs).
- [ADR-0007](0007-render-builtin-templates-with-minijinja.md) (structured-config part superseded).
