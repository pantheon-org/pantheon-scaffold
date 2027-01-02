//! Writes the copy. Git must ignore where it goes, so a file git tracks is never changed.

use std::path::Path;

use super::error::SiteError;
use super::files::WRITTEN;
use crate::guard::git;
use crate::paths::resolve_inside;

/// Why the copy cannot be written, or `None` when it can.
pub(super) fn refusal(root: &Path) -> Option<String> {
    let tracked = git(root, &["ls-files", "-z", "--", WRITTEN[0], WRITTEN[1]]).unwrap_or_default();
    if let Some(path) = tracked.split('\0').find(|path| !path.is_empty()) {
        return Some(format!(
            "git tracks {path}, and this command replaces that folder. Move the pages to docs/, or stop tracking them"
        ));
    }
    let folder = WRITTEN.iter().find(|folder| {
        let inside = format!("{folder}/x");
        git(root, &["check-ignore", "-q", &inside]).is_none()
    })?;
    let below = folder.strip_prefix("site/").unwrap_or(folder);
    Some(format!(
        "git does not ignore {folder}/, and this command writes there. Add the line `{below}/` to site/.gitignore"
    ))
}

/// Replaces what an earlier run wrote with `files`, each a path from the root with its content.
pub(super) fn write(root: &Path, files: &[(String, Vec<u8>)]) -> Result<(), SiteError> {
    let failed = |path: &str, source| SiteError::Io {
        path: path.to_owned(),
        source,
    };
    for folder in WRITTEN {
        let path = resolve_inside(root, folder).map_err(SiteError::Path)?;
        if path.exists() {
            std::fs::remove_dir_all(&path).map_err(|e| failed(folder, e))?;
        }
    }
    for (rel, content) in files {
        let path = resolve_inside(root, rel).map_err(SiteError::Path)?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| failed(rel, e))?;
        }
        std::fs::write(&path, content).map_err(|e| failed(rel, e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{git_repo, put};

    #[test]
    fn both_folders_must_be_ignored() {
        for (ignored, folder) in [
            ("prepared/\n", "src/content/docs/"),
            ("src/content/docs/\n", "prepared/"),
        ] {
            let repo = git_repo(&[("site/.gitignore", ignored)]);
            let refused = refusal(&repo.root).unwrap();
            assert!(
                refused.contains(&format!("the line `{folder}`")),
                "{refused}"
            );
        }
        let repo = git_repo(&[("site/.gitignore", "prepared/\nsrc/content/docs/\n")]);
        assert_eq!(refusal(&repo.root), None);
    }

    #[test]
    fn a_tracked_file_is_named() {
        let repo = git_repo(&[("site/src/content/docs/a.md", "a")]);
        put(&repo.root, ".gitignore", "site/\n");
        let refused = refusal(&repo.root).unwrap();
        assert!(
            refused.starts_with("git tracks site/src/content/docs/a.md"),
            "{refused}"
        );
    }

    #[test]
    fn an_earlier_copy_is_replaced() {
        let repo = git_repo(&[("a", "a")]);
        put(&repo.root, "site/src/content/docs/old.md", "old");
        put(&repo.root, "site/package.json", "{}");
        write(
            &repo.root,
            &[("site/prepared/deep/n".to_owned(), b"new".to_vec())],
        )
        .unwrap();
        assert!(!repo.root.join("site/src/content/docs/old.md").exists());
        assert!(repo.root.join("site/package.json").exists());
        assert_eq!(
            std::fs::read(repo.root.join("site/prepared/deep/n")).unwrap(),
            b"new"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_leads_out_of_the_repository_is_left_alone() {
        let repo = git_repo(&[("site/package.json", "{}")]);
        let outside = tempfile::tempdir().unwrap();
        put(outside.path(), "keep", "k");
        std::os::unix::fs::symlink(outside.path(), repo.root.join("site/prepared")).unwrap();
        assert!(write(&repo.root, &[]).is_err());
        assert!(outside.path().join("keep").exists());
    }
}
