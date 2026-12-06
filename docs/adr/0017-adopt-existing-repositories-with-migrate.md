# ADR-0017: Adopt existing repositories with `migrate`, and replace stale drift only on a clean git tree

- **Status:** Accepted
- **Date:** 2026-11-13
- **Provenance:** Inferred on 2026-12-06 from [migrate.md](../migrate.md), [migrate-accept-builtins-design.md](../migrate-accept-builtins-design.md) (decisions D1 to D8, reviewed and answered by the owner on 2026-11-13) and [migrate-dry-runs.md](../migrate-dry-runs.md). `init` landed in #99, `migrate` in #103, `--as-presets` in #104, `--accept-builtins` in #107.

## Context

The charter ([ADR-0002](0002-define-pantheon-ci-cd-as-pkl-builtins.md)) needs a path for repositories that already have their own files. The dry runs on the four `pantheon-*` repositories found 20 drifted files: 19 stale, 1 caused by a missing option.

## Decision

`init` writes `scaffold.pkl` once for a new project and refuses to overwrite anything. `migrate` classifies every file as `identical`, `drifted`, `new`, `seed-kept`, `external` or `per-repo`, and writes nothing without `--write`, which is refused while a file has drifted. Two opt-ins resolve drift: `--as-presets` keeps each drifted file as a Preset ([ADR-0006](0006-customise-builtins-with-presets.md)); `--accept-builtins` replaces **every** drifted file or none, with no `--only`. `--accept-builtins --write` needs a git work tree whose tracked tree is clean and in which every drifted file is tracked, otherwise exit 3 before anything is written; git then holds the old content and its diff is the record. The two flags cannot be combined.

## Alternatives considered

- **`--only`.** Rejected: `apply` refuses any existing file that differs and is not on the adopt list, so accepting some files while another stays drifted can never succeed. Revisit when a real adoption must accept some files and keep one as a Preset.
- **Adopt outside git.** Rejected: `apply` does not restore an overwritten file if a later write fails. Revisit if a repository must be adopted outside git.

## Consequences

- `migrate` cannot tell stale drift from a deliberate change; the owner reads the git diff before committing.
- A file that drifts because an option (`--features`, `--composite-action`, `--git-dependency-ignore`) was not given would be replaced with the wrong render. Set every option first.
- Smaller Presets from a difference (a changed `timeout-minutes`) are not built (task 5.4b).

## Evidence

- [migrate.md](../migrate.md), [init.md](../init.md), [migrate-accept-builtins-design.md](../migrate-accept-builtins-design.md), [migrate-dry-runs.md](../migrate-dry-runs.md)
- #99, #103, #104, #106, #107
