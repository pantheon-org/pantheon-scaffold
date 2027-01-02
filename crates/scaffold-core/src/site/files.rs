//! The repository's files as git lists them. What git ignores is not there, so it is never published, and the answer is the same on a
//! person's machine as in a workflow.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::guard::git;

use super::error::SiteError;

/// The folders the command writes. They are never read as pages.
pub(super) const WRITTEN: [&str; 2] = ["site/src/content/docs", "site/prepared"];

#[derive(Debug)]
pub(super) struct Files {
    root: PathBuf,
    files: BTreeSet<String>,
    folders: BTreeSet<String>,
}

fn paths(listing: &str) -> impl Iterator<Item = &str> {
    listing.split('\0').filter(|path| !path.is_empty())
}

/// Whether the command writes to where `path` is.
fn is_written(path: &str) -> bool {
    WRITTEN.iter().any(|folder| {
        path.strip_prefix(folder)
            .is_some_and(|p| p.starts_with('/'))
    })
}

impl Files {
    /// Lists the repository whose root is `root`.
    pub(super) fn of(root: &Path) -> Result<Self, SiteError> {
        let real = root.canonicalize().map_err(|source| SiteError::Io {
            path: root.display().to_string(),
            source,
        })?;
        let top = git(&real, &["rev-parse", "--show-toplevel"]).unwrap_or_default();
        // git answers for the repository around a folder that is not one itself.
        if top.trim().is_empty() || Path::new(top.trim()).canonicalize().ok() != Some(real.clone())
        {
            return Err(SiteError::NotRepositoryRoot {
                root: root.to_owned(),
            });
        }
        let listing = git(&real, &["ls-files", "-z", "-co", "--exclude-standard"])
            .ok_or(SiteError::NotListed)?;
        let (mut files, mut folders) = (BTreeSet::new(), BTreeSet::from([String::new()]));
        for path in paths(&listing) {
            let on_disk = real.join(path);
            if on_disk.is_file() {
                files.insert(path.to_owned());
            } else if on_disk.is_dir() {
                // A submodule, or a link to a folder.
                folders.insert(path.to_owned());
            } else {
                continue;
            }
            folders.extend(path.match_indices('/').map(|(at, _)| path[..at].to_owned()));
        }
        Ok(Self {
            root: real,
            files,
            folders,
        })
    }

    pub(super) fn is_file(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    pub(super) fn is_folder(&self, path: &str) -> bool {
        self.folders.contains(path)
    }

    /// The Markdown files a path or a glob names, in path order.
    pub(super) fn markdown(&self, pattern: &str) -> Vec<String> {
        let page = |path: &str| path.ends_with(".md") && self.is_file(path) && !is_written(path);
        if page(pattern) {
            return vec![pattern.to_owned()];
        }
        if !pattern.contains(['*', '?', '[']) {
            return Vec::new();
        }
        let only = format!(":(glob){pattern}");
        let listing = git(
            &self.root,
            &["ls-files", "-z", "-co", "--exclude-standard", "--", &only],
        )
        .unwrap_or_default();
        let found: BTreeSet<&str> = paths(&listing).filter(|path| page(path)).collect();
        found.into_iter().map(str::to_owned).collect()
    }

    /// Where the content of a listed file is. A link to a file git does not list is refused, because following it would publish that file.
    pub(super) fn content(&self, path: &str) -> Result<PathBuf, SiteError> {
        let refused = || SiteError::LinkOutside {
            path: path.to_owned(),
        };
        let real = self
            .root
            .join(path)
            .canonicalize()
            .map_err(|source| SiteError::Io {
                path: path.to_owned(),
                source,
            })?;
        let inside = real.strip_prefix(&self.root).map_err(|_| refused())?;
        if inside.to_str().is_some_and(|p| self.is_file(p)) {
            Ok(real)
        } else {
            Err(refused())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{git as run_git, git_repo, put};

    #[test]
    fn files_git_ignores_or_lost_are_not_listed() {
        let repo = git_repo(&[
            (".gitignore", "secret.md\n"),
            ("docs/a.md", "a"),
            ("docs/deleted.md", "d"),
        ]);
        put(&repo.root, "docs/secret.md", "s");
        put(&repo.root, "docs/deep/new.md", "n");
        std::fs::remove_file(repo.root.join("docs/deleted.md")).unwrap();
        let files = Files::of(&repo.root).unwrap();
        assert!(files.is_file("docs/a.md") && files.is_file("docs/deep/new.md"));
        assert!(!files.is_file("docs/secret.md") && !files.is_file("docs/deleted.md"));
        assert!(files.is_folder("") && files.is_folder("docs") && files.is_folder("docs/deep"));
        assert!(!files.is_folder("docs/a.md") && !files.is_file("docs"));
        assert_eq!(
            files.markdown("docs/**/*.md"),
            ["docs/a.md", "docs/deep/new.md"]
        );
    }

    #[test]
    fn a_glob_stays_in_its_folder_and_finds_markdown_only() {
        let repo = git_repo(&[
            ("docs/b.md", ""),
            ("docs/a.md", ""),
            ("docs/a.txt", ""),
            ("docs/x[1].md", ""),
            ("docs/in/c.md", ""),
        ]);
        let files = Files::of(&repo.root).unwrap();
        assert_eq!(files.markdown("docs/[ab].*"), ["docs/a.md", "docs/b.md"]);
        assert_eq!(files.markdown("docs/?.md"), ["docs/a.md", "docs/b.md"]);
        assert_eq!(files.markdown("docs/x[1].md"), ["docs/x[1].md"]);
        assert_eq!(files.markdown("docs/in/c.md"), ["docs/in/c.md"]);
        for nothing in [
            "docs",
            "docs/a.txt",
            "docs/none.md",
            "../*.md",
            "/docs/*.md",
        ] {
            assert!(files.markdown(nothing).is_empty(), "{nothing}");
        }
    }

    #[test]
    fn what_the_command_wrote_is_never_a_page() {
        let repo = git_repo(&[
            ("site/src/content/docs/a.md", ""),
            ("site/prepared/b.md", ""),
            ("site/prepared-by-hand.md", ""),
        ]);
        let files = Files::of(&repo.root).unwrap();
        assert_eq!(files.markdown("**/*.md"), ["site/prepared-by-hand.md"]);
        assert!(files.markdown("site/prepared/b.md").is_empty());
    }

    #[test]
    fn only_the_root_of_a_repository_is_accepted() {
        let repo = git_repo(&[("docs/a.md", "")]);
        let error = Files::of(&repo.root.join("docs")).unwrap_err().to_string();
        assert!(error.contains("is not the root"), "{error}");
        let plain = tempfile::tempdir().unwrap();
        assert!(
            Files::of(plain.path())
                .unwrap_err()
                .to_string()
                .contains("is not the root")
        );
        assert!(Files::of(&repo.root.join("none")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_followed_only_to_a_file_git_lists() {
        use std::os::unix::fs::symlink;
        let repo = git_repo(&[
            (".gitignore", "secret.md\n"),
            ("AGENTS.md", "x"),
            ("docs/a.md", ""),
        ]);
        let outside = tempfile::NamedTempFile::new().unwrap();
        put(&repo.root, "secret.md", "s");
        symlink("AGENTS.md", repo.root.join("CLAUDE.md")).unwrap();
        symlink("secret.md", repo.root.join("leak.md")).unwrap();
        symlink(outside.path(), repo.root.join("away.md")).unwrap();
        symlink("docs", repo.root.join("guide")).unwrap();
        run_git(&repo.root, &["add", "-A"]);
        let files = Files::of(&repo.root).unwrap();
        assert_eq!(
            files.content("CLAUDE.md").unwrap(),
            repo.root.join("AGENTS.md")
        );
        for path in ["leak.md", "away.md"] {
            let error = files.content(path).unwrap_err().to_string();
            assert!(error.starts_with(&format!("{path} is a link")), "{error}");
        }
        assert!(files.is_folder("guide") && !files.is_file("guide"));
    }
}
