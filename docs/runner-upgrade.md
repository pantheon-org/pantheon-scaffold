# `upgrade`: moving a repository to a new package and runner version

`pantheon-scaffold upgrade <version> [--root <dir>] [--config <file>] [--dry-run] [--force] [--no-render] [--strict]`

`--config` names the config, relative to the root. Without it, `upgrade` works on the one config in the root: `scaffold.pkl`, `.scaffold.pkl` or `.scaffold/config.pkl` ([ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)). Two of them is an error naming both, and nothing changes. The steps below say `scaffold.pkl` for whichever it is.

Added in phase 2b, wave B2. It was built and tested against a faked release (a local server, plus fake `mise` and `gh` programs). The release pipeline's `verify-release` job runs `upgrade --dry-run` against the real release, which is the first time the real download and the real attestation check are used. See [release-process.md](release-process.md). Since 13-11-2026 it has also been run for real, not as a dry run, from one published release to the next with a Preset present: see [Checked on the real releases](#checked-on-the-real-releases) below.

## What it does, in order

1. Reads the current pins and refuses a version that is not a version, the version already pinned, or an older one (unless `--force`).
1a. Reads `scaffold.pkl` for `options.releaseAutomerge`. When it is unset, notes that it will add `releaseAutomerge = "variable"` in step 5 (the report gains the line `scaffold.pkl: added releaseAutomerge = "variable"`, also in a `--dry-run`, which writes nothing) and warns that the default changed from `variable` to `always`, that the Monday schedule will now merge the release PR and publish a release, and the line that keeps the old behaviour (`releaseAutomerge = "variable"`). An explicit value is left alone and prints nothing. With `--strict`, that notice is a refusal (exit 3) and nothing is fetched or changed.
2. Downloads `checksums.txt` from the release (`https://github.com/pantheon-org/pantheon-scaffold/releases/download/v<version>/checksums.txt`, in sha256sum format).
3. Runs `gh attestation verify <file> --repo pantheon-org/pantheon-scaffold --signer-workflow pantheon-org/pantheon-scaffold/.github/workflows/release.yml --source-ref refs/tags/v<version> --deny-self-hosted-runners` on the exact file it downloaded, so the attestation must have been made by the release workflow, on GitHub-hosted runners, for the tag of the version asked for: an attestation from another workflow or another ref of the repository is refused. If that fails, nothing has been written. The arguments are built in `crates/scaffold-core/src/attestation.rs`, which `init` and `promote` use too.
4. Reads the checksum of `pantheon-scaffold@<version>` (the package metadata file, which is what pkl's `::sha256:` checks). A missing, repeated or malformed entry stops the upgrade.
4a. Lists the Presets that move with the config: every `.pkl` file under `presets/` or `.scaffold/presets/` next to it that imports the package gets the same version and checksum as the config's imports (a Preset left behind makes pkl stop with `Module version conflict`). A Preset with no import of the package, or already at the new version, is left alone. The report has one line per Preset (`presets/ci.pkl: 2 imports of the package`). See [presets.md](presets.md).
5. Rewrites, in one step: the `amends` line in `scaffold.pkl` (the tag, the file name and the checksum), **every `import` and `import*` of the same package in that file** (`Builtins.pkl` and the like, with the same version and checksum, so the render never mixes two versions of the package; an import of any other package or a local file is left alone), the runner pin for `github:pantheon-org/pantheon-scaffold` in `.mise.toml`, and, when `options.releaseAutomerge` is unset, `releaseAutomerge = "variable"` in the `options` block (or a new `options` block when the config has none), so the upgrade keeps the old manual release behaviour. If the pin rewrite is not possible (no such `amends` line, or more than one), nothing changes. The report says how many imports moved and that it added `releaseAutomerge`. Before 0.1.4 only the `amends` line moved, which broke the render of any consumer that imports the builtins (found in Phase 7). When `.mise.toml` is the file the package owns (`Builtins.miseFiles`) and still matches the manifest, `upgrade` records the text after the pin edit in the manifest, so the render that follows does not refuse it as a hand edit. A `.mise.toml` edited by hand keeps its old hash and is still refused. Before 0.1.5 the render in `upgrade` exited 3 for every such consumer (found by the Phase 7 benefit test).
5a. Evaluates the config as it now reads, with its Presets, before `mise` runs. If it cannot be evaluated, for instance because a Preset names a workflow or job that the new package no longer has, the upgrade stops with exit 1 and `scaffold.pkl does not evaluate with <version>, so nothing was changed:` followed by pkl's message, and `scaffold.pkl`, `.mise.toml`, the Presets and the manifest are put back as they were. It checks that the config evaluates, not that its contract is one this runner understands. `--dry-run` does not evaluate, because it writes nothing.
6. Runs `mise install` and then `mise lock`, so the lock file holds the checksums of the new runner for every platform. If either fails, `scaffold.pkl`, `.mise.toml` and `mise.lock` are put back exactly as they were (a lock file that did not exist is removed again). After `mise lock` the runner's entries in the lock are checked: a platform the runner is not built for, or the wrong asset for one it is, fails the upgrade and puts everything back too, with the `lockfile_platforms` setting to add (see [runner-install.md](runner-install.md)). `windows-x64` is checked against `pantheon-scaffold-windows-x64.exe`. When the lock names `windows-x64` (the repository set `options.windows`), the upgrade also warns, once for each tool the lock has no Windows asset for, and `--strict` leaves that warning as a warning: the lock is valid, only a Windows machine cannot install that tool (see [runner-install.md](runner-install.md#installing-on-windows)).
7. Runs `mise x -- pantheon-scaffold render <config> --root <dir>`, so the new runner does the render, and that runner checks the version rules itself. The write lock is released first so that render can take it.

`--dry-run` does steps 1 to 4 and prints what would change (including the `releaseAutomerge` line it would add) without writing. `--no-render` stops after step 6. A `--strict` refusal of an unset `releaseAutomerge` exits 3 before step 2; a successful `upgrade` prints the warning on stderr (a config that sets the option prints nothing).

## Exit codes

0 done, 1 error (nothing fetched, attestation failed, mise failed and was rolled back, no pin found), 2 usage. When the final render fails, the pins stay updated and `upgrade` exits with the render's own code (3 for a refused file, 4 for drift). Fix what the render reports and run `render` again.

## Limits

- The pin locations are in `crates/scaffold-core/src/pins.rs` and nowhere else, so a consumer that keeps the pin in a `PklProject` is a change to that one file (decision 45). The `.mise.toml` entry has to be on one line, as `"github:pantheon-org/pantheon-scaffold" = "x.y.z"` or with `version = "x.y.z"` inside an inline table. Multi-line tables are not read, and the runner says so rather than guessing.
- `PANTHEON_SCAFFOLD_RELEASE_BASE` replaces the download address, for tests and mirrors. The attestation is still checked against the repository's release workflow and the release tag, so a mirror cannot change what is trusted.
- Needs the `gh` CLI. Whether the consumer CI image has it, and what token it needs, was meant for a Security review of the release pipeline. That review did not happen: it is a recorded accepted risk (decision 78, see [release-process.md](release-process.md)).
- The tool key is `github:pantheon-org/pantheon-scaffold` (`RUNNER_TOOL` in `crates/scaffold-core/src/pins.rs`). It is the key of the published runner, and the release's `verify-release` job installs the runner through it.

## Going back to an older version

With `--force`, `upgrade` first moves back every file that a version newer than the target moved ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)), because the older package does not know the list. `--dry-run` lists those moves. It needs a clean tree for them, and if the current config cannot be evaluated it says so and moves nothing.

`upgrade <older> --force` moves the pins back, but the render that follows is refused with exit 3, because the package is older than the one that last rendered this repository (the version rule in [runner-lifecycle.md](runner-lifecycle.md)). Run it from the repository root with `<older>` replaced by a published version, for example `0.1.1`. `upgrade` does not pass `--force` on to the render: it would also overwrite hand edits. Run `pantheon-scaffold render scaffold.pkl --force` once the pins are back, and `check` then passes; `check` exiting 0 is the success check. This was run end to end for 0.1.3 back to 0.1.1 (Phase 7, [proof-report-0.1.3.md](evidence.md#release-proof)).

If the new package drops or renames an owned file, the render after an upgrade is also refused until the pin change is committed, because the runner deletes an orphan only from a clean tracked tree. Commit the pins, then run `render`.

## Checked on the real releases

On 13-11-2026, at the owner's request, an agent upgraded a throwaway git repository from 0.1.7 to 0.1.8 with the published 0.1.7 runner, against the real 0.1.8 release (a pre-release at the time), in an isolated tool environment on macOS arm64. The repository was made by `init --package-version 0.1.7` and had a real Preset, `presets/ci.pkl`, that imports the package by its published address and raises `timeout-minutes` of the `build-test` job of `rust-ci` to 30 (the example in [presets.md](presets.md)). Tool versions: `mise` 2026.11.1, `gh` 2.103.3, and `pkl` 0.32.2 for `init` and 0.33.0 for the rest (the version the rendered `mise.toml` resolves).

What held:

- `upgrade 0.1.8` exited 0. Its report named `presets/ci.pkl: 2 imports of the package`, the move of `pantheon.pkl` and of the runner pin in `mise.toml` from 0.1.7 to 0.1.8, and one re-rendered file.
- Both imports of the Preset, the `amends` line and the Builtins import carried 0.1.8 and one checksum, equal to the `pantheon-scaffold@0.1.8` line of the attested `checksums.txt`.
- `mise.lock` named only the three runner binaries, and the runner `mise` installed printed 0.1.8.
- `check` exited 0, listed `preset presets/ci.pkl`, and printed no "changed since the last render" warning. The manifest held a new hash of the Preset, `rust-ci.yml` still had `timeout-minutes: 30`, and a second `render` wrote 0 files.
- Only six files differed from the committed state: `pantheon.pkl`, `presets/ci.pkl`, `mise.toml`, `mise.lock`, `.pkl-gen/manifest.json` and `.github/dependabot.yml`. The last one changed because the only package change between the two releases is the Dependabot exclusion list.
- The one-week `minimum_release_age` in the rendered `mise.toml` did not stop `mise install` of the exact 0.1.7 and 0.1.8 pins, although both releases were less than a week old.

What it did not exercise:

- The path in step 5a that stops with exit 1 when the new package breaks a Preset: `rust-ci` and `build-test` exist in both releases.
- Downgrade, `detach` and `migrate`.
- Running the runner on a platform other than macOS arm64. The lock covered linux-x64, linux-arm64 and macos-arm64.
