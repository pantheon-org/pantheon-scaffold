# Where CI time goes: caching, cancellation and runner options

Issue #454. This is a measurement and a recommendation, not a workflow change: nothing under `.github/workflows/`, `pkl/` or the runner changes here. Measured on 15-12-2026 against `main` at 260f967, from the GitHub Actions API and three controlled runs of a temporary workflow (removed in the commit that adds this page).

**Update, 18-12-2026.** The measurements below describe `main` as it was on 15-12-2026, when every pull request built the release binary for all three targets. Since [#583](https://github.com/pantheon-org/pantheon-scaffold/issues/583) the `rust-binary` job runs only on the release pull request ([ADR-0050](adr/0050-build-release-binaries-on-the-release-pull-request-not-on-every-pull-request.md)), so the darwin binary job is no longer on the critical path of an ordinary pull request and the options that target `rust-binary` now apply to the release pull request only.

**Update, 25-12-2026.** No pull request, push to `main` or job before publication waits for a macOS runner: darwin-arm64 is cross-built on Linux, its smoke suite runs in `verify-release` and its features run nightly ([ADR-0079](adr/0079-publish-releases-without-waiting-for-a-macos-runner.md)).

## Recommendation

Do these first, in order. The first two need no extra runner or third-party service.

| Option | Measured or estimated saving | Cost and risk |
|---|---|---|
| Add [`Swatinem/rust-cache`](https://github.com/Swatinem/rust-cache) to `rust-binary` and the features jobs, saving only on `main` (`save-if: github.ref == 'refs/heads/main'`), and change the existing `rust-ci` cache to save only on `main` too. | A warm `rust-binary` linux-x64 job takes 67 s against 202 s cold (135 s saved); warm features linux-x64 takes 46 s against 104 s (58 s saved). On a full pull request the darwin binary job is the critical path, so the median wall clock should fall by roughly 2–3 minutes (from 391 s), until the baseline render (71 s) or mutation on a Rust pull request (median 162 s, p90 504 s) becomes the critical path. | Each job cache is 214–329 MB on linux-x64. Adding six jobs would add roughly 1.6 GB per `Cargo.lock` version if saved on `main` only. Saving on pull requests too, as `rust-ci` does today, already fills 8.46 GB of the 10 GB budget with duplicate pull-request entries (21 of 29 rust-cache entries are under `refs/pull/*/merge`). Main-only saves keep the repository under the limit; PRs still restore the base branch's cache. |
| Do not install zig for the macOS `rust-binary` leg. `build-rust` needs `zig cc` only for the Linux musl targets (the wrapper is `None` on `darwin-arm64`), but `MISE_ENV: rust-build` is set for the whole matrix, so the darwin leg downloads zig on every run. | 33 s in the observed darwin log (33.0 s of a 33 s `mise install`); across runs the darwin `mise install` step is 18 s median, 33 s p90, 142 s worst. That is on the critical path in 22 of the 26 full pull request runs. Removing it saves roughly 20–30 s median on a full pull request and removes a long tail. | None beyond a workflow change, filed as its own issue. |
| Add `rust-cache` to `not-doing` too (smaller cache, one job on every run). | Its uncached `cargo build -p scaffold-release` is 39 s of a 54 s job. It is the critical path in 16 of 65 runs and in the 12 docs-only pull requests (median wall 77 s), so warming it should save roughly 30–35 s on every run and about 40% of a docs-only run. | A smaller cache than the release/feature jobs, but still another entry against the same 10 GB budget; measure after main-only saves are in. |
| Keep superseded-run cancellation as it is. | Already working: 32 of 97 completed runs were cancelled, old runs were cancelled a median 7 s (p90 19 s, max 22 s) after the next run started, and the called workflows' jobs are cancelled too. | No change. |
| Do not enable `mise-action` with `cache: true` as the workflows are written. | With `install: false` the action never saves its cache (so `cache: true` would restore nothing). With `install: true` measured: base tools warm 4 s versus 3 s now (action + `mise install`), cold 24 s because the save takes 20 s; zig tools warm 5 s versus 16 s now, but 279 MB per platform and only about 11 s saved on a non-critical-path job. Removing zig from macOS is simpler and larger. | Not worth the cache budget for the base toolset. |
| Do not switch runners now. | The repository is public, so GitHub standard runners cost $0. Full pull requests cost a median 16.4 job-minutes (4.2 macOS), main pushes 18.2 (6.1 macOS). A third-party macOS runner at $0.08/min adds about $0.34 per full pull request (macOS 4.2 min) plus roughly $0.05 of paid Linux, and could remove the 5–10 minute macOS queue spikes if its capacity is better; GitHub larger runners cost $0.077–$0.102/min and share the same GitHub macOS concurrency pool. | Adds a paid dependency and a supply-chain review. See question 6; revisit only if the queue remains the dominant wall-clock after the free changes, and record an ADR if a switch is made. |

`sccache` is not recommended now: the existing `rust-cache` already brings the `rust-ci` build to 4 s and clippy to 6 s; adding `mozilla-actions/sccache-action` would add another pinned action and cache entries for at most the ~9 s spent compiling the workspace crates, and only caches compiler outputs (not clippy or the linker). Revisit if the workspace grows many crates.

## How the numbers were taken

- **Workflow runs.** The 100 most recent `ci` runs from the Actions API at 15-12-2026 22:08 UTC: created 05:07–22:08 UTC, 77 pull requests and 23 pushes to `main`. 97 were completed (65 success or failure, 32 cancelled); the 65 success/failure runs were used for timings and the 32 cancelled runs for cancellation. Job and step times come from `GET /repos/{owner}/{repo}/actions/runs/{id}/jobs`. Queue time is `started_at - created_at`; duration is `completed_at - started_at`. GitHub sets a dependent job's `created_at` when its dependencies finish, so queue does not include waiting for `changes`. Python scripts read the API and computed the median and p90 (nearest-rank).
- **`rust-ci`.** The 54 latest completed `rust-ci` runs (42 pull requests, 12 pushes) were read the same way to see a warm `rust-cache`.
- **Controlled runs.** A temporary `measure-454` workflow ran four linux-x64 jobs on 15-12-2026: a copy of the `rust-binary` and features jobs with `Swatinem/rust-cache`, and two `mise-action` jobs comparing the current `install: false` pattern against `install: true` with `cache: true`. Runs were 49664131333 (cold), 49664884496 (warm for rust-cache, cold for mise with `install: true`) and 49665252439 (warm for mise). Its caches were deleted afterwards; the workflow itself was removed from the branch.
- **Runnerless macOS jobs and retries.** All 100 runs' jobs, the `retry-runnerless` workflow's 94 runs (27 success, 15 failure, 51 skipped, one still running at the cut-off) and the attempts endpoints for the three retried runs were read. Retries are new today (workflow added at 05:37); the 15 failures all happened before 18:13 when minting the App token was refused with "The permissions requested are not granted to this installation."; the later runs succeed.
- **Caches.** `GET /repos/{owner}/{repo}/actions/caches` and `/actions/cache/usage` immediately before and after the controlled runs. The repository had 37 entries, 8,487,530,304 bytes (8.49 GB of 10 GB), 29 of them `rust-cache` entries.

## 1. Where time goes

A run's wall clock is the time from run creation to its last job finishing; GitHub adds almost no tail after the slowest job (median difference 4 s across all 65 runs).

| Run class (success/failure) | n | Wall median | Wall p90 |
|---|---:|---:|---:|
| All | 65 | 278 s | 919 s |
| Pull request, docs/light (only cheap jobs) | 12 | 77 s | 178 s |
| Pull request, features + baseline | 8 | 207 s | 408 s |
| Pull request, full (binary + features + baseline) | 26 | 391 s | 977 s |
| Push to `main`, docs/light | 6 | 63 s | 261 s |
| Push to `main`, full (success) | 6 | 274 s | 733 s |

The maximum full-run wall clock is 4,666 s (77.8 minutes) for run 49608961349, which needed three attempts after two runnerless macOS job timeouts. The p90 of 977 s on full pull requests is likewise driven by queue and retry outliers.

### Per job (65 success/failure runs)

| Job | n | Queue median / p90 | Duration median / p90 |
|---|---:|---:|---:|
| `Changed paths` | 65 | 12 / 132 s | 5 / 10 s |
| `Markdown` | 65 | 4 / 142 s | 11 / 17 s |
| `Audit skills` | 65 | 15 / 169 s | 7 / 12 s |
| `Not doing review` | 65 | 14 / 145 s | 54 / 64 s |
| `Mutation tests` | 64 | 10 / 139 s | 7 / 191 s (0 s when no Rust source changed; PR in-diff 162 s median, 504 s p90) |
| `Docs drift` | 50 | 23 / 144 s | 6 / 12 s |
| `Consumer impact` | 32 | 8 / 125 s | 6 / 10 s |
| `Baseline render` | 44 | 7 / 81 s | 71 / 84 s |
| `Checks` | 37 | 7 / 78 s | 14 / 22 s |
| `Features (Rust) linux-x64` | 47 | 10 / 58 s | 99 / 121 s |
| `Features (Rust) linux-arm64` | 47 | 12 / 36 s | 95 / 105 s |
| `Features (Rust) darwin-arm64` (main only) | 6 | 6 / 304 s | 164 / 413 s |
| `Rust binary linux-x64` | 39 | 5 / 79 s | 174 / 235 s |
| `Rust binary linux-arm64` | 39 | 9 / 42 s | 139 / 156 s |
| `Rust binary darwin-arm64` | 37 | 10 / 605 s | 249 / 360 s |

Queue is bimodal on ubuntu too: most jobs start in 4–15 s, but a burst of runs finds every ubuntu job waiting 100–280 s. On macOS it is sharper: 25 of 37 darwin binary jobs start in under a minute, while 12 wait 304–613 s (5 or 10 minutes plus jitter) — see question 2.

### Per step (success/failure runs)

| Step | n | Median | p90 | Max |
|---|---:|---:|---:|---:|
| `mise-action` download/restore | 373 | 2 s | 9 s | 20 s |
| `mise install --locked` | 373 | 6 s | 17 s | 142 s |
| `rustup toolchain install` | 336 | 7 s | 9 s | 15 s |
| `Build the Rust runner` (debug) | 144 | 36 s | 47 s | 106 s |
| `Build the Rust release tool` | 159 | 61 s | 112 s | 213 s |
| `Build the release binary` | 115 | 58 s | 98 s | 148 s |
| `Run the features against the Rust build` | 100 | 45 s | 52 s | 269 s |
| `Render the 61 configurations and compare` | 44 | 12 s | 15 s | 16 s |
| `rust-ci` warm `Test` (54 runs) | 54 | 74 s | 83 s | 90 s |
| `rust-ci` warm `Cache cargo` restore | 54 | 5 s | 11 s | 14 s |

Toolchain and tool install is small in the median but has a long tail: `mise install --locked` reaches 130–142 s when a zig mirror is slow (all four worst cases are the rust-binary legs that install zig). In the feature jobs `mise install` installs Rust too (the reusable workflow does not inherit `MISE_DISABLE_TOOLS: rust` from `ci.yml`), which is why their `rustup` step is 0 s; total install time is about the same as the jobs that skip Rust in mise, so this is duplication rather than a saving.

### Critical path of a full run

On the 26 full pull request runs, `Rust binary darwin-arm64` is the slowest job in 22, `Rust binary linux-x64` in 3 and `Rust binary linux-arm64` in 1. On the 6 full main pushes the slowest job is split between darwin binary (2), linux-x64 (2), linux-arm64 (1) and the darwin features job (1).

For a full pull request the median wall is 391 s, made of roughly: `Changed paths` 27 s including its own queue, then the dependent jobs; the darwin binary takes 249 s of execution after a median 12 s queue (p90 604 s). The run ends when that job ends; there is a median 82 s (p90 456 s) across the run where no job is running at all, mostly after the Linux jobs finish while the macOS job is still queued. If macOS queue time were capped at 10 s, full-PR wall would fall from 391 s to 325 s median and from 977 s to 613 s p90.

## 2. macOS arm64: queue, runnerless jobs and retries

- **Queue.** `Rust binary darwin-arm64` queue: 25 of 37 start in under 60 s (median 10 s overall); 12 of 37 wait 304–613 s. The values cluster around 304–342 s and 604–613 s, i.e. roughly 5 and 10 minute waits. The darwin features job on main: 5 of 6 started in under 60 s, one waited 304 s.
- **Runnerless.** A queued `macos-latest` job that never gets a machine is cancelled by GitHub after about 15 minutes (observed 902–935 s), with no runner name and no steps. In these 100 runs, 69 runs contained a `macos-latest` job and 7 runs had at least one runnerless macOS job: 4 pushes to `main` before the retry workflow worked (49523990586 with both darwin jobs, 49535037797, 49540770607 with both, 49592675492) and 3 pull requests (49625705978, 49608961349, 49643928545).
- **Retry cost.** `retry-runnerless` retried 5 times across 4 distinct runs and exhausted attempt 3 on one. The wall clocks: 49625705978 took 30.1 min (1 runnerless timeout, then a 10 min queue, then success); 49643928545 took 47.2 min and failed after three runnerless attempts; 49608961349 took 77.8 min (two runnerless timeouts then success). Against a normal full-PR median of 6.5 min, each occurrence adds 20–70 minutes of wall clock. On the 17 runs that were replaced by a newer push before the retry could run, the retry workflow correctly did nothing; 4 had a real failure and were not retried. The retry script is doing what #382 asks; its earlier 15 failures were the App permission error above, not the script.

## 3. `Swatinem/rust-cache` on the binary and features jobs

Measured cold against warm on linux-x64, with the same job definition and cache key (`measure-454-<job>-Linux-x64-...`):

| Job | Cold | Warm | Saving | Cache restore / save | Cache size |
|---|---:|---:|---:|---|---:|
| `rust-binary` linux-x64 (202 s) | tool 78 s + binary 83 s | tool 9 s + binary 10 s | 135 s (67%) | 2 s miss / 6 s save cold; 10 s restore / 0 s save warm | 213.9 MB |
| features linux-x64 (104 s) | runner 33 s + features 44 s | runner 4 s + features 22 s | 58 s (56%) | 1 s miss / 7 s save cold; 5 s restore / 0 s save warm | 329.2 MB |

`rust-cache` caches the cargo registry and compiled dependencies, not the workspace crates themselves (`scaffold-core`, `scaffold-cli`, `scaffold-release`, `scaffold-features` are recompiled each run; that is the 8–10 s left in the binary job and the 22 s left in the features job). It sets `CARGO_INCREMENTAL=0` and saves in the post step only on a miss; a hit restores in 5 s (features) to 10 s (binary) and skips the 6–7 s save.

**PR branches and cache reuse.** The action's cache key includes the job id (`add-job-id-key: true`), rustc version, and a hash of all `Cargo.lock`/`Cargo.toml`/toolchain files; caches from the base branch (`main`) are restorable from pull requests. The repository's cache list shows both the problem and the proof: 29 `rust-cache` entries total 8.46 GB of the 10 GB limit — 8 on `main`, 21 under `refs/pull/*/merge`, with 18 of the PR entries carrying a key that also exists on `main`. Every PR that misses (usually because its `Cargo.lock` hash differs, or because the main entry was evicted) writes its own ~300 MB copy. The documented limits are 10 GB per repository (LRU eviction above it, extra storage billed) and deletion of entries unused for 7 days ([GitHub caching docs](https://docs.github.com/en/actions/using-workflows/caching-dependencies-to-speed-up-workflows)). Adding six more job caches without changing `save-if` would add several GB per PR and push the repository over 10 GB; setting `save-if` to the default branch on every `rust-cache` step stops the PR copies while keeping PR restores.

**`sccache`.** [`mozilla-actions/sccache-action`](https://github.com/mozilla-actions/sccache-action) with `SCCACHE_GHA_ENABLED=true` and `RUSTC_WRAPPER=sccache` caches individual compiler outputs, including workspace crates, but not clippy or the linker, and uploads on the first build. Here the existing warm `rust-ci` already builds in 4 s and lints in 6 s, and the remaining workspace compile in the binary/features jobs is 8–10 s; the extra action, pin and trust entry are not repaid. It would also share the same 10 GB cache budget.

## 4. `mise-action` with `cache: true`

With the current workflows (`mise-action` with `install: false`, then a separate `mise install --locked` step), turning `cache: true` on does nothing: the action restores a cache but only saves one inside its own install path (`src/index.ts`, lines 114–126 of [`jdx/mise-action`](https://github.com/jdx/mise-action) v5.5.0). Run 49664131333 with `cache: true, install: false` restored a miss and saved no cache.

Moving install into the action (`install: true`, `cache: true`) measured:

| Tool set | Current pattern (action + `mise install`) | `install: true` cold | `install: true` warm | Cache size |
|---|---:|---:|---:|---:|
| Base tools | 1–2 s + 2 s = 3 s | 24 s (2 s install, 20 s throttled save) | 4 s | 194.9 MB |
| Base + zig (`MISE_ENV=rust-build`) | 2 s + 14 s = 16 s | 15 s | 5 s | 278.9 MB |

The base toolset is so small (a few seconds) that the cache restore costs as much as installing, and the save costs 20 s on a cold run; it does not pay off. The zig cache saves about 11 s per warm rust-binary Linux job, at 279 MB per platform (about 0.84 GB across the three targets), and the job is not on the critical path; caching the zig download only (the `~/.cache/mise/downloads-cas` directory keyed on `mise.lock`, as the action's README suggests) would be smaller, but removing zig from macOS and leaving Linux as is is the simpler call for now.

## 5. Superseded-run cancellation

The workflows fall into these groups:

| Concurrency setting | Count | Workflows |
|---|---:|---|
| `cancel-in-progress: true`, group `github.workflow` + `github.ref` | 19 | `agent-docs`, `aislop`, `backlog`, `cargo-deny`, `ci`, `commit-types`, `contract-schema`, `inline-scripts`, `links`, `no-cache-files`, `opencode-plugin`, `plumber`, `readme-adoption`, `rulesets`, `rust-ci`, `scaffold-check`, `scorecard`, `shell-tests`, `zizmor` |
| `true`, per pull request number or issue | 2 | `conventional-commits`, `pr-issue`; `pr-agent` uses PR number or issue number |
| `true`, other group | 2 | `backlog-issue` (`github.workflow`), `pr-auto-rebase` (`pr-auto-rebase`) |
| `cancel-in-progress: ${{ github.event_name == 'pull_request' }}` | 2 | `agnix`, `secret-scan` |
| `cancel-in-progress: false` (release and maintenance jobs) | 7 | `promote`, `release-automerge`, `release-bump`, `release-please`, `release`, `retry-runnerless`, `update-pins` |
| None | 2 | `features-rust` (reusable workflow; called only by `ci`, which supplies the concurrency group), `sync-labels` (push to `main` on a path filter, a single deployment-like job) |

So every pull request and main-push CI workflow cancels superseded runs; the `false` group is the release chain, where overlapping runs must not cancel each other; `features-rust` inherits the caller's group because its jobs live in `ci`'s run.

Evidence that it works:

- 32 of 97 completed `ci` runs were cancelled (25 PRs, 7 main pushes). Pairing each with the next run on the same branch, the old run finished a median 7 s after the new run was created (p90 19 s, max 22 s). Five pairs had the old run finish before the next one (4 were the `cancelOnFailure` watcher after a real failure, one was a main push whose runnerless macOS job had already timed out).
- The cancellation reaches jobs of the called reusable workflow. In 12 cancelled runs a job under `Features (Rust) ... / Features (Rust) ...` had `runner_name` set and conclusion `cancelled` (for example run 49648020051, both linux feature legs; 49641381488 both; 49540748604 arm64). Queued jobs in the same runs never started.

No change is needed here.

## 6. Faster hosted runners

The repository is public, so GitHub-hosted standard runners are free (`actions_linux`, `actions_linux_arm`, `actions_macos` are free for public repositories; see [GitHub Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions)). The reference prices below are from GitHub's [Actions runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing), [Blacksmith's pricing](https://www.blacksmith.sh/pricing) and WarpBuild's [pricing](https://www.warpbuild.com/pricing) and [macOS runner](https://www.warpbuild.com/runners/macos) pages on 15-12-2026.

| Provider / runner | Hardware | List price/min | Cost of one full PR's macOS jobs (4.2 min) | Queue behaviour | Notes |
|---|---|---:|---:|---|---|
| GitHub standard `macos-latest` | Apple M1, 3-core, 7 GB | $0.062 ($0 on public repos) | $0 | 25/37 under a minute; 12/37 wait 304–613 s; ~10% of macOS runs hit a 15 min runnerless timeout | Current setup; 5 concurrent macOS jobs on Free/Pro/Team |
| GitHub larger `macos-latest-xlarge` | M2 Pro, 5-core, 14 GB | $0.102 | $0.43 | Same GitHub macOS pool and concurrency limit; timeouts unchanged | Billed even on public repos; no queue relief expected |
| GitHub larger 12-core macOS | 12-core Intel | $0.077 | $0.32 | Same pool | Intel; not a clear per-workload win over Apple Silicon |
| Blacksmith macOS | M4, 6-core, 24 GB (12-core $0.16) | $0.080 | $0.34 | Provider claims no plan-level limit on concurrent jobs and 2x faster hardware; not measured here | Third-party runner registered as self-hosted; 25 GB cache per repo |
| WarpBuild macOS | M4/M5 Pro, 6-core, 14 GB (12-core $0.16) | $0.080 | $0.34 | Per-org concurrency quota (raised with support); claims up to 3x GitHub speed; not measured here | Third-party runner registered as self-hosted; per-minute billing |

Linux is small in the bill but larger in job count: a full PR run is ~12 Linux job-minutes (median 16.4 total, 4.2 macOS); at Blacksmith's $0.004/min x64 and $0.0025/min ARM that is roughly $0.05 per run, at WarpBuild's $0.004/$0.003 roughly $0.06. The macOS part dominates the spend and the critical path. If a 6-core M4 roughly halves the 249 s darwin job (~125 s instead of 249 s) and its queue does not produce the 5–10 min waits, the full-PR median could drop from 391 s toward ~200 s and the p90 queue wait largely disappears; that is an estimate from the current critical path, not a measurement on either provider.

**What a switch would mean for security and the repository's rules.**

- A third-party provider's runners are self-hosted runners registered to the organisation, even though the provider manages the VM images. Jobs on them receive the workflow's code and environment; our `rust-binary` job has `permissions: contents: read`, `persist-credentials: false`, and no release secret, and the repository is public, so the exposure is limited to the read-only token and the source, but the provider still supplies the image and runs untrusted pull request code. The provider's runner group must be restricted to this repository (and release or tag-triggered workflows should stay on GitHub-hosted runners; `release.yml` must not restore third-party caches).
- Plumber and zizmor do not currently have a rule about runner providers: `.plumber.yaml` checks pinned actions and trusted action owners/URLs, and `rust-cache` and `mise-action` are already in `trustedGithubActions`; changing `runs-on` to a provider label would pass both scanners without any new check. Adding a provider is therefore a manual trust decision and should be an ADR (a new external dependency that other code and the release path would rely on), with the provider added to the organisation rules only after its isolation, image provenance and runner-group scoping are reviewed. If a third-party runner is ever tried, start with a single non-release job (the darwin `rust-binary` leg is the useful test) on a pull request and compare its queue and wall clock over at least 20 runs before moving anything else.

## What to open next

Each resulting change is its own issue:

1. `rust-cache` on `rust-binary` and features jobs with main-only `save-if`, and main-only saving on `rust-ci`; delete the existing pull-request duplicate caches if desired.
2. Only install zig for the Linux `rust-binary` legs (or scope `MISE_ENV: rust-build` to them).
3. Add `rust-cache` to `not-doing` (or share a cache key with `rust-ci`) to shorten every run and docs-only pull requests.
4. Optionally, simplify the features reusable workflow so it does not have mise install Rust when it then immediately runs `rustup`; no timing change was measured, so low priority.

All four are workflow or Builtin changes; if any reaches `pkl/`, it needs the consumer-impact treatment (enforcement, warning and migration path) in its own change.
