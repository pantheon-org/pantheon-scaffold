//! Deciding which worktrees may go, and removing them. A removal is the one thing in this repository that cannot be taken
//! back, so every refusal is checked before git is asked to remove anything, and git's own refusal is reported, not
//! worked around.

use std::io::Write;
use std::path::{Path, PathBuf};

use super::format::{plural, size};
use super::git::Git;
use super::inventory::{
    Inventory, Provenance, Stray, Unclaimed, Worktree, classify_stray, owner_of, scan,
};

/// What the person asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Options {
    /// Remove, instead of printing what would be removed.
    pub(crate) apply: bool,
    /// Remove worktrees that hold uncommitted files or work that has not landed.
    pub(crate) force: bool,
    /// Also delete build output that no worktree claims.
    pub(crate) sweep_targets: bool,
}

/// What happens to one worktree.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Remove,
    Keep(String),
}

/// Whether a worktree may be removed. `current` is the checkout the command runs in, which is never removed.
///
/// The refusals no flag overrides come first: the current checkout, a locked worktree, one that is not provably this
/// repository's, and one with files owned by another user. Uncommitted files and work that has not landed are refused
/// unless `force` is set.
pub(crate) fn decide(worktree: &Worktree, current: &Path, force: bool) -> Decision {
    if canonical(&worktree.path) == current {
        return Decision::Keep("this is the current checkout".to_owned());
    }
    if worktree.locked {
        return Decision::Keep("it is locked".to_owned());
    }
    match &worktree.provenance {
        Provenance::Ours => {}
        Provenance::Missing => {
            return Decision::Keep("its directory is missing; run git worktree prune".to_owned());
        }
        Provenance::NotOurs(reason) => return Decision::Keep(reason.clone()),
    }
    if let Some(path) = &worktree.foreign {
        return Decision::Keep(format!("owned by another user ({})", path.display()));
    }
    if force {
        return Decision::Remove;
    }
    let mut reasons = Vec::new();
    if worktree.modified > 0 {
        reasons.push(plural(worktree.modified, "modified file", "modified files"));
    }
    if worktree.untracked > 0 {
        reasons.push(plural(
            worktree.untracked,
            "untracked file",
            "untracked files",
        ));
    }
    match worktree.state {
        Some(state) if state.is_finished() => {}
        Some(super::inventory::State::LocalOnly(n)) => {
            reasons.push(plural(n, "commit on no remote", "commits on no remote"));
        }
        Some(_) => reasons.push("pushed but not merged".to_owned()),
        None => reasons.push("its state could not be read".to_owned()),
    }
    if reasons.is_empty() {
        Decision::Remove
    } else {
        Decision::Keep(reasons.join(", "))
    }
}

fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Runs the prune and prints what it did. Returns the exit code: 1 when git refused a removal or a sweep failed.
pub(crate) fn run(
    git: &Git,
    inventory: &Inventory,
    current: &Path,
    options: Options,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let mut failed = false;
    let mut freed = 0u64;
    for worktree in &inventory.worktrees {
        match decide(worktree, current, options.force) {
            Decision::Keep(reason) => {
                let _ = writeln!(out, "keep {}: {reason}", worktree.name);
            }
            Decision::Remove if !options.apply => {
                freed += worktree.target_bytes;
                let _ = writeln!(
                    out,
                    "would remove {} ({})",
                    worktree.name,
                    size(worktree.target_bytes)
                );
            }
            Decision::Remove => match remove(git, inventory, worktree, options.force) {
                Ok(()) => {
                    freed += worktree.target_bytes;
                    let _ = writeln!(
                        out,
                        "removed {} ({})",
                        worktree.name,
                        size(worktree.target_bytes)
                    );
                }
                Err(message) => {
                    failed = true;
                    let _ = writeln!(err, "{}: {message}", worktree.name);
                }
            },
        }
    }
    for stray in &inventory.strays {
        match &stray.kind {
            Unclaimed::IndependentClone | Unclaimed::NotRegistered => {}
            Unclaimed::Sweepable | Unclaimed::NotCargoTarget | Unclaimed::HoldsOtherFiles => {
                if options.sweep_targets {
                    sweep(stray, options.apply, &mut freed, &mut failed, out, err);
                }
            }
        }
    }
    let verb = if options.apply { "freed" } else { "would free" };
    let _ = writeln!(out, "{verb} {}", size(freed));
    i32::from(failed)
}

/// Asks git to remove the worktree and everything in it, build output included. A refusal leaves the worktree where it
/// was, still registered, and is returned as the message to report.
fn remove(
    git: &Git,
    inventory: &Inventory,
    worktree: &Worktree,
    force: bool,
) -> Result<(), String> {
    let path = worktree.path.to_string_lossy();
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&path);
    git.run(&inventory.main, &args)
        .map_err(|message| format!("git worktree remove failed: {message}"))?;
    if worktree.path.exists() {
        return Err(format!(
            "git worktree remove succeeded but {} is still there",
            worktree.path.display()
        ));
    }
    Ok(())
}

/// Deletes the build output of a directory no worktree claims, after proving again that it is only that.
fn sweep(
    stray: &Stray,
    apply: bool,
    freed: &mut u64,
    failed: &mut bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) {
    let kind = classify_stray(&stray.path);
    if kind != Some(Unclaimed::Sweepable) {
        let reason = kind.as_ref().map_or("it is gone", Unclaimed::reason);
        let _ = writeln!(out, "keep {}: {reason}", stray.path.display());
        return;
    }
    let found = scan(
        &stray.path,
        owner_of(
            &stray
                .path
                .parent()
                .map_or_else(PathBuf::new, Path::to_path_buf),
        ),
    );
    if let Some(path) = found.foreign {
        let _ = writeln!(
            out,
            "keep {}: owned by another user ({})",
            stray.path.display(),
            path.display()
        );
        return;
    }
    if !apply {
        *freed += found.target_bytes;
        let _ = writeln!(
            out,
            "would sweep {} ({})",
            stray.path.display(),
            size(found.target_bytes)
        );
        return;
    }
    let result = std::fs::remove_dir_all(stray.path.join("target"))
        .and_then(|()| std::fs::remove_dir(&stray.path));
    match result {
        Ok(()) => {
            *freed += found.target_bytes;
            let _ = writeln!(
                out,
                "swept {} ({})",
                stray.path.display(),
                size(found.target_bytes)
            );
        }
        Err(e) => {
            *failed = true;
            let _ = writeln!(err, "{}: {e}", stray.path.display());
        }
    }
}
