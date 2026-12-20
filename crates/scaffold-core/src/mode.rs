//! Where the executable mode of a file is read from, and how it is set ([ADR-0055](../../../docs/adr/0055-read-the-executable-mode-from-the-git-index-on-windows.md)).
//!
//! On Linux and macOS the filesystem bit is the source of truth. A Windows checkout has no such bit, and neither has a
//! checkout whose `core.fileMode` is false (WSL on a Windows drive reports every file as `0777`), so there the mode is the
//! one the git index records.

use std::path::Path;

use crate::guard::git;

/// The index entry mode of an executable file.
const INDEX_EXECUTABLE: &str = "100755";

/// Where a file's executable mode is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeSource {
    /// The permission bits of the file on disk.
    Filesystem,
    /// The mode git's index records for the file (`git ls-files --stage`).
    Index,
}

impl ModeSource {
    /// The source for the repository at `root`: the index off Unix and wherever `core.fileMode` is false, the
    /// filesystem otherwise.
    #[must_use]
    pub fn of(root: &Path) -> Self {
        let file_mode_off = git(root, &["config", "--get", "core.fileMode"])
            .is_some_and(|out| out.trim().eq_ignore_ascii_case("false"));
        Self::choose(cfg!(unix), file_mode_off)
    }

    /// The choice itself, with its two inputs given.
    #[must_use]
    pub fn choose(unix: bool, file_mode_off: bool) -> Self {
        if unix && !file_mode_off {
            Self::Filesystem
        } else {
            Self::Index
        }
    }

    /// Whether the file `rel` (at `abs` on disk) is executable. `None` when the source cannot say: an untracked file has
    /// no index mode.
    ///
    /// # Errors
    /// Returns the error from reading the file's metadata (`Filesystem` only).
    pub fn is_executable(
        self,
        root: &Path,
        rel: &str,
        abs: &Path,
    ) -> std::io::Result<Option<bool>> {
        match self {
            Self::Filesystem => filesystem_executable(abs).map(Some),
            Self::Index => Ok(index_executable(root, rel)),
        }
    }
}

/// The executable mode of `rel` in the index, `None` when git does not track it or cannot be run.
fn index_executable(root: &Path, rel: &str) -> Option<bool> {
    let out = git(root, &["ls-files", "--stage", "-z", "--", rel])?;
    let mode = out.split(' ').next()?;
    (!mode.is_empty()).then(|| mode == INDEX_EXECUTABLE)
}

#[cfg(unix)]
fn filesystem_executable(abs: &Path) -> std::io::Result<bool> {
    use std::os::unix::fs::PermissionsExt;
    Ok(std::fs::metadata(abs)?.permissions().mode() & 0o111 != 0)
}

/// Off Unix the filesystem is never the source (see [`ModeSource::of`]), so this is only a placeholder that compiles.
#[cfg(not(unix))]
fn filesystem_executable(_abs: &Path) -> std::io::Result<bool> {
    Ok(false)
}

/// Sets the permission bits of `abs` to `0o755` or `0o644`. Off Unix there is no bit to set: the index holds the mode.
///
/// # Errors
/// Returns the error from changing the permissions.
#[cfg(unix)]
pub fn set_executable(abs: &Path, executable: bool) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if executable { 0o755 } else { 0o644 };
    std::fs::set_permissions(abs, std::fs::Permissions::from_mode(mode))
}

/// Off Unix there is no bit to set: the index holds the mode.
///
/// # Errors
/// Never fails.
#[cfg(not(unix))]
pub fn set_executable(_abs: &Path, _executable: bool) -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(root: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .env_remove("GIT_DIR")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    fn repo(file_mode: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        git_in(dir.path(), &["init", "-q"]);
        git_in(dir.path(), &["config", "core.fileMode", file_mode]);
        dir
    }

    #[test]
    fn the_index_is_chosen_off_unix_and_when_file_mode_is_off() {
        assert_eq!(ModeSource::choose(true, false), ModeSource::Filesystem);
        assert_eq!(ModeSource::choose(true, true), ModeSource::Index);
        assert_eq!(ModeSource::choose(false, false), ModeSource::Index);
        assert_eq!(ModeSource::choose(false, true), ModeSource::Index);
    }

    #[test]
    fn a_repository_with_file_mode_off_reads_the_index() {
        assert_eq!(ModeSource::of(repo("false").path()), ModeSource::Index);
        assert_eq!(ModeSource::of(repo("true").path()), ModeSource::Filesystem);
    }

    #[test]
    fn the_index_says_which_tracked_file_is_executable_and_nothing_of_an_untracked_one() {
        let dir = repo("false");
        let root = dir.path();
        std::fs::write(root.join("run.sh"), "#!/bin/sh\n").unwrap();
        std::fs::write(root.join("a.txt"), "a\n").unwrap();
        std::fs::write(root.join("new.sh"), "#!/bin/sh\n").unwrap();
        git_in(root, &["add", "--chmod=+x", "run.sh"]);
        git_in(root, &["add", "a.txt"]);
        let probe = |rel: &str| {
            ModeSource::Index
                .is_executable(root, rel, &root.join(rel))
                .unwrap()
        };
        assert_eq!(probe("run.sh"), Some(true));
        assert_eq!(probe("a.txt"), Some(false));
        assert_eq!(probe("new.sh"), None);
    }

    #[test]
    fn the_index_wins_over_what_the_disk_shows_when_file_mode_is_off() {
        let dir = repo("false");
        let root = dir.path();
        std::fs::write(root.join("a.txt"), "a\n").unwrap();
        git_in(root, &["add", "a.txt"]);
        set_executable(&root.join("a.txt"), true).unwrap();
        assert_eq!(
            ModeSource::Index
                .is_executable(root, "a.txt", &root.join("a.txt"))
                .unwrap(),
            Some(false)
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_filesystem_reads_and_sets_the_bit() {
        let dir = tempfile::tempdir().unwrap();
        let abs = dir.path().join("f");
        std::fs::write(&abs, "x").unwrap();
        set_executable(&abs, true).unwrap();
        assert_eq!(
            ModeSource::Filesystem
                .is_executable(dir.path(), "f", &abs)
                .unwrap(),
            Some(true)
        );
        set_executable(&abs, false).unwrap();
        assert_eq!(
            ModeSource::Filesystem
                .is_executable(dir.path(), "f", &abs)
                .unwrap(),
            Some(false)
        );
    }
}
