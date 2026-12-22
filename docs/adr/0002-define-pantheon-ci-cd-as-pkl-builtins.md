# ADR-0002: Define the CI/CD of the pantheon repositories as pkl Builtins rendered from one scaffold.pkl

- **Status:** Accepted
- **Date:** 2026-11-10
- **Provenance:** Inferred on 2026-12-06 from [refocus-2026-11-10.md](../refocus-2026-11-10.md), the README and the git history. The owner refocused the repository on 2026-11-10.
- **Legacy refs:** N6 (amended)

## Context

The repository was created on 2026-11-07 after feasibility spikes. Its scope then also covered repository governance (desired rulesets, merge settings, a weekly drift workflow), and an earlier plan (N6) ruled out Presets and said custom Builtins would be a separate package. Nothing had been applied to a real repository.

## Decision

The repository does one job: it defines the GitHub CI/CD of the `pantheon-*` repositories in pkl and renders it from one `scaffold.pkl` per repository, in the style of hk's `hk.pkl`. Any workflow, hook or tooling file a repository needs is ported into the package as a **Builtin**, whatever language the repository uses. A repository may add **Presets**, local custom versions of a Builtin ([ADR-0006](0006-customise-builtins-with-presets.md)). A small runner renders the files and keeps them in sync ([ADR-0003](0003-write-the-runner-in-rust-and-evaluate-pkl-with-the-pinned-binary.md)). `init` starts a new project and `migrate` brings an existing one under the scaffold ([ADR-0017](0017-adopt-existing-repositories-with-migrate.md)). The first pass covers `pantheon-adr`, `pantheon-journal`, `pantheon-skill-auditor` and `pantheon-agentic-harness-dev-kit`.

The consumer config file was renamed to `scaffold.pkl` on 2026-11-14 (#120).

## Alternatives considered

- **Keep governance in scope.** Dropped: it was never applied to a real repository. The code is archived and ruleset drift is no longer checked. The rulesets remain importable files in `.github/rulesets/`, applied by hand.
- **Custom Builtins as a separate package, no Presets (N6).** Reversed: the owner wants a repository to add to or override a Builtin locally. `add`, `remove` and a TUI stay out.
- **Out of scope:** pklr, Windows, GitLab and `self-update`.

## Consequences

- No repository has adopted the package yet; adoption stays each owner's decision ([adopting.md](../adopting.md)).
- Spike and proof evidence and the governance code live under [`archive/`](https://github.com/pantheon-org/pantheon-scaffold/blob/e0fd789a7c00ee52086384eab88b5d2003b17310/archive/README.md); the state before the move is the tag `pre-refocus`.
- Scope questions are answered by the charter: a request outside it needs a new ADR or a [not-doing](../not-doing.md) entry.

## Evidence

- [refocus-2026-11-10.md](../refocus-2026-11-10.md), [README.md](../../README.md)
- #63 (the charter), #64 (archive), #120 (rename)
