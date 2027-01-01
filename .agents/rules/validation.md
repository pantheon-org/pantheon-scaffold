# Validation commands

Run these before finishing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
mise run build
mise run test:rust
cargo build -p scaffold-cli && SCAFFOLD_BIN="$PWD/target/debug/pantheon-scaffold" cargo test -p scaffold-features
bash .github/scripts/check-toolchain-version.sh
bash .github/scripts/check-not-doing.sh
bash .github/scripts/check-tools-freshness.sh
bash .github/scripts/check-deny-due.sh
bash .github/scripts/check-cli-reference.sh
mise run lint:shell
bash .github/scripts/check-builtin-asset-tests.sh
mise run test:shell
mise run test:handover
mise run test:issue-session
rumdl check .
bash .github/scripts/check-links.sh
bash .github/scripts/check-docs-drift.sh "$(git merge-base origin/main HEAD)"
bash .github/scripts/check-loosened-gates.sh "$(git merge-base origin/main HEAD)"
```

A documentation-only change runs the tests too: they read `AGENTS.md`, the agent rules and skills, and pages and data under `docs/`, and one scans every tracked file. So CI's `Build, test, lint` and the `test` pre-push step run on it here ([git-hooks.md](git-hooks.md)).

`mise run build` runs `cargo build --workspace --locked`, and `mise run test:rust` runs `cargo nextest run --workspace --exclude scaffold-features --locked` and then `cargo test --doc` with the same flags, because nextest runs no doctests ([ADR-0073](../../docs/adr/0073-adopt-cargo-nextest-here-and-offer-it-in-rust-ci.md)). `.github/nextest.toml` stops a test that runs longer than three minutes. Both tasks go through `.github/scripts/mitts-or-cargo.sh`: with Mitts where `mise install --include-lazy` installed the version pinned in `mise.toml`, and with cargo where it did not, as on an Intel Mac, which Mitts does not build for ([ADR-0061](../../docs/adr/0061-build-and-test-the-rust-workspace-with-mitts-locally-now-and-in-ci-after-measurement.md)). Mitts restores the dependencies another worktree already built instead of compiling them again; #520 measured a warm `check` at 10.3 s against 29.7 s with cargo. `mise run check` does the same for `check --workspace --all-targets --locked`. Run them through `mise run`, not the script on its own: the tests run `pkl`, `hk` and other pinned tools, and mise puts those on the `PATH` for a task, while outside it they resolve to mise's shims, which have no version to give in a test's temporary repository. Formatting, clippy, the features run and the contract guard stay on cargo.

`clippy.toml` holds the function size and nesting thresholds of the `rust-complexity` Builtin (cognitive complexity 15, 100 lines, 7 arguments, type complexity 250), and `[workspace.lints.clippy]` in `Cargo.toml` turns the four lints on, so the clippy command above enforces them. The same table turns on `allow_attributes` and `allow_attributes_without_reason`, so a lint is silenced only with `#[expect(..., reason = "...")]` (Rule 1 of [rust.md](rust.md)); an inner `#![allow(..., reason = "...")]` is the one form they let through.

`check-cli-reference.sh` lints the runner's and release tool's exported `__usage_spec__` specs with the pinned `usage` CLI, generates `docs/cli-reference.md` and `docs/release-reference.md`, formats them with the pinned `rumdl` and `.rumdl.toml`, and compares them with the committed pages. It needs both binaries built (`cargo build --locked -p scaffold-cli -p scaffold-release`) and `usage` and `rumdl` from `mise install --locked`; after a deliberate CLI change, regenerate the pages with `bash .github/scripts/check-cli-reference.sh --write`.

`SCAFFOLD_BIN` must be an absolute path: cargo runs the feature harness from `crates/scaffold-features/`, so `target/debug/pantheon-scaffold` would not be found and every scenario would fail at its first step. CI sets it to `${{ github.workspace }}/target/debug/pantheon-scaffold`.

`check-tools-freshness.sh` runs `scaffold-release tools check` against `pkl/Tools.pkl`: every pinned constant carries a `verified: YYYY-MM-DD` line in its doc comment, the configuration constants carry `unpinned: <reason>`, and the check fails when a verified date is missing, not a real date, in the future or older than 90 days. When a bump or a re-check moves a value, update its date to the day it was checked; CI's `Tools freshness` job runs the same script on every pull request and push to `main`.

`check-deny-due.sh` runs `scaffold-release deny due` against `deny.toml`: every `[advisories] ignore` entry ends its `reason` with `Review by DD-MM-YYYY`. An entry whose date is on or before today, in UTC, is a warning and the script passes; an entry with no date, or a file it cannot read, fails it. When an ignore is looked at again, move its date in the `reason`; the `Tools freshness` job runs the same script after `check-tools-freshness.sh`, even when that one failed.

The workspace tests run real tools from the PATH: `pkl`, `hk`, `mise`, `shellcheck` and `actionlint`. Without them a handful of tests fail, and not every failure names the tool (the hook test reports exit code 127 when `shellcheck` is missing). `mise install --locked`, with mise activated in the shell, puts every one of them on the PATH at the pinned version. nextest runs every test even after one fails (`fail-fast = false`). The `package_uri` tests run `pkl project package`, which asks github.com whether the version is already published; behind a TLS-intercepting proxy, copy the proxy's CA bundle into `~/.pkl/cacerts/` so pkl trusts it.

`rumdl` (config in `.rumdl.toml`) is pinned in `mise.toml` (0.3.10), so `mise install --locked` installs the version these commands expect. So is `lychee` (0.24.2), which `check-links.sh` runs offline: it checks every link from one tracked Markdown file to another and to a heading, and leaves out `CHANGELOG.md` as `rumdl` does. `check-links.sh online` checks the external links, which the weekly `links` workflow runs instead of a pull request. Rust is 1.96.1. The version is named in `rust-toolchain.toml`, `mise.toml` (or `.mise.toml` where the package owns the pins) and the rustup steps in `.github/workflows/ci.yml`, and the three must agree; `check-toolchain-version.sh` reads `.mise.toml` when it exists and `mise.toml` otherwise, and fails CI when they disagree. Other tools are pinned in `mise.toml` (`mise install --locked`).

When a change touches a workflow Builtin, also run `zizmor --offline --min-severity high .github/workflows` with zizmor at the version in `pkl/Tools.pkl`, as the `zizmor` job does: an audit can crash on an expression with no finding listed, and actionlint does not see it.

The `arbitre` workflow reports [arbitre](https://github.com/jdx/arbitre)'s findings on the workflows and never fails on them ([ADR-0065](../../docs/adr/0065-run-arbitre-as-an-advisory-workflow-linter.md)). To see them before pushing, run `mise install --locked github:jdx/arbitre` once, then `mise x github:jdx/arbitre -- arbitre`. A finding the repository accepts goes in `.github/arbitre.yaml` with its reason.

When a change touches a skill under `.agents/skills/`, the `Audit skills` job validates and grades every skill, and fails below B. The auditor is not pinned in `mise.toml`, so a local run needs the release binary on the PATH; the two commands and the bar are in [agent-skills.md](../../docs/agent-skills.md#running-the-auditor), and the job runs the same script, `.github/scripts/audit-skills.sh`.

These commands are the minimum, not the whole of CI. When a change can alter what a repository renders (anything under `pkl/`, the fixtures or the option matrix), also run the frozen-baseline snapshot and compare, as [rendered-files.md](rendered-files.md#the-frozen-baseline) says. A CI failure that none of these commands reproduces is written down in [failures.md](failures.md).

When a change touches Rust source under `crates/scaffold-core/src`, `crates/scaffold-cli/src` or `crates/scaffold-release/src`, or `.cargo/mutants.toml`, run mutation testing on the branch diff before pushing, as the `Mutation tests` job does (`cargo-mutants` 27.1.0, not pinned in `mise.toml`):

```bash
git diff origin/main...HEAD > /tmp/pr.diff
cargo mutants --package scaffold-core --features schema --jobs 2 --in-diff /tmp/pr.diff
cargo mutants --package scaffold-cli --package scaffold-release --jobs 2 --in-diff /tmp/pr.diff
```

No local command runs the whole mutant set, and neither does a push to `main`: the `mutation` workflow (`.github/workflows/ci-mutation.yml`) runs it nightly in twelve shards (`--shard k/12 --sharding round-robin`, with `k` from 0 to 11), and on any pull request that changes that workflow ([ADR-0052](../../docs/adr/0052-mutate-the-pushed-diff-on-main-and-the-full-set-nightly-in-shards.md), [ADR-0103](../../docs/adr/0103-run-the-nightly-mutant-set-in-twelve-shards-of-at-most-90-minutes.md)). To reproduce one shard, run its two commands with `--shard <k>/12 --sharding round-robin` in place of `--in-diff`. A shard that passes three quarters of its 90-minute limit adds a warning to the run: add a shard to the matrix then, not after a shard is cut off.

A survivor is a missing test: add one that kills it, or exclude it by name in `.cargo/mutants.toml` with the reason beside it as [failures.md](failures.md) says, and a `Gate-Loosened: <reason>` line in a commit message of the branch. `check-loosened-gates.sh` compares the `exclude_globs` and `exclude_re` entries with the base and fails an added one without that line; the `Loosened gates` job, a required check, and the `loosened-gates` pre-push step run it. It exits 2, and so fails the job, when it could not compare: the base is not a commit, or either list could not be read, written or compared. It reads no other key of the file, and no `--exclude` flag of a workflow or script. The `mutation` step of the `hk` pre-push hook runs the same package commands against the branch diff through `.github/scripts/run-mutation-tests.sh`, only for the package sets the diff touches, under `nice` and `taskpolicy` with `--jobs 1` and `--jobserver-tasks` at half the logical CPUs, and skips locally while another worktree holds the mutation lock; its `test` step runs `cargo nextest run --workspace --exclude scaffold-features --locked` and `cargo test --doc`, so a Rust change is tested before the push ([git-hooks.md](git-hooks.md)).

The contract guard runs inside the workspace tests. `contract.schema.json` is generated from the types in `crates/scaffold-core/src/contract.rs`: change a type, run the generator, and commit what it writes. When the change touches the contract, run the guard alone for a fast loop:

```bash
cargo run -p scaffold-core --example render-contract-schema --features schema
cargo test -p scaffold-core --lib contract_drift --features schema --locked
cargo test -p scaffold-core --lib contract_schema --features schema --locked
cargo test -p scaffold-package-tests --test contract_schema --locked
```

[docs/contract-drift.md](../../docs/contract-drift.md) says what each guard compares, and why the schema, the runner and the package must change together.
