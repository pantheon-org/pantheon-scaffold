# ADR-0059: Depend on no external Pkl package for Builtin configs

- **Status:** Accepted
- **Date:** 2026-12-22
- **Provenance:** Decided by the repository owner on 2026-12-22, ruling on the combined recommendation of the four
  evaluations of the spike #509 (#510 to #513); recorded in the change that adds this file.

## Context

[ADR-0043](0043-generate-builtin-configs-from-pkl-code.md) generates Builtin configs from Pkl code and builds TOML as Pkl
strings, because Pkl 0.32.2 has no `TomlRenderer`. Its alternatives did not consider
[pkl-pantry](https://github.com/apple/pkl-pantry), Apple's monorepo of shared Pkl packages, which publishes a TOML renderer,
GitHub Actions and Dependabot models and some twenty other packages. Without a decision, a session could add a pantry
dependency or vendor a package ad hoc. The spike #509 evaluated every pantry package at commit `04f6396` (2026-12-17) on the
pinned Pkl 0.32.2, against the bytes the Builtins render at `60edacb`.

## Decision

The package depends on no external Pkl package. Builtin configs, TOML included, stay hand-built in Pkl as ADR-0043
describes, and `pkl/PklProject` declares no dependencies. No pkl-pantry package is consumed, either as a `PklProject`
dependency or as a vendored copy. This sits beside ADR-0043 and does not change it.

## Alternatives considered

- **Render the TOML files with `pkl.toml@1.0.3`.** None of the 11 TOML files the Builtins render comes out byte for byte:
  the renderer cannot emit comments, puts every array on one line, renders inline tables as sections, drops empty arrays,
  and loses trailing newlines in multi-line strings, which changes `.pr_agent.toml`'s value. Its `.mise.toml` breaks
  `check-toolchain-version.sh`. Adopting it would refresh 40 of the 61 baseline configurations and strip the comments from
  every consumer's owned TOML files ([#510](https://github.com/pantheon-org/pantheon-scaffold/issues/510#issuecomment-7931937848)).
- **Model workflows with `com.github.actions`, `com.github.actions.contrib` or `io.github.typesafegithub`.** 24 of the 27
  rendered workflows fit its types but none is byte-identical, and 3 do not fit: it types `cancel-in-progress` as `Boolean`
  and lacks two issue events. It has nothing for the scaffold's headers, path gating, watcher jobs or pin records, and its
  checks largely repeat `actionlint` ([#511](https://github.com/pantheon-org/pantheon-scaffold/issues/511#issuecomment-7931938288)).
- **Pin actions with `pkl.github.dependabotManagedActions`.** It resolves commits over the network during evaluation,
  keeps a second copy of each pin beside `Pins.pkl`, and writes a `dependabot.yml` that bumps rendered workflows. That
  contradicts [ADR-0036](0036-let-gh-actions-lock-own-action-pinning-in-rendered-workflows.md) and the owned-file rule
  ([#511](https://github.com/pantheon-org/pantheon-scaffold/issues/511#issuecomment-7931938288),
  [#512](https://github.com/pantheon-org/pantheon-scaffold/issues/512#issuecomment-7931938695)).
- **Render `dependabot.yml` with `com.github.dependabot`.** Its output parses to the same data, but its keys follow the
  package's class order and it adds a trailing newline, so 30 baseline configurations and every Dependabot consumer's owned
  file would change. Its schema checks guard only values the Builtin fixes in code
  ([#512](https://github.com/pantheon-org/pantheon-scaffold/issues/512#issuecomment-7931938695)).
- **Use the remaining packages.** The other 24 (Kubernetes, Prometheus, OpenAPI, CSV, tables, JSON Schema and others) meet
  no need the scaffold has. `org.json_schema` would add a fourth copy of the contract schema that checks less than the
  runner's validator ([#513](https://github.com/pantheon-org/pantheon-scaffold/issues/513#issuecomment-7931939157)).
- **How a package would be consumed, if one were adopted.** A `PklProject` dependency needs a committed
  `PklProject.deps.json`; a consumer then fetches it from `pkg.pkl-lang.org` on a cold cache, the checksum is checked on
  download only, and this repository's own folder-mode render cannot resolve it until the runner passes a project
  directory. Vendoring avoids all three, but brings Apache-2.0 header, licence and NOTICE obligations and a copy kept in
  step by hand ([#510](https://github.com/pantheon-org/pantheon-scaffold/issues/510#issuecomment-7931937848)).

## Consequences

- Rendering stays offline and byte-stable, and the frozen baseline does not move. No runner, release or `verify-release`
  change is needed.
- The scaffold keeps maintaining its own TOML string builders, workflow model and Dependabot model, and gets none of the
  pantry's typed validation.
- Each refused package group has an entry in [docs/not-doing.yaml](../not-doing.yaml) naming the event that would reopen
  it: `no-pkl-toml-renderer`, `no-pkl-pantry-github-actions-model`, `no-pkl-pantry-dependabot-managed-actions` and
  `no-pkl-pantry-dependabot-config`.
- A later proposal to adopt a pantry package must also check its `minPklVersion` against the Pkl pin: the current
  `org.json_schema`, `org.json_schema.contrib`, `k8s.contrib` and `k8s.contrib.crd` already need Pkl 0.33 (`pkl:net`).

## Evidence

- Spike: [#509](https://github.com/pantheon-org/pantheon-scaffold/issues/509), with its evaluations
  [#510](https://github.com/pantheon-org/pantheon-scaffold/issues/510#issuecomment-7931937848),
  [#511](https://github.com/pantheon-org/pantheon-scaffold/issues/511#issuecomment-7931938288),
  [#512](https://github.com/pantheon-org/pantheon-scaffold/issues/512#issuecomment-7931938695) and
  [#513](https://github.com/pantheon-org/pantheon-scaffold/issues/513#issuecomment-7931939157).
- [ADR-0043](0043-generate-builtin-configs-from-pkl-code.md), [ADR-0036](0036-let-gh-actions-lock-own-action-pinning-in-rendered-workflows.md).
- `pkl/PklProject`, which declares no dependencies.
- [docs/not-doing.yaml](../not-doing.yaml).
