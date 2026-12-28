# The runner binary: build and smoke suite

Added in phase 2b, wave C; the build changed in phase 2, task 2.5. The runner is a Rust program (`crates/scaffold-cli`), built to one standalone binary per target: `linux-x64`, `linux-arm64`, `darwin-arm64` and `windows-x64` (decisions 15 and 34; the Windows one, `pantheon-scaffold-windows-x64.exe`, is a native MSVC build, issue #644). Releases up to 0.1.5 carried an earlier TypeScript build, which is deleted; the first release cut after task 2.5 is the first to carry the Rust one.

## Build

`scaffold-release build-rust --target <linux-x64|linux-arm64|darwin-arm64|windows-x64> [--version <x.y.z>] [--out <dir>]` (from `crates/scaffold-release`; `cargo build --release -p scaffold-release` makes it). `--print-plan` prints what it would run, as JSON, and exits.

- It builds on a machine of the target, except `darwin-arm64`, which a Linux machine builds too ([ADR-0080](adr/0080-publish-releases-without-waiting-for-a-macos-runner.md)). The release workflow and `ci.yml` run it on `ubuntu-latest` (linux-x64 and darwin-arm64), `ubuntu-24.04-arm` and `windows-latest`. A cross-built binary cannot run there, so only its file header is checked.
- One binary per target, named `pantheon-scaffold-<target>` (`pantheon-scaffold-windows-x64.exe` on Windows), as before, so `mise` picks the same files. 4.9 MB for macOS and 5.8 to 6.2 MB for the static Linux builds (measured on the release dry run of 11-11-2026, which musl makes larger than the macOS one because libc is inside), against about 60 MB for the TypeScript build.
- The Linux binaries are **static musl builds** (`x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`): libc is inside the binary, so they run on any Linux distribution whatever its glibc. A normal glibc build would only run on distributions at least as new as the build machine. The macOS binary is linked by `cargo zigbuild` against zig's copy of the system libraries, for macOS 11.0 and later, and carries the linker's ad-hoc signature. The C code of `aws-lc-rs` (the `rustls` provider `ureq` uses since 3.6; `ring` before it) is compiled against musl by `zig cc`, with `AWS_LC_SYS_NO_JITTER_ENTROPY=1`: aws-lc builds its jitter-entropy source with UBSan calls that a static musl link cannot resolve, and the operating system's entropy source is kept. The plan writes a small wrapper script per target (`target/zig-cc/cc-<triple>`) that runs `zig cc -target <arch>-linux-musl` and drops the `--target` flag the `cc` crate adds. Zig comes from mise, pinned in `mise.rust-build.toml` and checksummed in `mise.rust-build.lock`; only the jobs that build a release binary set `MISE_ENV=rust-build`, so no other job downloads it. Run the script locally with `MISE_ENV=rust-build mise x -- bun runner/scripts/build-rust.ts ...`.
- `contract.schema.json` and the repository's `known-bad.json` are compiled in, so a binary reads nothing from the source tree.
- `--version` sets the version the binary reports, at compile time (`SCAFFOLD_VERSION`). Built without it, a binary reports `0.0.0`. The runner and the package are released together under one version.
- After building, the script checks its own output: the binary reports the version it was built for, and on Linux `ldd` says the binary is static. It fails the build if either is wrong.
- `checksums.txt` is written by the release workflow (`scaffold-release release-assets checksums`, from `crates/scaffold-release`), in sha256sum format, after it has the package files and the four binaries in one folder. The release pipeline attests the file, and `upgrade` reads it (see [runner-upgrade.md](runner-upgrade.md)).

The Rust build downloads crates, whose versions `Cargo.lock` fixes (`--locked`) and `cargo-deny` checks in CI, and downloads Zig through mise (a checksummed tarball from ziglang.org) in the release-binary jobs. Those are supply-chain inputs for any Security review of the release pipeline (task 7.5).

## Smoke suite

`scaffold-release smoke <binary> [--version <x.y.z>] [--repo <checkout>]` (from `crates/scaffold-release`; `cargo build --release -p scaffold-release` makes it)

It runs the compiled binary from a directory unrelated to the source tree, against the fixtures and the pkl package of a checkout, and needs `pkl` and `git` on the PATH. 16 checks:

- the version, a usage error, and `contract` from an unrelated directory (the schema is inside the binary)
- `render` with the executable bit, a second render that changes nothing, `check`, drift (exit 4), a refused hand edit (exit 3), `--force`, `detach`
- a held lock (exit 1)
- two paths that differ only by case (exit 1), and a case-only rename (exit 3, old file kept)
- orphan deletion in a clean git repository, and the refusal in a dirty one (git works inside the binary)

It prints the filesystem it ran on. It runs against the release binary on `ubuntu-latest` (linux-x64, case-sensitive), `ubuntu-24.04-arm` (linux-arm64, case-sensitive), `windows-latest` (windows-x64) and, after publication, `macos-latest` (darwin-arm64, case-insensitive by default, in `verify-release`). The `Rust binary <target>` jobs of `ci.yml` build each target as a release does and smoke test all but darwin-arm64. The release workflow does the same on a tag: the smoke job downloads the binary of its own target, and `verify-release` smoke tests the published macOS one.

A run that a service outage failed is re-run by the same workflow: see [ci-outage-retry.md](ci-outage-retry.md). GitHub sometimes cancels a `macos-latest` job after it has waited for a machine that never came: the job shows as cancelled, with no runner and no steps. `.github/workflows/repo-retry-runnerless.yml` runs when a `ci`, `mutation`, `release` or `features-macos` run finishes without success and re-runs its failed jobs, but only when every failed job is a macOS job that never got a runner, and only up to attempt 3 (two retries). A job that ran and failed is never retried, and a run that a newer push replaced is left alone. When the third attempt still has no runner, the workflow leaves a `No macOS runner` warning and the run stays red; re-run it by hand from the run's page. The rules are in `.github/scripts/retry-runnerless-jobs.sh`. When a `ci` run on `main` ends red after retries (or fails on a job that ran), the same script files one Bug issue naming the run and its failed jobs, with Priority `Urgent`, Effort `Medium`, Readiness `Ready` and the first planned Status (`Todo`), so it passes `backlog check` and leads the ranked backlog (`.github/scripts/set-issue-fields.sh`), found by the marker `<!-- ci-failure: RUN_ID -->` in the issue body so a retry or a manual re-run never files it twice. A red run of the nightly `mutation` or `features-macos` workflow on `main` adds a comment to that workflow's open `<workflow>: main run ... is red` issue when there is one, so a run that stays red keeps one issue. A `release` run of a tag that ends red files its own Bug issue saying what was published ([release-process.md](release-process.md)); a dry run started by hand files nothing. The workflow uses the pantheon-ai-bot App token with actions write for the re-run, because a re-run started by `GITHUB_TOKEN` would not trigger the workflow again, and the workflow token with issues write for the issue and pull requests write for the comment on a red release pull request.

## Case-only renames

If the contract renames an owned file only by case (`readme.md` to `README.md`), the runner refuses, whatever the filesystem, and `--force` does not override it. On a case-insensitive filesystem both names are one file, so deleting the orphan would delete the file just rendered. Rename it by hand and render again.

## Not in this wave

Installing the binary through mise, the checksums in the consumer's lock file and the build provenance attestation need a published release. They are done by the release pipeline and verified after publication (see [release-process.md](release-process.md)).
