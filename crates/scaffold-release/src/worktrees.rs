//! The worktrees command: an inventory of the linked worktrees agents work in, and a prune of the finished ones.
//!
//! Every agent session works in its own worktree under `.opencode/worktrees/`, each with its own cargo `target/`, so build
//! output piles up and deleting by hand risks work that exists nowhere else. `list` says what each worktree holds and
//! where its work stands. `prune` prints what it would remove and removes nothing until `--apply`; it keeps a worktree
//! with uncommitted or untracked files, or with commits on no remote, unless `--force`. Work counts as landed when its
//! commit is on the base branch, when the same change is there under another hash (a squash or a cherry-pick), or when a
//! merged pull request had this commit as its head.
//!
//! A worktree is removed only when its `.git` file proves it belongs to this repository. A directory with a `.git`
//! directory of its own is an independent clone and is never touched.

mod format;
mod git;
mod inventory;
mod prune;

use std::io::Write;
use std::path::Path;

use format::size;
use git::Git;
use inventory::{Inventory, Provenance, Unclaimed};

/// What the command was asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    List,
    Prune(PruneOptions),
}

pub(crate) use prune::Options as PruneOptions;

/// The command line, read.
#[derive(Debug, Clone)]
pub(crate) struct Options {
    /// The branch work must be on to count as merged, as a git revision.
    pub(crate) base: String,
    pub(crate) mode: Mode,
}

/// Runs `worktrees list` or `worktrees prune` in the checkout `root`. Exit 0 on success, 1 on a refusal from git or a
/// failed removal.
pub(crate) fn command(
    options: &Options,
    root: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let git = Git::from_env();
    let gh = std::env::var("SCAFFOLD_GH").unwrap_or_else(|_| "gh".to_owned());
    let inventory = match inventory::gather(&git, &gh, root, &options.base) {
        Ok(inventory) => inventory,
        Err(message) => {
            let _ = writeln!(err, "{message}");
            return 1;
        }
    };
    match options.mode {
        Mode::List => {
            print_list(&inventory, out);
            0
        }
        Mode::Prune(prune_options) => {
            print_left_alone(&inventory, out);
            let current = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
            prune::run(&git, &inventory, &current, prune_options, out, err)
        }
    }
}

fn print_list(inventory: &Inventory, out: &mut dyn Write) {
    let width =
        |f: fn(&inventory::Worktree) -> usize| inventory.worktrees.iter().map(f).max().unwrap_or(0);
    let name_width = width(|w| w.name.len()).max("NAME".len());
    let branch_width =
        width(|w| w.branch.as_deref().unwrap_or("(detached)").len()).max("BRANCH".len());
    let _ = writeln!(
        out,
        "{:<name_width$}  {:<branch_width$}  {:<10}  {:>3}  {:>3}  TARGET",
        "NAME", "BRANCH", "STATE", "MOD", "NEW"
    );
    let mut total = 0u64;
    let mut missing = 0usize;
    for worktree in &inventory.worktrees {
        total += worktree.target_bytes;
        let state = match (&worktree.provenance, worktree.state) {
            (Provenance::Missing, _) => {
                missing += 1;
                "missing"
            }
            (Provenance::NotOurs(_), _) => "not-ours",
            (Provenance::Ours, Some(state)) => state.label(),
            (Provenance::Ours, None) => "unknown",
        };
        let _ = writeln!(
            out,
            "{:<name_width$}  {:<branch_width$}  {:<10}  {:>3}  {:>3}  {}",
            worktree.name,
            worktree.branch.as_deref().unwrap_or("(detached)"),
            state,
            worktree.modified,
            worktree.untracked,
            size(worktree.target_bytes),
        );
    }
    let count = inventory.worktrees.len();
    let _ = writeln!(
        out,
        "{} {}, {} of build output",
        count,
        if count == 1 { "worktree" } else { "worktrees" },
        size(total)
    );
    if missing > 0 {
        let _ = writeln!(
            out,
            "{missing} registered without a directory: run git worktree prune"
        );
    }
    for stray in &inventory.strays {
        match stray.kind {
            Unclaimed::Sweepable => {
                let _ = writeln!(
                    out,
                    "unclaimed target {} ({})",
                    stray.path.display(),
                    size(stray.target_bytes)
                );
            }
            Unclaimed::NotCargoTarget | Unclaimed::HoldsOtherFiles => {
                let _ = writeln!(
                    out,
                    "unclaimed target {} ({}): {}",
                    stray.path.display(),
                    size(stray.target_bytes),
                    stray.kind.reason()
                );
            }
            Unclaimed::IndependentClone | Unclaimed::NotRegistered => {
                let _ = writeln!(
                    out,
                    "left alone {}: {}",
                    stray.path.display(),
                    stray.kind.reason()
                );
            }
        }
    }
}

/// The directories the prune will never touch, named so nobody wonders why they are still there.
fn print_left_alone(inventory: &Inventory, out: &mut dyn Write) {
    for stray in &inventory.strays {
        if matches!(
            stray.kind,
            Unclaimed::IndependentClone | Unclaimed::NotRegistered
        ) {
            let _ = writeln!(
                out,
                "left alone {}: {}",
                stray.path.display(),
                stray.kind.reason()
            );
        }
    }
}
