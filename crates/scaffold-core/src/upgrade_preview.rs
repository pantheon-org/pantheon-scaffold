//! The file plan `upgrade --dry-run` prints (#396): the upgrade is made in a throwaway copy of the repository and the new
//! runner renders that copy with `--dry-run`, so the plan is the one a real upgrade would follow, moves included. The
//! repository itself is not written.

use std::path::Path;

use crate::guard::git;
use crate::upgrade::{Deps, UpgradeOptions, upgrade};

/// Copies one file or link. A tracked file deleted from the work tree and a submodule are left out.
fn copy_one(from: &Path, to: &Path) -> std::io::Result<()> {
    let Ok(meta) = from.symlink_metadata() else {
        return Ok(());
    };
    if meta.is_dir() {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    #[cfg(unix)]
    if meta.file_type().is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    std::fs::copy(from, to).map(|_| ())
}

/// Copies what git would see in `root` into `scratch` and commits it there, so the render in the copy finds a clean tree.
fn copy_repository(root: &Path, scratch: &Path) -> Result<(), String> {
    let listed = git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )
    .ok_or_else(|| "the root is not a git repository".to_owned())?;
    for path in listed.split('\0').filter(|p| !p.is_empty()) {
        copy_one(&root.join(path), &scratch.join(path)).map_err(|e| format!("{path}: {e}"))?;
    }
    let commit = [
        "-c",
        "user.name=preview",
        "-c",
        "user.email=preview@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=/dev/null",
        "commit",
        "--quiet",
        "--allow-empty",
        "--message",
        "preview",
    ];
    for args in [
        &["init", "--quiet"][..],
        &["add", "--all", "--force"],
        &commit,
    ] {
        git(scratch, args).ok_or_else(|| "the copy could not be committed".to_owned())?;
    }
    Ok(())
}

/// Upgrades a copy of `root` in `scratch` and runs the new runner's `render --dry-run` on it, which prints the plan.
/// Returns the exit code of that render.
///
/// # Errors
/// Returns why there is no plan: the root is not a git repository, the copy or the upgrade of the copy fails, or the new
/// runner cannot be started.
pub fn preview(
    root: &Path,
    scratch: &Path,
    requested: &str,
    opts: &UpgradeOptions,
    deps: &dyn Deps,
) -> Result<i32, String> {
    copy_repository(root, scratch)?;
    let config = match opts.config.as_deref() {
        Some(config) => config.to_owned(),
        None => crate::layout::find_config(scratch)
            .map_err(|e| e.to_string())?
            .to_owned(),
    };
    let pins_only = UpgradeOptions {
        config: Some(config.clone()),
        dry_run: false,
        no_render: true,
        strict: false,
        force: opts.force,
        base_url: opts.base_url.clone(),
        lock: crate::lock::LockOptions {
            ci: opts.lock.ci,
            stale_after: opts.lock.stale_after,
        },
    };
    upgrade(scratch, requested, &pins_only, deps).map_err(|e| e.to_string())?;
    let root_text = scratch.display().to_string();
    let render = [
        "mise",
        "x",
        "--",
        "pantheon-scaffold",
        "render",
        config.as_str(),
        "--root",
        root_text.as_str(),
        "--dry-run",
    ];
    deps.exec(&render, scratch)
}
