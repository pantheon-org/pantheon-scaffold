# The tooling layer

The files the four Rust repositories share for local tooling, rendered by `Builtins.toolingFiles(options)` and `Builtins.baseFiles()`. Phase 3 of the plan. This page grows wave by wave: wave A (verbatim files) is here, `mise.toml` and the hook steps follow.

## Wave A: verbatim files

Every file but one is copied byte for byte from `pantheon-adr` at commit `1e2fd46`, and a test compares the git blob hash of what pkl renders with the pinned upstream blob (`crates/scaffold-package-tests/upstream/tooling-blobs.json`). All nine files were identical in the four repositories when they were read (baseline SP-0.1, re-checked on 08-11-2026).

The exception is `.rumdl.toml`. It differs from `pantheon-adr`'s file in two places, both at the end of the configuration. Since 0.1.9 it ends with one `[per-file-ignores]` table that exempts the pull request template from MD041 ("first line should be a level 1 heading"). That template starts with an HTML comment and a level 2 heading, so the rule can never pass for it, and the rendered hook failed the first commit of a new project (found on 13-11-2026, in a check of the real 0.1.7 and 0.1.8 releases). The pattern is `**/pull_request_template*.md`, which covers `.github/pull_request_template.md` and the two assets the `pull-request-template` builtin renders; since issue #246 it starts with `**/` because a literal path inside a dot-directory does not match in rumdl 0.3.x. The rule stays on for every other file. The `[global]` `exclude` list also drops `CHANGELOG.md` (release-please writes it) and keeps `target/**` for a Rust repository. It no longer drops `archive/**`: the package assumes no archive folder ([ADR-0063](adr/0063-retire-archive-and-cite-its-evidence-from-docs-evidence.md)), and a repository that keeps one adds the exclusion with a Preset ([adopting.md](adopting.md#upgrading)). The test reverses both changes, checks that the table occurs once, and compares what is left with the pinned blob, so any other difference from `pantheon-adr`'s file still fails.

`rumdl` itself is pinned in the package's `.mise.toml` from `Tools.pkl`, and in this repository's `mise.toml`, so the version the hook runs is the version the lock file holds.

| File | Mode | Comes from |
|---|---|---|
| `.github/scripts/agnix-assemble-comment.sh`, `agnix-file-issues.sh`, `agnix-introduced-errors.sh` | 0755 | `toolingFiles(options)` |
| `.github/scripts/auto-rebase.sh`, `check-commit-types.sh`, `release-automerge.sh`, `sync-labels.sh` | 0755 | `toolingFiles(options)` |
| `.github/scripts/cargo-deny.sh`, `check-inline-scripts.sh` | 0755 | `baseFiles()` (phase 2a) |
| `.github/scripts/mitts-or-cargo.sh` | 0755 | `toolingFiles(options)` when `options.mittsHook` or `options.mittsCi` is on ([below](#testing-through-mitts)) |
| `.rumdl.toml`, `.claude/settings.json` | 0644 | `toolingFiles(options)` |
| `clippy.toml` | 0644 | `toolingFiles(options)` when `options.rustComplexity` is on: the thresholds of the `rust-complexity` Builtin (`docs/workflow-layer.md`) |

Those are the nine shared scripts: seven from `toolingFiles(options)` and two from `baseFiles()`. `check-toolchain-version.sh` (also from `baseFiles()`) and `tag-release.sh` (which differs between repositories) are not part of the nine. Since the mise file split, `check-toolchain-version.sh` reads the rust pin from `.mise.toml` rather than `mise.toml`, so it is no longer byte for byte the `pantheon-adr` copy; its test checks that one difference instead of the upstream blob.

### One named difference: `sync-labels.sh` is executable

In all four repositories `sync-labels.sh` is committed as `100644`, and its workflow runs it as `bash .github/scripts/sync-labels.sh`, so the bit has never mattered. The plan says the nine scripts are executable, so it is rendered `0755` like the other eight. In a repository that adopts the package, `check` reports one mode difference for it until the bit is committed (`git update-index --chmod=+x`). `crates/scaffold-package-tests/tests/tooling.rs` asserts it is the only script that differs.

## The executable bit as git records it

The runner never reads the git index (it calls git only for the delete guard). The plan's "CI check on `git ls-files -s`" is met a different way: in CI, `check` runs on a checkout, where the mode on disk is the mode in the index, so a committed mode that is wrong is reported as mode drift (exit 4). `crates/scaffold-package-tests/tests/mode_index.rs` shows this with real git: after a render and a commit `git ls-files -s` lists the nine scripts as `100755`, a fresh clone passes `check`, and a script committed as `100644` fails it with `mode`.

## Wave B: `mise.toml` and `.mise.toml`

`Builtins.miseFiles(options)` renders three files. The scaffold's pins live in an owned dotfile, so a repository can keep its own `mise.toml` as its build.

| File | Class | What it is |
|---|---|---|
| `mise.toml` | seed | Written once, then the repository's: its own tools, hooks and tasks. The seed starts with a comment and the tasks of the builtins that are present. |
| `.mise.toml` | owned | The scaffold's tools, `[settings]` (the lockfile policy and minimum release age), `[env]` (`HK_MISE`) and `[hooks]` (`hk install` where hk is installed, and `mise install`), generated in `pkl/Builtins/mise/Builtin.pkl` from the presence flags and the tool versions in `Tools.pkl`. |
| `mise.lock` | external | Written by mise, listed in the manifest and never written, hashed or deleted by the runner. |

mise reads both config files, and `.mise.toml` wins a conflict: it is the dotfile form of `mise.toml`. So a repository can add tools, tasks and hooks, but cannot override a shared pin or the lockfile policy. Both files share the one root `mise.lock`; the same pins under `.mise/conf.d/` would put their tools in a second `.mise/mise.lock`, because mise writes a lockfile beside the config file that declares the tools. `mise use` writes to `mise.toml`, so a repository's own edits stay in its file. `crates/scaffold-package-tests/tests/mise.rs` checks the two files and the precedence with the real mise, using an empty data directory so the result does not depend on what is installed.

`hk` is declared `lazy = true`. It publishes no Intel macOS build — its releases carry `hk-aarch64-apple-darwin`, the Linux and the Windows files, not `darwin-x86_64` — and mise resolves every tool in the config before it runs anything, so a hard pinned `hk` would fail `mise install` on such a machine and take the rest of the toolset with it. Lazy keeps it out of `mise install`: `mise install --include-lazy` installs it for someone who runs the hooks, and the `postinstall` hook skips `hk install` where it is not installed. On an Intel Mac `brew install hk`, which builds from source, is the other way in.

This repository's own `mise.toml` also pins `pkl`, which has had no Intel macOS build since 0.33.0. Lazy would not fit, because CI and every render need it, so the pin carries `os = ["linux", "macos/arm64", "windows"]`: mise leaves it out on an Intel Mac and installs the other tools. Install pkl there with `brew install pkl`. `mise.lock` has no `macos-x64` entry for it.

The tasks in the seed are a starting point (setup, lint, lint-fix, fmt, check). They are seeded once and then belong to the repository, so they are not updated when a builtin is left out later; a repository that already had a `mise.toml` keeps it, and so may have none of them.

### Pins (decision q14, option A)

The specifiers are the ones the four repositories use today. `actionlint`, `zizmor`, `rumdl` and `agnix` are exact and come from `pkl/Tools.pkl` (one place, so a workflow in phase 4 can read the same value). `hk`, `pkl`, `yq`, `jq` and `shellcheck` stay `latest`, and the committed `mise.lock` pins what they resolve to. `rust` comes from `options.requireToolchain()`, and the entry exists only while a Rust builtin is present.

The runner is pinned at the version of the package that rendered the file, because the two are released together. The version is read from the package URI (with or without the pinned `::sha256:` part). A package loaded from a folder has no version, so set `options.runnerVersion` there, otherwise rendering fails with a message that says so.

### Verified dates for the pins

`pkl/Tools.pkl` also holds the hand-pinned versions, commits, digests and URLs that no updater moves. Every pinned `const` carries a `verified: YYYY-MM-DD` line in its doc comment, the day it was last checked against upstream; the configuration constants (`minimumReleaseAge`, `lockfilePlatforms`) carry `unpinned: <reason>` instead of a date. `scaffold-release tools check` (run by `.github/scripts/check-tools-freshness.sh` and the `Tools freshness` CI job on every pull request and push to `main`) fails when a date is missing, not a real date, in the future or older than 90 days, naming each constant and its date, so a stale pin cannot keep rendering silently. The initial dates were set to 16-12-2026 when the check landed; when a value is bumped or re-checked, set its date to the day it was checked. The check does not move the value: automating the bump is separate work ([#367](https://github.com/pantheon-org/pantheon-scaffold/issues/367), [#187](https://github.com/pantheon-org/pantheon-scaffold/issues/187)). The same job also runs `scaffold-release deny due` (`.github/scripts/check-deny-due.sh`) on this repository's own `deny.toml`: an advisory ignore whose `Review by DD-MM-YYYY` is on or before today, in UTC, is a warning that never fails the run, and an ignore with no such date fails it ([#703](https://github.com/pantheon-org/pantheon-scaffold/issues/703)).

### The lockfile settings

`.mise.toml` holds `minimum_release_age = "7d"`, `lockfile = true`, `locked_verify_provenance = true` and `lockfile_platforms = ["linux-x64", "linux-arm64", "macos-arm64"]` (see [runner-install.md](runner-install.md) for why the platform list is required). They are scaffold policy, so a repository's `mise.toml` cannot turn them off.

### Adopting it

A new repository gets both files on `init` or the first render: `mise.toml` is a seed with its own tools and the starting tasks, and `.mise.toml` holds the pins and policy. Run `mise lock` once and commit `mise.lock`; CI installs with `mise install --locked`.

A repository that already has the older owned `mise.toml` keeps it: the render reports `seed-kept`, writes `.mise.toml`, and does not fail. Move the tools it alone needs into `mise.toml`, and delete the scaffold pins, `[settings]`, `HK_MISE`, the hooks and the generated tasks from it, because `.mise.toml` now owns them and wins their conflicts. A `.mise/conf.d/repo.toml` from the old layout is kept as a seed but is no longer rendered; move its tools into `mise.toml` and delete it. Run `mise lock` after the move. Phase 7 proved the old render on scratch clones of the four repositories; it has not been applied to the real repositories, so each owner decides when to take the change (see [adopting.md](adopting.md)).

## Wave C: the hook steps

`Builtins.hkFiles(options)` generates two files as `content` from the `hk` Builtin's Pkl code (decision 31).
There are no `.j2` assets.

| File | Class | What it is |
|---|---|---|
| `.github/hk.shared.pkl` | owned | The steps of the builtins that are present, as two functions, `preCommit()` and `prePush()`. Generated by `pkl/Builtins/hk/Builtin.pkl`; the runner writes it. Do not edit it. |
| `hk.pkl` | seed | Written once. Amends the hk config package, imports `.github/hk.shared.pkl` and holds only the hooks. Yours to edit. A Preset changes it with `Presets.amendFile`. |

The steps are copied by script from the `hk.pkl` of `pantheon-adr` at `1e2fd46`, and tests compare them byte for byte with it. A spike ([`archive/spikes/phase-3-hk-spike/spike.sh`](evidence.md#spikes-and-phase-evidence)) showed first that hk 2.10.0 accepts a seeded `hk.pkl` that imports a rendered local file and still merges the repository's own steps.

### Adding a step of your own

Edit a hook in `hk.pkl`. A module can define `hooks` only once, so a second `hooks { ... }` block fails to load:

```pkl
["check"] {
    steps { ...shared.preCommit(); ["my-step"] { glob = List("*.txt"); check = "my-check {{files}}" } }
}
```

### The `features` option

`options.features = "all"` renders `--all-features` in the pre-push clippy and test steps, which is the only difference between the library repository's `hk.pkl` and the other three (apart from one comment). The choice lives in `scaffold.pkl` and the owned file, not in the seeded `hk.pkl`, so changing it updates the shared file. A test checks that the `all` render is byte for byte the library repository's pre-push steps. The pre-commit steps differ from the library repository's by one comment about `.github/actionlint.yaml`, which the other three repositories have and the library repository does not.

### Fixers and generated files

No fixer matches a generated file today. The fixers are `rustfmt` (`*.rs`) and `rumdl` (`*.md`), and the render holds no Rust. Its Markdown files (`.github/pull_request_template.md`, and `SECURITY.md` in a new project) pass `rumdl` with the rendered `.rumdl.toml`. `yamllint`, `shellcheck` and `actionlint` only check. A test runs `hk fix --all` and `hk check --all` over a fresh render and asserts that both pass and that nothing changed. It needs `shellcheck` on the PATH.

### Testing through Mitts

With `options.mittsHook` (off by default) the pre-push `test` step of `.github/hk.shared.pkl` is `bash .github/scripts/mitts-or-cargo.sh test --workspace --locked` instead of `cargo test`, with `--all-features` kept. `clippy` and `fmt` stay on cargo. [Mitts](https://github.com/alex09x/mitts) is a build tool that restores dependencies another worktree already built from one store on the machine ([ADR-0061](adr/0061-build-and-test-the-rust-workspace-with-mitts-locally-now-and-in-ci-after-measurement.md)).

The script uses Mitts only when `mise which mitts` names an executable, and cargo otherwise, so a push works on a machine without it.

`options.mittsCi` (off by default) does the same for CI: the `rust-ci` job caches the Mitts store (`~/.cache/mitts`) beside `rust-cache`, in a cache named after the Mitts version, installs Mitts from the pin, and builds and tests through the script. `clippy` stays on cargo. The job runs `mise which mitts` after the install, so it fails rather than building with cargo when Mitts is missing ([ADR-0071](adr/0071-build-and-test-with-mitts-in-ci-and-keep-cargo-mutants-on-cargo.md)).

Either option adds this lazy pin to `.mise.toml`:

```toml
"github:alex09x/mitts" = { version = "0.6.15", lazy = true, lazy_bins = ["mitts"] }
```

After the render, run these from the repository root and commit `mise.lock`:

1. `mise lock`, which records Mitts in `mise.lock`. Without it the CI job's `mise install --locked` fails and says the tool is not in the lock file.
2. `mise install --include-lazy`, which installs it on your machine for the hook.

A push then prints `mitts-or-cargo: building with Mitts`. `building with cargo` means Mitts is not installed. It has no Intel macOS build, so that machine stays on cargo. To stop using it, set the options to `false` and render: the runner removes the pin and the script and puts `cargo` back.

### Migrating an existing `hk.pkl`
 (one-off, in phase 7)

Each repository already has an `hk.pkl` with the steps inline, so the seed is not written over it. For each repository, from its root:

1. Copy the repository to a scratch folder, delete `hk.pkl` in the copy, and run `mise x -- pantheon-scaffold render` there to write the seeded `hk.pkl`. Open it.
2. Diff the existing `hk.pkl` against it. The `hooks` block should be identical except that `steps = preCommit` and `steps = prePush` became `steps = shared.preCommit()` and `steps = shared.prePush()`.
3. Keep any step of your own: move it into the hook that needs it, as shown above.
4. Replace the repository's `hk.pkl` with the seeded one plus those local steps, delete the inline `local preCommit` and `local prePush`, and run `mise x -- hk check --all`. Success is exit 0 with no finding.

## Wave D: the four real repositories

A read-only render of everything Phase 3 owns into scratch clones of the four repositories passes for all four, with the verbatim files byte for byte equal (that was before 0.1.9 added one table to `.rumdl.toml`, see above), `mise.toml` changed by exactly the named lines, and `hk check --all` giving the same result before and after. The results, the named differences and a finding that is not ours (`rumdl` fails in all four repositories today) are in [real-repo-tooling.md](evidence.md#release-proof).
