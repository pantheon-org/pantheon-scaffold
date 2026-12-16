# ADR-0032: Warn about a tracked cache folder from the rendered script

- **Status:** Accepted
- **Date:** 2026-12-15
- **Provenance:** Decided by thoroc in the project thread on 2026-12-15 ("209 go"), approving issue #209 as written: an on-by-default `no-cache-files` Builtin whose Consumer impact section asks for enforcement, a warning from `upgrade` and `doctor`, and a migration path, under the rule of #394. How the runner learns the folder list (from the rendered script) was chosen in the pull request that adds this file.

## Context

The `no-cache-files` Builtin is on for every consumer and fails the pull request of any repository that already tracks a folder on its list. The rule of #394 says such a change ships with a warning before the failure, and #209 puts that warning in `render` (which `upgrade` ends in) and `doctor`. So the runner has to know the folder list, which depends on `options.ecosystem` and may be changed by a Preset. Until now `doctor` read the config only, never the disk, and the runner never read the content of a rendered file to decide what to say.

## Decision

The runner reads the folder list from the rendered script: the `cache_dirs="..."` line of `.github/scripts/check-no-cache-files.sh` in the contract. It lists the files git tracks under `--root`, matches them the way the script does, and prints one `warning:` line per tracked cache folder, with the fix, from `render` before it writes and from `doctor`. The warning never changes an exit code or `doctor`'s verdict. A contract without the script, a script without the line, and a root that is not a git work tree give no warning. The script is a template whose one value, `cacheDirs`, fills that line, and its header says the runner reads it.

## Alternatives considered

- **A contract field with the list.** The contract is `deny_unknown_fields`, so a new field is a contract change that every older runner refuses, with a schema regeneration and an ADR of its own, for one list of strings.
- **A hidden `doctor.cacheFolders` member, read with a second pkl evaluation.** It keeps the contract as it is, but adds a pkl run to every render, and a Preset that changes the script's `cacheDirs` would leave the warning reading the unchanged list.
- **Running the rendered script from the runner.** It would give the CI job's answer by construction, but the runner would start executing shell the package ships, a new trust boundary for a warning.

## Consequences

The warning, the `hk` step and the CI job read one list, and a Preset that changes the script changes all three. The matching exists twice, in Rust and in the script; the `cache_folders` unit tests and `pkl/Builtins/no-cache-files/tests/check-no-cache-files.bats` hold the same cases (whole names, any depth, a name with a slash, the outermost match), so a change to one shows in the other's tests. The line format is a contract between the asset and the runner that no schema checks: `crates/scaffold-package-tests/tests/no_cache_files.rs` reads the line from every ecosystem's render. `doctor` now reads which files git tracks, which `docs/doctor.md` says.

## Evidence

- [workflow-layer.md, the no-cache-files Builtin](../workflow-layer.md#the-no-cache-files-builtin), [doctor.md](../doctor.md#what-it-reports), [adopting.md, Upgrading](../adopting.md#upgrading)
- `crates/scaffold-core/src/cache_folders.rs`, `pkl/Builtins/no-cache-files/`, `pkl/Builtins/no-cache-files/tests/no-cache-files.feature`
- Issues #209 and #394
