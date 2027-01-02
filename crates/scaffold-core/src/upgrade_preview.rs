//! The file plan `upgrade --dry-run` prints (#396): the upgrade is made in a throwaway copy of the repository and the new
//! runner renders that copy with `--dry-run`, so the plan is the one a real upgrade would follow, moves included. The
//! repository itself is not written.

use std::path::Path;

use crate::guard::git;
use crate::layout::FindError;
use crate::upgrade::{Deps, DepsError, UpgradeError, UpgradeOptions, upgrade};

/// Why there is no file plan.
#[derive(Debug)]
pub enum PreviewError {
    /// The root is not a git repository.
    NotARepository,
    /// A file could not be copied.
    Copy {
        path: String,
        source: std::io::Error,
    },
    /// The copy could not be committed.
    NotCommitted,
    Config(FindError),
    Upgrade(Box<UpgradeError>),
    /// The new runner could not be started.
    Render(DepsError),
}

impl std::fmt::Display for PreviewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotARepository => f.write_str("the root is not a git repository"),
            Self::Copy { path, source } => write!(f, "{path}: {source}"),
            Self::NotCommitted => f.write_str("the copy could not be committed"),
            Self::Config(e) => e.fmt(f),
            Self::Upgrade(e) => e.fmt(f),
            Self::Render(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for PreviewError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Copy { source, .. } => Some(source),
            Self::Config(e) => Some(e),
            Self::Upgrade(e) => Some(e.as_ref()),
            Self::Render(e) => Some(e),
            Self::NotARepository | Self::NotCommitted => None,
        }
    }
}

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

/// Copies what git would see in `root` into `scratch` and commits it there, so the render in the copy finds the tree a real upgrade would.
fn copy_repository(root: &Path, scratch: &Path) -> Result<(), PreviewError> {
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
    .ok_or(PreviewError::NotARepository)?;
    for path in listed.split('\0').filter(|p| !p.is_empty()) {
        copy_one(&root.join(path), &scratch.join(path)).map_err(|source| PreviewError::Copy {
            path: path.to_owned(),
            source,
        })?;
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
        git(scratch, args).ok_or(PreviewError::NotCommitted)?;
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
) -> Result<i32, PreviewError> {
    copy_repository(root, scratch)?;
    let config = match opts.config.as_deref() {
        Some(config) => config.to_owned(),
        None => crate::layout::find_config(scratch)
            .map_err(PreviewError::Config)?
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
    upgrade(scratch, requested, &pins_only, deps)
        .map_err(|e| PreviewError::Upgrade(Box::new(e)))?;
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
    deps.exec(&render, scratch).map_err(PreviewError::Render)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::attestation::ReleaseSigner;
    use crate::pins::{MISE_CONFIG, RUNNER_TOOL};
    use crate::testutil::{get, put};
    use crate::upgrade::SystemDeps;
    use std::cell::RefCell;

    /// Answers for the release and records, at the render, what the copy holds. The render exits 3.
    #[derive(Default)]
    struct Fake {
        renders: RefCell<Vec<String>>,
        seen: RefCell<Vec<String>>,
    }

    impl Deps for Fake {
        fn fetch_text(&self, _: &str) -> Result<String, DepsError> {
            Ok(format!("{}  pantheon-scaffold@0.2.0\n", "c".repeat(64)))
        }

        fn verify_attestation(&self, _: &Path, _: &ReleaseSigner) -> Result<(), DepsError> {
            Ok(())
        }

        fn exec(&self, cmd: &[&str], cwd: &Path) -> Result<i32, DepsError> {
            if cmd.get(1) != Some(&"x") {
                return Ok(0);
            }
            self.renders.borrow_mut().push(cmd.join(" "));
            for path in ["tracked", "new", "ignored", "gone", "link"] {
                if cwd.join(path).symlink_metadata().is_ok() {
                    self.seen.borrow_mut().push(path.to_owned());
                }
            }
            assert!(cwd.join("link").is_symlink());
            // Only the pins differ from the commit, as after a real upgrade.
            assert_eq!(
                git(cwd, &["status", "--porcelain"]).unwrap(),
                " M .mise.toml\n M scaffold.pkl\n"
            );
            assert!(get(cwd, "scaffold.pkl").contains("@0.2.0"));
            Ok(3)
        }

        fn evaluate(&self, _: &Path, _: &Path) -> Result<(), DepsError> {
            Ok(())
        }

        fn contract(&self, _: &Path, _: &Path) -> Result<crate::contract::Contract, DepsError> {
            Err(DepsError::NoCommand)
        }
    }

    fn config() -> String {
        format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v0.1.0/pantheon-scaffold@0.1.0::sha256:{}#/Config.pkl\"\n\nreleaseAutomerge = \"variable\"\n",
            "a".repeat(64)
        )
    }

    #[test]
    fn the_new_runner_renders_a_committed_copy_and_the_repository_is_not_written() {
        let repo = tempfile::tempdir().unwrap();
        let root = repo.path();
        put(root, "scaffold.pkl", &config());
        put(
            root,
            MISE_CONFIG,
            &format!("[tools]\n\"{RUNNER_TOOL}\" = \"0.1.0\"\n"),
        );
        put(root, ".gitignore", "ignored\n");
        for path in ["tracked", "gone", "ignored"] {
            put(root, path, "x\n");
        }
        std::os::unix::fs::symlink("tracked", root.join("link")).unwrap();
        git(root, &["init", "--quiet"]).unwrap();
        git(root, &["add", "--all"]).unwrap();
        std::fs::remove_file(root.join("gone")).unwrap();
        put(root, "new", "x\n");
        let scratch = tempfile::tempdir().unwrap();
        let fake = Fake::default();

        let code = preview(
            root,
            scratch.path(),
            "0.2.0",
            &UpgradeOptions::default(),
            &fake,
        );

        assert_eq!(code.unwrap(), 3);
        assert_eq!(*fake.seen.borrow(), ["tracked", "new", "link"]);
        assert_eq!(
            *fake.renders.borrow(),
            [format!(
                "mise x -- pantheon-scaffold render scaffold.pkl --root {} --dry-run",
                scratch.path().display()
            )]
        );
        assert_eq!(get(root, "scaffold.pkl"), config());
    }

    #[test]
    fn a_folder_that_git_does_not_track_has_no_plan() {
        let repo = tempfile::tempdir().unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let result = preview(
            repo.path(),
            scratch.path(),
            "0.2.0",
            &UpgradeOptions::default(),
            &Fake::default(),
        );
        assert_eq!(
            result.unwrap_err().to_string(),
            "the root is not a git repository"
        );
    }

    #[test]
    fn the_real_runner_is_told_to_trust_the_copy() {
        let folder = tempfile::tempdir().unwrap();
        let deps = SystemDeps {
            trusted: Some(folder.path().to_path_buf()),
            ..SystemDeps::default()
        };
        let script = format!(
            "test \"$MISE_TRUSTED_CONFIG_PATHS\" = '{}'",
            folder.path().display()
        );
        assert_eq!(deps.exec(&["sh", "-c", &script], folder.path()).unwrap(), 0);
    }

    #[test]
    fn a_wrapped_error_is_the_source() {
        use std::error::Error;
        let copy = PreviewError::Copy {
            path: "a".into(),
            source: std::io::Error::other("boom"),
        };
        assert_eq!(copy.to_string(), "a: boom");
        assert_eq!(copy.source().unwrap().to_string(), "boom");
        let render = PreviewError::Render(DepsError::NoCommand);
        assert_eq!(render.source().unwrap().to_string(), "no command to run");
        assert!(PreviewError::NotCommitted.source().is_none());
    }
}
