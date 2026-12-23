# Running `check` in a consumer repository's CI

`pantheon-scaffold check` renders in memory and compares the result with the owned files on disk. It writes nothing and exits 4 when a file differs or is missing, or when a consumer still has a retired path (below). A repository enforces its scaffold by running it on pull requests.

An owned file also differs when its executable mode is wrong. On Linux and macOS `check` reads the permission bit on disk. On Windows, and in a checkout whose `core.fileMode` is false (WSL on a Windows drive, where every file looks executable), it reads the mode git's index records instead, and skips a file that is not tracked yet, since it has none ([runner-lifecycle.md](runner-lifecycle.md#the-executable-mode), [ADR-0055](adr/0055-read-the-executable-mode-from-the-git-index-on-windows.md)). The fix for a wrong index mode is `git update-index --chmod=+x <path>` (or `--chmod=-x`).

On Windows, `check` compares the text with every CRLF read as LF, because Git for Windows defaults to `core.autocrlf=true` and so checks out every owned file with CRLF; a real content difference is still drift, shown as a plain diff under a note that CRLF was read as LF. Linux and macOS compare the bytes exactly.

A repository that adopts the package already has this job: `Builtins.scaffoldCheck(options)` renders it as `.github/workflows/scaffold-check.yml` in `standardWorkflows`, so `init`, `migrate` and `render` write it. The rendered workflow keeps its pull-request trigger and gates its job on non-documentation changes at the job level, so the required check still reports on a documentation-only pull request ([workflow-layer.md](workflow-layer.md#changed-path-policy)). The sample job below is the copy to use when a repository writes its own workflow instead: save it as `.github/workflows/scaffold-check.yml` at the repository root. Success is the check appearing as `Scaffold check` on the next pull request and passing; a red one lists the files that drifted or are missing, and `render` fixes them.

The sample job is `crates/scaffold-package-tests/fixtures/consumer-check.yml`. It includes the `changes` classifier job and the job-level `if:` the rendered workflow uses, so a documentation-only pull request skips the check without leaving a required status check unreported; a repository that writes it by hand also needs `.github/scripts/changed-paths.sh` from `Builtins.baseFiles(options)` (or sets `options.alwaysRun { "scaffold-check" }` and omits both). A test asserts the properties that make it safe to run on code from forks:

- It runs on `pull_request`, never `pull_request_target`, because it evaluates a scaffold config that a fork can change.
- It uses no repository or organisation secrets. The only token is the built-in `GITHUB_TOKEN` with `contents: read`, which mise uses to avoid download rate limits.
- Every action is pinned by SHA, and the tools come from the committed lock file with `mise install --locked`.
- pkl runs with restricted modules and resources, so the evaluated file cannot read arbitrary files.

A consumer that still has a retired path (the root `scaffold.pkl`, the root `presets/` or `.pkl-gen/manifest.json`, [ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)) gets one warning line per path from `render` and `upgrade`: the old path, where it belongs, and `pantheon-scaffold render` from a clean git tree to move it; under `--strict`, `render` refuses with exit 3 instead, before anything is written. `check` fails such a repository with exit 4, as it does drift, and prints the same lines. The package's own repository is neither warned nor failed ([ADR-0064](adr/0064-leave-the-packages-own-repository-out-of-the-scaffold-layout.md)).

When the package or a pin cannot be fetched, `check` retries (3 attempts by default, `--attempts`) and then fails closed with exit 1. It never reports a pass it could not verify. A newly created release can answer 404 for several minutes, which is why a fetch failure is retried.

The sample job keeps `.pkl-gen/cache` with `actions/cache` (pinned by SHA), so a warm cache lets `check` render when GitHub is unreachable. The `.gitignore` that the scaffold renders already ignores `.pkl-gen/cache/`; a repository that does not use it adds that line itself. The runner also warns when the package version is on the known-bad list, and `--strict` turns that warning into exit 3. See [runner-lifecycle.md](runner-lifecycle.md).

Detection only covers repositories that run this job. A repository that never adds it, or edits the workflow, is not checked (decision 62 of the plan).
