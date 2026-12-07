# Builtins baseline: render a tree and compare it with origin/main at 0b466dc

These scripts render a tree's own `scaffold.pkl`, every `crates/scaffold-package-tests/fixtures/*/scaffold.pkl` and an option matrix with one binary, and compare the
result with a baseline render field by field. They are how the Builtins split (pull request 116) and the presence work show that the default render
did not change: same binary, same inputs, only `pkl/` differs.

| Command | What it does |
|---|---|
| `scaffold-release baseline snapshot` | Renders a tree (`snapshot <tree> <binary> <out dir> [--api old\|new]`) into one JSON file per configuration: exit codes, stdout, stderr, files (path, mode, sha256) and the manifest. `--api` is how the matrix calls the aggregators that gained a parameter. |
| `scaffold-release baseline compare` | Compares two snapshot folders, or a frozen baseline with a folder. pkl stack frames, line numbers and source snippets may differ; nothing else may. Exit 1 on any difference. |
| `scaffold-release baseline freeze` | Writes the frozen form of a snapshot folder (`baseline.json`). |
| `scaffold-release baseline check` | `snapshot` on the current directory, then `compare` against a baseline. |
| `scaffold-release baseline packaged` | Builds the package, serves it locally in place of GitHub, renders through the package URI and compares it with the folder render. |

The commands are in `crates/scaffold-release`; `cargo build -p scaffold-release` makes the binary. They were TypeScript scripts (`snapshot.ts`, `compare.ts`, `freeze.ts`, `packaged.ts` and `check.sh`) until Phase 6 of `docs/ts-tooling-rust-port.md` deleted them; the Rust ones wrote the same snapshot folders byte for byte, which was checked on every pull request until then.

## Making the baseline

The baseline is the render of `origin/main` at `0b466dc`, the last commit before the Builtins split, made with the binary built from that commit.

```bash
git archive 0b466dc | tar -x -C /tmp/scaffold-0b466dc
(cd /tmp/scaffold-0b466dc && cargo build -p scaffold-cli)
scaffold-release baseline snapshot /tmp/scaffold-0b466dc /tmp/scaffold-0b466dc/target/debug/pantheon-scaffold /tmp/baseline --api old
```

The 55 JSON files in `/tmp/baseline`, concatenated in name order, have sha256 `3dcaa4ca3915f0dd06ae4495e995b39348e6bf4f9d4c759f7bc7dea521d00b97` (made on 0b466dc, before pins were masked: a snapshot made now hashes the files under `.github/` and the manifest with their pins masked, so this hash cannot be reproduced and is kept as history)
(`cd /tmp/baseline && cat $(ls *.json | sort) | shasum -a 256`). That hash is the reference: if it differs, the baseline was not made from the same inputs.

## Checking a tree

```bash
scaffold-release baseline check /tmp/baseline /tmp/scaffold-0b466dc/target/debug/pantheon-scaffold
```

The default is `--api new` (`toolingFiles(options)`); pass `--api old` for the baseline tree, where `toolingFiles()` takes no argument. Expect `55 configurations compared, 0 differences`.
The binary is the same for both sides on purpose: a change to the Rust runner would otherwise hide inside the comparison.

## The frozen snapshot, and CI

`baseline.json` is the baseline in a form that needs no old tree and no old binary: for each of the 61 configurations (the 55 of the baseline above and six with builtins left out, `w-*`), the exit codes of `contract`, `render` and `check`, every
file written (path, mode, sha256) and the sha256 of the manifest. Messages are left out on purpose: a message may change when the runner changes, what a repository gets must not.
It was made from main at 1259a90, where it equalled the baseline above (0 differences), was extended with the six `w-*` configurations for the presence work, and was refreshed once for the rename of `pantheon.pkl` to `scaffold.pkl`, which changes the text of four rendered files (the plumber and hk headers, scaffold-check and upgrade), and once more for the plural class modules, where only the root manifest hash moved because it records the hashes of this repository's own `presets/*.pkl`, which were edited (no rendered file changed). It was refreshed again for the release Builtins (`releaseShape`, `releaseAutomerge`, `versionFile`, the seeded `release-please-config.json` and `.release-please-manifest.json`, the schedule gate of `release-automerge.yml`): 29 of the 61 configurations changed, only in `release-automerge.yml`, the two seeds (the configurations that render `release-please`), the manifest hash, and, for this repository's own render, `publish-release.sh`, `release-bump.yml`, `release-bump.sh`, `release-please.yml` and `dependabot.yml`. The fixture that is compared with the pantheon-adr copy sets `releaseAutomerge = "always"`, so its `release-automerge.yml` did not change. The per-configuration list was kept as evidence of the refresh. It was refreshed once more for `options.dependabotGithubActions`: 6 of the 61 configurations changed (the dev-kit fixture, `workflows-b-kit` and the four matrix entries with `binary = false` and no composite action), only in `dependabot.yml` (the github-actions entry is left out because every workflow is rendered) and the manifest hash; the root render and every other configuration did not change. It was refreshed again for the trusted `jdx/mise-action` entry in `.plumber.yaml`: 29 of the 61 configurations changed (every one that renders the plumber Builtin), only in `.plumber.yaml` (one added line, the same in all of them: one old and one new sha256) and the manifest hash. The rename was proved first by rendering `origin/main` with the same substitution applied to its sources and comparing the two snapshot folders: 55 configurations on both sides, 0 differences. It was refreshed once more for `options.conventionalCommitsEvent`, whose default is `pull_request` where the workflow had `pull_request_target`: 28 of the 61 configurations changed (every one that renders the conventional-commits Builtin), only in `conventional-commits.yml` and the manifest hash. It was refreshed once more so that a pin moving does not change it: `baseline snapshot` now masks the commit and the version comment of every pinned `uses:` line in the files under `.github/`, recomputes the `hash` of those files in the manifest text from the masked files, and lists the manifest itself with the hash of that masked text (`crates/scaffold-core/src/pinmask.rs`). 36 of the 61 configurations changed in that refresh, every one of them only in the hashes of workflow files and the manifest, and a pin that was lowered and re-rendered in a copy of the tree gave 0 differences against the refreshed file, while a change to a workflow Builtin (a timeout) gave differences in `rust-ci.yml` and the manifest. The masked baseline cannot see a pin move to an unintended commit; the tests that every pin is a 40 character commit of the right action cover that. It was refreshed once more for the pr-agent review bot (`options.reviewBot`, whose default `auto` is pr-agent where the repository has no `.coderabbit.yaml`): 26 of the 61 configurations changed, and only in five files. The 24 that render files lose `.coderabbit.yaml` and gain `.github/workflows/pr-agent.yml` and `.pr_agent.toml`; every one of the 26 changes `.github/dependabot.yml` (its `exclude-paths` lists `pr-agent.yml`) and the manifest hash. The two fixtures that render workflows only (`fixture-workflows-b` and `fixture-workflows-b-auditor`) change in those two files alone. The four `real-workflows-*` fixtures set `reviewBot = "coderabbit"` and did not change. The snapshot runs where the repository has no `.coderabbit.yaml`, so `auto` is pr-agent in every configuration that does not set it. It was refreshed once more for the zizmor ignore comment on the `on:` line of `pr-agent.yml`: 24 of the 61 configurations changed, only in `pr-agent.yml` and the manifest hash. It was refreshed once more for the GitHub App options (`appName`, `appClientIdSecret`, `appPrivateKeySecret` and `appCredentials`): 33 of the 61 configurations changed, in `pr-auto-rebase.yml`, `release-automerge.yml` and `release-please.yml` (30 of them), `release-bump.yml` (the one that renders it) and `upgrade-scaffold.yml` (the workflows-c fixture), plus the manifest hash. The files changed only in their header wording ("the secret" rather than "the org secret"); the default render otherwise did not change, and the guard is off by default. It was refreshed once more so that `pr-auto-rebase` can ask for the `workflows` permission: 30 of the 61 configurations changed, only in `pr-auto-rebase.yml` and the manifest hash. The workflow gains `permission-workflows: write` and a header sentence; no script changed. It was refreshed once more for the mise file split: 39 of the 61 configurations changed. `.mise.toml` is new (owned pins, settings, env and hooks); `mise.toml` changes from owned to seeded and now holds the repository-side seed; `.mise/conf.d/repo.toml` is gone; the Rust configurations change `check-toolchain-version.sh` (it reads `.mise.toml`), the zizmor configurations change `zizmor.yml` (the header names `.mise.toml`), the binary configurations change `dist-workspace.toml` (one comment), the seed keeps `hk.pkl` with the new wording, and every one changes the manifest hash. A second refresh for the toolchain check's fallback to `mise.toml` changed 52 of the 61 configurations, only in `check-toolchain-version.sh` and the manifest hash. It was refreshed once more for this repository's OpenCode worktree ignore entry: 1 of the 61 configurations changed (the root render), only in `.gitignore` and the manifest hash. It was refreshed once more for the cargo cache of `rust-ci` (#234): 32 of the 61 configurations changed, all of them Rust configurations. The 29 that render `rust-ci` gain the `Swatinem/rust-cache` step in `rust-ci.yml` and the trusted-action line in `.plumber.yaml`; the 3 that leave `rust-ci` out (`fixture-workflows-a`, `w-rust-ci`, `w-rust-ci-and-toolchain`) change only in `.plumber.yaml`, because a Rust repository trusts the action whether or not it renders `rust-ci`. Every one of the 32 also changes the manifest hash. No non-Rust configuration changed. It was refreshed once more for `options.plumberComments` (default on): 25 of the 61 configurations changed (every one that renders the plumber Builtin with the default option, this repository's own render included), only in `plumber.yml` (the job's two write permissions and five steps), the two new scripts `plumber-file-issues.sh` and `plumber-assemble-comment.sh` (only where the tooling files are rendered), and the manifest hash. The four `real-workflows-*` fixtures set `plumberComments = false`, because they render no scripts and are compared with the real repositories, so they did not change.
 To refresh it:

```bash
scaffold-release baseline freeze /tmp/baseline > crates/scaffold-release/baseline/baseline.json
```

The `baseline` job of `.github/workflows/ci.yml` builds the Rust runner, renders the 61 configurations with `scaffold-release baseline snapshot` and compares them with `baseline.json` using `scaffold-release baseline compare`.
Run the same two commands locally to check a change:

```bash
scaffold-release baseline snapshot . target/debug/pantheon-scaffold /tmp/candidate
scaffold-release baseline compare crates/scaffold-release/baseline/baseline.json /tmp/candidate
```

Refresh `baseline.json` only when a change is meant to alter what a repository renders, in the same commit as that change so no commit has a red baseline job, and say why in the pull request.
