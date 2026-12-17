# Consumer census: what the six repositories use, and what they choose

Written for the owner, to decide which option or Builtin to build next, and to serve as the baseline the next census is compared against. It records what the runner says about the six repositories on 14-12-2026. Nothing was written to any of them: every run read the checkout, and `migrate` was left without `--write`.

The question it answers is narrower than "usage": **which differences from the package are a choice, and which are the package having moved on.** Only the first is demand.

## How it was run

| What | Value |
|---|---|
| Date | 14-12-2026 |
| Checkouts | `git-mirror` 0.5.2, into `~/Projects/github/<owner>/<repo>` |
| Runner | built from `main` of this repository |
| Package | `0.5.1` in this checkout, read with `--allow-local-package pkl` |
| Latest release | `0.4.2` (16-11-2026). `0.5.0` is a pre-release (07-12-2026), so `latest` does not offer it |
| Written | nothing. `check` writes nothing, and `migrate` writes only with `--write` |

```bash
# shipped consumers
pantheon-scaffold check scaffold.pkl
pantheon-scaffold doctor --json

# prospective consumers, from the repository root
pantheon-scaffold migrate --ecosystem typescript --allow-local-package <pkl>
pantheon-scaffold migrate --ecosystem rust --toolchain 1.96.1 --allow-local-package <pkl>
```

`migrate` needs `--toolchain` when the ecosystem is `rust`; it does not read one from the repository.

## The two populations

| Population | Repositories | Why it is in the census |
|---|---|---|
| Shipped | `pantheon-adr`, `pantheon-journal`, `pantheon-skill-auditor`, `pantheon-agentic-harness-dev-kit` | they run the scaffold, so they show what it renders and what it is drifted from |
| Prospective | `thoroc/git-mirror`, `thoroc/all-lights-green` | they do not run it, so they show what a repository hand-writes when nothing renders it |

The second population is the more informative one, for the reason in [What the census can and cannot see](#what-the-census-can-and-cannot-see).

## The four that ship it

All four are on `0.4.2`, rendered by `init`, with no Preset and no `.pkl-gen/manifest.json` entry for one.

| | `pantheon-adr` | `pantheon-journal` | `pantheon-skill-auditor` | `agentic-harness-dev-kit` |
|---|---|---|---|---|
| `check` | ok, 44 owned | ok, 44 owned | ok, 44 owned | ok, 38 owned |
| Files in the contract | 51 | 51 | 51 | 44 |
| Pins | 11 | 11 | 10 | 10 |
| Presets | 0 | 0 | 0 | 0 |
| Drifted | 0 | 0 | 0 | 0 |
| `binary`, `skills` | on, on | on, on | on, on | off, off |
| `features` | `default` | `default` | `default` | `all` |
| `compositeAction` | no | no | yes | no |

No file in any of the four differs from the Builtin's. That is the package working: the four were adopted, rendered, and have stayed rendered.

It is also why they are one sample rather than four. Their `scaffold.pkl` files differ in `crateName`, `skillName`, `compositeAction` and `features`, and otherwise are the same document. For a question about what a repository needs, four repositories that need the same thing are one observation.

### The two options the four do set

Both are the same value in every repository that sets them, which is the shape of a wrong default rather than four decisions.

| Option | Value | Set by | Comment in the config |
|---|---|---|---|
| `releaseAutomerge` | `"always"` | 4 of 4 | "The Monday merge of the release PR stays on, as it was before the adoption (the package default is manual)." |
| `gitDependencyIgnore` | `{ "pahdk-core"; "pahdk-install" }` | 3 of 4 | none; the two names are the estate's shared crates |

`releaseAutomerge = "always"` in four of four is the strongest signal in this census. Either the default is wrong for a first-party estate that releases on a schedule, or the four were copied from one another at adoption and nobody revisited it. The comment says the first: each repository kept what it already did.

## The two that do not ship it yet

| Class | `git-mirror` | `all-lights-green` |
|---|---|---|
| Ecosystem used for the run | `rust` | `typescript` |
| `identical` | 0 | 0 |
| `drifted` | 8 | 4 |
| `new` | 42 | 39 |
| `seed-kept` | 4 | 4 |
| `external` | 1 | 1 |
| `per-repo` | 20 | 24 |

`new` is not demand. It is the package having grown since these repositories were last looked at: `secret-scan.yml`, `agent-docs.yml`, `pr-agent.yml`, `betterleaks`, `ctxharness`, `hk.shared.pkl`. Both would gain the whole non-Rust standard set on adoption, and `git-mirror` the Rust one.

The line that matters is `drifted` plus the choice visible in `per-repo`, below.

## What the drift is, by cause

The causes are the ones [migrate-dry-runs.md](migrate-dry-runs.md) named: **stale** (the package moved on), **option** (a setting `migrate` was not given) and **divergence** (the repository chose something else).

### `git-mirror` — 8 drifted

| File | Cause | What differs |
|---|---|---|
| `.github/workflows/plumber.yml` | stale | the previous generation of the same workflow: gate and comment in two local scripts rather than the pinned `peter-evans` actions, `always()` rather than `!cancelled()`, no `timeout-minutes` |
| `.github/scripts/plumber-file-issues.sh` | stale | the same script, older wording |
| `rust-toolchain.toml` | cosmetic | the pin is the same; the file on disk carries two comments saying why rustup must not resolve `stable` |
| `.gitignore` | divergence | adds `.DS_Store`, `public/`, `.rumdl_cache/`, `.mise/`, and a comment about mise's lock sidecar |
| `.agnix.toml` | divergence | a config of its own, with `tools = ["claude-code", "opencode", "codex"]` and a `[rules]` section |
| `.plumber.yaml` | divergence | `extends: plumber:default` in both; the trusted sources differ, because this repository needs `Swatinem/rust-cache` and the `cargo-dist` and `sh.rustup.rs` download URLs |

### `all-lights-green` — 4 drifted

| File | Cause | What differs |
|---|---|---|
| `.agnix.toml` | divergence | a three-line `severity`/`exclude`/`target` file against the package's commented rules set |
| `.plumber.yaml` | divergence | `extends: plumber:default` in both; the trusted-action list differs, because this repository needs `jdx/mise-action` and `git-mirror` needs `Swatinem/rust-cache`, `cargo-dist` and `sh.rustup.rs` |
| `.rumdl.toml` | divergence | a shorter `disable` list, and `exclude` naming `public/` and `CHANGELOG.md` |
| `.gitignore` | divergence | adds `.DS_Store`, `public/`, `.rumdl_cache/`, `.mise/` |

### What the two agree on

Two of two, against the package:

| Choice | `git-mirror` | `all-lights-green` | Package renders |
|---|---|---|---|
| Dependency updates | **Renovate** (`.github/renovate.json`) | **Renovate** (`renovate.json`) | `.github/dependabot.yml` |
| `.agnix.toml` | a config of its own | a config of its own | a commented rules set |
| `.gitignore`, `.plumber.yaml` | amended | amended | fixed |
| Action pinning | `gh actions-lock` (`.github/workflows/actions.lock`) | `gh actions-lock` (`.github/workflows/actions.lock`) | SHA pins in the rendered templates |
| Mutation testing | `mutants.yml` (cargo-mutants) | `mutation.yml` (Stryker) | nothing |
| Secret scanning | `kingfisher.yml`, before the Builtin existed | nothing | `secret-scan.yml`: betterleaks gate and kingfisher audit |
| Pages | nothing | `site.yml` deploying `public/` | `pages`, off by default |

## What the census can and cannot see

- **A rendered file is not a choice.** The four shipped repositories show `.github/dependabot.yml` because the package wrote it, not because anyone picked it. A census that counts rendered files as usage measures the package, not the consumer.
- **Adoption erases the evidence.** The four shipped repositories agree with the package completely, so they say nothing about what they want. The two candidates disagree in the same four files. The information is in the repositories that have *not* adopted, which inverts the instinct that a census should start with the users.
- **No denominators.** Two repositories choosing Renovate over Dependabot is a coincidence as easily as a preference. It becomes a signal at three or four, and the census says so rather than rounding up.
- **The pool is six repositories with one owner.** None of the six is a third party. A result here says nothing about a repository that adopted the package and never wrote to it, and nothing about the repositories that are not in the pool at all.
- **`migrate` sees files, not reasons.** `.agnix.toml` is called "divergence" whether the repository disagreed or never had the rules set explained to it. Only the owner knows which, and only for these six.
- **Nothing here is a usage count.** There is no run count, no timing, no failure rate. Those need a report the runner does not produce, and no candidate in this census rests on one. A Builtin is justified by a repository changing the same file for the same reason, which is what the diffs above show.

## Candidates the evidence supports

Ordered by the number of repositories that express the difference, then by cost. The triage order is option first, then Builtin, then Preset, because an option is cheaper to withdraw than a Builtin.

| Candidate | Evidence | Repositories | Shape |
|---|---|---|---|
| `releaseAutomerge` default | `"always"` in every repository that sets it | 4 of 4 | **option default**, not a Builtin |
| Dependency updates | Renovate chosen where nothing was rendered | 2 of 2 | **option**: `dependabot` \| `renovate` \| `none` |
| Mutation testing | handwritten workflow, none rendered | 3 (this repository, and both candidates) | **Builtin**, shape differs by ecosystem |
| `.plumber.yaml` trusted lists | trusted owners and URLs differ by ecosystem | 3 of 3 divergent | **template**, like `deny.toml`, not a fixed file |
| `gh actions-lock` | chosen over the SHA pins the package writes | 2 of 2 | **design question**: two pinning mechanisms cannot both own `uses:` |
| `.agnix.toml` | three different configs across the estate | 2 of 2 choosers | **Preset**, until an option is named |
| `pages` | `site.yml` deploying `public/`, which `pages` renders | 1 | already built ([ADR-0021](adr/0021-add-an-opt-in-pages-builtin-with-the-deploy-permissions-in-one-job.md)), needs the release |
| `.gitignore` additions | `.DS_Store`, `.mise/`, `public/` | 2 of 2 | **Builtin**: the ignore list is missing entries everyone adds |

## Blockers found

These are the reasons neither candidate can be onboarded today, and each is a separate fix.

1. **`ecosystem` is in `0.5.1` and not in `0.4.2`.** `migrate` and `init` write `options { ecosystem = "..." }`, which the latest release refuses with `Cannot find property ecosystem in object of type Config#Options`. So the current runner cannot target the latest release at all, and `all-lights-green` cannot be onboarded until a package that has `ecosystem` is published: it is the first non-Rust repository in the estate.
2. **`doctor --json` reports `valid: false` against an older package.** Run against `0.4.2`, it fails on the hidden member `doctor.options`, which that release does not have, and puts the pkl error in `problems`. It did so on all four shipped repositories, each of which `check` passes. The report has no field saying which package it read besides `package`, and no way to tell a real problem from skew.
3. **`plumber.yaml` fixes the trusted-action list.** The list is ecosystem-specific: `all-lights-green` needs `jdx/mise-action`, `git-mirror` needs `Swatinem/rust-cache` and the `cargo-dist` and `rustup` download URLs. Every repository that has thought about it diverges.
4. **The release Builtin assumes the package's split.** The package owns `release-please.yml` and leaves `release.yml` to the repository. `git-mirror` puts the whole pipeline — app token, manual tag input, a five-target build matrix, `gh release create` — in `release-please.yml`, so adopting would move its release process into a file the runner overwrites.
5. **`git-mirror --dry-run` prints `Repository cloned to ...`** for a clone it did not make. Cosmetic, and worth a separate issue in that repository rather than a note here.

## How to repeat it

Run the commands under [How it was run](#how-it-was-run) against a fresh `git-mirror` clone of each repository, and compare the result with this page. A second census is what turns this one from a snapshot into a direction: the number that should move is `drifted`, and only for the cause `divergence`.

When this census is repeated, bring `package` and `runner` forward together. The `ecosystem` skew above means a run is only comparable with this one if the same package version is used.

## Not fixed here

- Nothing was changed in any of the six repositories.
- None of the candidates in [Candidates the evidence supports](#candidates-the-evidence-supports) is built, and no option is added. The decision to promote one is the owner's, and a Builtin that follows needs its own ADR.
- This page is a dated record. It is not updated when the package changes; the next census is a new section or a new page, and this one keeps its wording.

## Follow-up, 17-12-2026: `claude-code-personalities`, the first Bun/TypeScript consumer

The record above stays as written. This section adds one repository that was onboarded afterwards ([#337](https://github.com/pantheon-org/pantheon-scaffold/issues/337)), so it is the first time `migrate` was run to the end on a TypeScript repository and written. It was adopted on package `0.6.0` in [claude-code-personalities#48](https://github.com/pantheon-org/claude-code-personalities/pull/48).

### What `migrate` found

On a copy without its root `renovate.json5` (the Renovate Builtin refuses a repository that has one), the dry run reported 49 new files, 15 that stay per-repository and five drifted. The choice for each drifted file was the owner's:

| File | Choice | Cause |
|---|---|---|
| `.github/workflows/plumber.yml` | the scaffold's | the package moved on: pins, a timeout, a longer gate script |
| `.github/workflows/pr-agent.yml` | the scaffold's | the package moved on: a newer image digest, a stricter `if` |
| `.github/workflows/release-please.yml` | the scaffold's | the package moved on: the release PR merge now lives in `release-automerge.yml` |
| `.gitignore` | kept as `presets/gitignore.pkl` | divergence: the scaffold's list would stop ignoring `.env`, `.env.keys` and `bun.lock` |
| `.plumber.yaml` | kept as `presets/plumber.pkl` | divergence: its branch-protection and container-tag policy is not in the Builtin ([#486](https://github.com/pantheon-org/pantheon-scaffold/issues/486)) |

Two more Presets came from the repository's own choices: the weekly grouped Renovate automerge rule (`presets/renovate.pkl`) and a `cacheDirs` list without `dist/`, because the repository commits its plugin bundles on purpose (`presets/cache-dirs.pkl`).

### What it showed that the six did not

- **Linters.** The repository lints with Biome and markdownlint, and the scaffold had rendered rumdl beside them. That is demand for a choice, not a divergence: [#488](https://github.com/pantheon-org/pantheon-scaffold/issues/488) made `init` and `migrate` detect Prettier, ESLint, Biome and markdownlint and write the matching option, and [#491](https://github.com/pantheon-org/pantheon-scaffold/issues/491) added the opt-in `biome` and `markdownlint` Builtins (`0.6.0`). The repository sets both.
- **Drift needs an explanation.** `migrate` now says what differs in each drifted file and takes `--keep` or `--overwrite` per file ([#438](https://github.com/pantheon-org/pantheon-scaffold/issues/438)), and the `migrate-repository` skill ships in the runner ([#467](https://github.com/pantheon-org/pantheon-scaffold/issues/467)).
- **Renovate** moved from a root file into a Preset ([#437](https://github.com/pantheon-org/pantheon-scaffold/issues/437)), and a backslash in its rules was escaped wrongly ([#478](https://github.com/pantheon-org/pantheon-scaffold/issues/478)).
- **The `Scaffold check` job leaves no PR comment** when it fails ([#481](https://github.com/pantheon-org/pantheon-scaffold/issues/481)).
- **The package cache had been committed.** `.pkl-gen/cache/` was added by `git add -A`; the new `no-cache-files` check caught it, and the kept `.gitignore` Preset now ignores it.

### Reading it

Of five drifted files, three were the package moving on and two were divergence, the same split as in [What the drift is, by cause](#what-the-drift-is-by-cause). The linter finding is the new kind of evidence: a whole tool the package assumed, which only a repository that already had its own would show.
