# Runner lifecycle: version rules, the cache, the known-bad list and `detach`

How the runner treats the package it renders from, over time. Added in phase 2b, wave B1. `upgrade` is in [runner-upgrade.md](runner-upgrade.md).

## The package version

A released package is loaded from a `package://` URI that carries its version. The package reports that URI in the contract (`packageUri`, set by `Config.pkl` from the module's own location), and the runner reads the version from it. A package loaded from a local folder has no `packageUri`, so none of the rules below apply to it.

A package URI with no readable version is an error, never ignored. A render whose version is not the one the manifest records ends by naming `settings check` ([adopting.md](adopting.md#the-github-security-settings)). After every render the runner records the version in the manifest as `packageVersion`, and the Presets the config applied as `presets` (path to hash; see [presets-design.md](presets-design.md)).

Each entry of the manifest also records the Builtin or Builtins that render the file (`builtins`), copied from the contract by `render`. A file no Builtin owns has none. `check` and `doctor` warn when an entry lacks the Builtins the contract names (the fix is a `render`, which rewrites only the manifest), and `check --strict` fails ([ADR-0051](adr/0051-record-the-builtin-behind-each-file-in-the-manifest.md)).

## Rules checked before anything is rendered

| Rule | Result |
|---|---|
| The package requires a newer runner than this one (`requires.runner`, raised by hand in the release that needs it) | Exit 1, "upgrade the runner". |
| The package is older than the version that last rendered this repository | `render` refuses with exit 3 unless `--force`. `check` only warns, because it writes nothing. A pre-release of the recorded version counts as older. |
| The package version is on the known-bad list | Warning with the reason. With `--strict`, exit 3 before anything is written. |
| The scaffold config leaves `options.releaseAutomerge` unset | `render` and `upgrade` warn that the default changed to `"always"` and name `releaseAutomerge = "variable"` to keep the old behaviour. With `--strict`, exit 3 before anything is written (`render`) or changed (`upgrade`). `upgrade` otherwise adds `releaseAutomerge = "variable"` to the config. |
| A required Security builtin is disabled (`securityBuiltins` in the contract) | Warning for each one. `--strict` does not change it. |
| The config sets a deprecated option (`deprecations` in the contract: `backlogReadiness`, `issueReview.fieldId`, #757) | Warning for each one, naming what to set or run instead. `--strict` does not change it in this release; the next release refuses it. |
| A workflow of the repository's own runs a tool a rendered Builtin also runs, or the tool of a Builtin that is switched off (`builtinTools` in the contract), and `duplicateIgnore` does not name it | `check` warns for each one. With `--strict`, exit 4. `migrate` reports it on a `duplicate` line ([migrate.md](migrate.md#a-workflow-that-duplicates-a-builtin)). |
| `options.localFiles` is set, and a workflow, script or action of the repository's own has no entry, or an entry covers none (`localFiles` in the contract, [ADR-0100](adr/0100-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md)) | `check` names each one and exits 4, with or without `--strict` ([adopting.md](adopting.md#local-files)). |
| `options.localFiles` is not set ([ADR-0102](adr/0102-ask-for-a-reason-for-local-files-at-adoption-and-warn-where-the-option-is-unset.md)) | `check` and `upgrade` warn, naming the files that would need a reason. With `--strict`, `check` exits 4. |
| The seeded `SECURITY.md` places the crates of `pantheon-agentic-harness-dev-kit` in a repository that does not have them ([ADR-0094](adr/0094-replace-an-unedited-seed-that-was-seeded-with-a-wrong-text-on-render.md)) | `check` warns, with the lines and the fix. With `--strict`, exit 4. `render` replaces the file when nobody edited it, with no warning; an edited one is kept with the same warning, and with `--strict` refused with exit 3 before anything is written. |

Versions are compared as semantic versions, not as text. A pre-release ranks below its release, so a runner `0.1.0-rc.1` is older than a requirement of `0.1.0`. Keep `requires.runner` at a version that pre-releases of the next release can meet: CI builds `0.0.1-ci.N` against the current requirement of `0.0.0`, and the smoke suite fails if it does not. `--repair` skips reading the manifest first, because it exists to fix one that cannot be read.

A package that needs a newer runner can fail inside pkl before this rule is reached, for example by reading a property or resource that this runner does not allow. So when `pkl eval` fails, the runner asks pkl for `requires.runner` on its own (`pkl eval -x output.value.requires.runner`, which evaluates nothing else of the contract) and, if this runner is older, prints "upgrade the runner" above the pkl error. A runner that meets the requirement, a requirement that cannot be read, and a failure to download the package all give the pkl error unchanged. Only that one read may load the `-x` expression, which pkl names `repl:text`, so only it adds `repl:` to the allowed modules. The read runs only after a failure, so a render that succeeds costs one pkl run as before. Runners released before this read existed (0.4.2 and older) still stop at the pkl error.

## The package cache

The runner passes `--cache-dir` to pkl, by default `.pkl-gen/cache` under the repository root (override with `--cache-dir <dir>`). A warm cache lets pkl render with no network, which is what spike S.1 showed. In consumer CI, keep the folder with `actions/cache` so an outage does not block the job. Add `.pkl-gen/cache/` to `.gitignore`.

## The known-bad list

A JSON document of `{ "versions": [{ "version": "x.y.z", "reason": "..." }] }` kept on the package repository's `main` branch (`known-bad.json`). The runner only fetches it when the package has a version.

1. It fetches the list (5 second limit) and writes it to `.pkl-gen/cache/known-bad.json`.
2. If the fetch fails or the text is not a valid list, it uses the cached copy and prints a note.
3. With no cache it uses the snapshot bundled in the runner (the repository's `known-bad.json`, compiled in when the binary is built, so it can be behind the list on `main`) and prints a note.

A failed fetch never stops a run. The list can only produce a warning, or a refusal with `--strict`. `PANTHEON_SCAFFOLD_KNOWN_BAD_URL` overrides the address, for tests and mirrors. The package repository publishes `known-bad.json` on `main`. If the fetch fails the runner falls back with a note.

## `detach`

`pantheon-scaffold detach [--root <dir>] [--dry-run] [--force]` ends management of a repository. It needs no scaffold config and no network.

- It deletes the manifest, and the cache, stage and lock folders under `.pkl-gen/`.
- It deletes the owned files the package marked `removeOnDetach` (the consumer upgrade workflow, which would fail on every run once detached). A file edited by hand is refused unless `--force`.
- Deleting those files goes through the same delete guard as a render (clean tracked tree, tracked files only, no sparse or partial checkout), without the exceptions a render has. With no such file, git is not needed.
- Every other file stays as a plain file. A later render adopts files that still match.
- Exit 0 done, 1 error (no manifest, lock held), 3 refused.

## The executable mode

`check` and `apply` take the contract's `Mode` from the filesystem bit on Linux and macOS. On Windows, and in a checkout whose `core.fileMode` is false (such as WSL on a Windows drive), they take it from the mode the git index records, through `scaffold_core::mode` ([ADR-0055](adr/0055-read-the-executable-mode-from-the-git-index-on-windows.md), Proposed). On that path `check` compares the index mode and skips an untracked file, which has none, and `apply` does not change the mode. `render` never stages: for a tracked file whose index mode differs from the contract, or a new file the contract wants executable, it prints a warning with the git command that fixes it (`git update-index --chmod=+x <path>` or `git add --chmod=+x <path>`), and under `--strict` it refuses before writing anything.
