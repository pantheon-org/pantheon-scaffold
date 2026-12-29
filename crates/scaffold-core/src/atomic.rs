//! Rewriting a file a person may have edited, so that an interrupted run leaves either the old content or the new one:
//! the content goes to a temporary file beside it, which is then renamed over it.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Replaces what `path` holds with `bytes`, or creates it. An existing file keeps its permissions, a symlink keeps
/// pointing where it did, and a file that could not be written in place is still refused. A run that is killed can leave a
/// `.scaffold-*.tmp` file beside it.
///
/// # Errors
/// Returns an error when the file cannot be written; `path` then holds what it held before.
pub fn write(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    write_with(path, |file| file.write_all(bytes.as_ref()))
}

fn write_with(path: &Path, fill: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let target = if path.is_symlink() {
        path.canonicalize()?
    } else {
        path.to_path_buf()
    };
    // A rename replaces a read-only file without a word, so ask first whether the file itself may be written.
    let kept = match OpenOptions::new().write(true).open(&target) {
        Ok(file) => Some(file.metadata()?.permissions()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let folder = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut builder = tempfile::Builder::new();
    builder.prefix(".scaffold-").suffix(".tmp");
    // A new file gets the mode any other new file would, not the owner-only mode of a temporary one.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    let mut staged = builder.tempfile_in(folder)?;
    fill(staged.as_file_mut())?;
    if let Some(permissions) = kept {
        staged.as_file().set_permissions(permissions)?;
    }
    staged.as_file().sync_all()?;
    staged.persist(&target).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{get, put};

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_write_that_fails_part_way_leaves_the_file_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "hk.pkl", "mine\n");

        let error = write_with(&dir.path().join("hk.pkl"), |file| {
            file.write_all(b"ha")?;
            Err(io::Error::other("disk full"))
        })
        .unwrap_err();

        assert_eq!(error.to_string(), "disk full");
        assert_eq!(get(dir.path(), "hk.pkl"), "mine\n");
        assert_eq!(names(dir.path()), ["hk.pkl"]);
    }

    #[test]
    fn a_write_replaces_the_content_and_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "hk.pkl", "a longer old text\n");
        write(&dir.path().join("hk.pkl"), "new\n").unwrap();
        assert_eq!(get(dir.path(), "hk.pkl"), "new\n");
        assert_eq!(names(dir.path()), ["hk.pkl"]);
    }

    #[test]
    fn the_new_content_is_staged_beside_the_file() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "hk.pkl", "mine\n");
        let mut beside = 0;
        write_with(&dir.path().join("hk.pkl"), |_| {
            beside = names(dir.path()).len();
            Ok(())
        })
        .unwrap();
        // Anywhere else could be another filesystem, where the rename over the file fails.
        assert_eq!(beside, 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_was_not_there_gets_the_mode_of_any_new_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "plain", "x");
        write(&dir.path().join("new"), "x").unwrap();
        let mode = |name: &str| {
            std::fs::metadata(dir.path().join(name))
                .unwrap()
                .permissions()
                .mode()
        };
        assert_eq!(mode("new"), mode("plain"));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_stays_one_and_its_target_is_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "real/hk.pkl", "old\n");
        std::os::unix::fs::symlink("real/hk.pkl", dir.path().join("hk.pkl")).unwrap();
        write(&dir.path().join("hk.pkl"), "new\n").unwrap();
        assert!(dir.path().join("hk.pkl").is_symlink());
        assert_eq!(get(dir.path(), "real/hk.pkl"), "new\n");
    }

    #[test]
    fn a_read_only_file_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "hk.pkl", "mine\n");
        let path = dir.path().join("hk.pkl");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions).unwrap();
        // Root writes a read-only file anyway, so there is nothing to refuse.
        if OpenOptions::new().write(true).open(&path).is_ok() {
            return;
        }
        let error = write(&path, "new\n").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(get(dir.path(), "hk.pkl"), "mine\n");
    }
}
