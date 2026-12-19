# ADR-0055: Read the executable mode from the git index on Windows

- **Status:** Proposed
- **Date:** 2026-12-19
- **Provenance:** Recommended by spike #237 (outcome comment on the issue); not yet decided by the owner.

## Context

The contract gives every file a mode, `Mode::Regular` or `Mode::Executable`. The runner enforces it from the filesystem: `check` reads `mode & 0o111` (`crates/scaffold-core/src/check.rs`), and `apply` reads it in `has_exec` and writes `0o755` or `0o644` in `write_atomic` and in the chmod pass (`crates/scaffold-core/src/apply.rs`). A Windows checkout has no executable bit, and `std::os::unix` does not compile there, so a Windows runner (#236) needs a rule for what the mode means. WSL on a Windows drive (`/mnt/c`) has the opposite problem: every file reports `0777`, so every non-executable owned file would look like drift.

## Decision

- On Linux and macOS the filesystem bit stays the source of truth. Nothing changes there.
- On Windows, and wherever git's `core.fileMode` is false, the mode is the one the git index records, read with `git ls-files --stage -z -- <paths>` (`100755` against `100644`). The runner already runs git (`guard.rs`, `cache_folders.rs`).
- `check` reports `Reason::Mode` for a tracked file whose index mode differs from the contract, with the fix `git update-index --chmod=+x <path>` (or `-x`). An untracked file has no recorded mode, so only its content is checked.
- `render` on that path writes content only and never stages. For a new file whose contract mode is executable, and for any tracked file whose index mode differs from the contract mode (in either direction), it warns, naming the file and giving `git add --chmod=+x <path>` for a new file or `git update-index --chmod=+x <path>` (or `-x`) for a tracked one; `--strict` turns the warning into a failure. `check` reports the same tracked-file case as `Reason::Mode`.
- The rule is the same for every file class. The rendered `.sh` scripts do not need to run on Windows; the runner only keeps their recorded mode right.
- One function chooses the mode source (`Filesystem` or `Index`), so both are testable on Linux.

## Alternatives considered

- **Skip the mode check on Windows.** Simple, but a Windows contributor could commit a script that loses its executable bit and nothing would notice.
- **Stage the mode from `render` with `git update-index --chmod=+x`.** Rejected: the runner stages nothing today, and changing the user's index as a side effect is surprising.
- **Use the index on every platform.** Rejected: it changes working Linux and macOS behaviour for no gain, and fails outside a git work tree.
- **Compare against the file extension or a shebang.** Rejected: the contract, not the content, says what is executable.

## Consequences

- Windows and WSL-on-drvfs stop reporting false mode drift; Linux and macOS are untouched.
- `check` on Windows needs git on the `PATH`, which a repository the runner manages already has.
- A new executable file on Windows needs one extra command from the user, which the warning prints.
- The production sites that read or write the bit (`check.rs`, and `apply.rs` at `has_exec`, `write_atomic` and the chmod pass) are put behind the mode source. A `cargo check --target x86_64-pc-windows-msvc` from Linux guards against a new `std::os::unix` use.
- Line endings are a separate Windows blocker, tracked in #628.

## Evidence

- Spike #237 and its outcome comment; implementation in #236.
- [Runner lifecycle](../runner-lifecycle.md) for where `check` and `render` fit.
- `crates/scaffold-core/src/check.rs`, `crates/scaffold-core/src/apply.rs`.
