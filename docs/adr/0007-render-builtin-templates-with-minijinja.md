# ADR-0007: Render Builtin templates with minijinja in the runner

- **Status:** Superseded by [ADR-0043](0043-generate-builtin-configs-from-pkl-code.md) (the structured-config part; script and Markdown templates stand)
- **Date:** 2026-11-14
- **Provenance:** Inferred on 2026-12-06 from [templates-design.md](../templates-design.md) (ten numbered decisions) and #119.

## Context

Builtins shipped toml, yaml and json files with `@@NAME@@` placeholders and values duplicated across files. Every changeable value needed one definition.

## Decision

Builtin files that vary are Jinja templates (`*.j2`) rendered by [minijinja](https://github.com/mitsuhiko/minijinja) in the Rust runner, with a context built in pkl and passed in. pkl has no Jinja engine, and the runner is the one place that already writes, checks and hashes files. A contract file carries `template` and `context` instead of `content`, and the two are mutually exclusive. `schemaVersion` went from 1 to 2 as a hard cut: an older runner refuses the package rather than write an empty file. Undefined variables are errors, autoescape is off, and a file is rendered once, when the contract is parsed, so check, apply, migrate, detach, upgrade and the manifest hash all see rendered text. Context values are strings, and a Preset replaces whole context keys. minijinja is pinned exactly (`=3.1.0`) with default features off.

## Alternatives considered

- **Render in pkl.** Not possible; no Jinja engine.
- **Merge nested context keys in a Preset.** Rejected: it hides which definition won.
- **Numbers in the context.** Rejected: a JSON number loses its form (`1.90` renders as `1.9`).

## Consequences

- A file whose body is itself a Tera or Jinja template must be a `content` file, not a template. [ADR-0010](0010-let-release-please-own-versions-and-do-not-adopt-git-cliff.md) rests on this for `cliff.toml`.
- Builtin templates can change with which other Builtins are present (#121).
- A runner older than the package cannot render it; `requiresRunner` says so ([ADR-0005](0005-generate-the-contract-schema-from-rust-types.md)).

## Evidence

- [templates-design.md](../templates-design.md), [templates-variables.md](../templates-variables.md)
- #119, #121
