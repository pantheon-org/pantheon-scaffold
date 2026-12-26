//! `detach`: leave the package and keep its files as plain files.

use super::{EXIT_OK, EXIT_REFUSED, Flags, Io};

pub(super) fn run_detach(flags: &Flags, io: &mut Io) -> Result<i32, String> {
    use scaffold_core::detach::{DetachKind, DetachOptions, detach};
    let options = DetachOptions {
        dry_run: flags.dry_run,
        force: flags.force,
        ..DetachOptions::default()
    };
    let report = detach(&flags.root, &options).map_err(|e| e.to_string())?;
    for action in &report.actions {
        io.say(&format!("{:<9} {}", action.kind_name(), action.path));
    }
    if !report.refusals.is_empty() {
        let lines: Vec<String> = report.refusals.iter().map(|r| format!("  {r}")).collect();
        io.complain(&format!(
            "refused, nothing was changed:\n{}",
            lines.join("\n")
        ));
        return Ok(EXIT_REFUSED);
    }
    let deleted = report
        .actions
        .iter()
        .filter(|a| a.kind == DetachKind::Delete)
        .count();
    io.say(&if report.dry_run {
        format!("dry run: would delete {deleted} file(s) and remove the manifest")
    } else {
        format!("detached: deleted {deleted} file(s) and removed the manifest, every other file is a plain file now")
    });
    Ok(EXIT_OK)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::EXIT_ERROR;
    use crate::testutil::{checkout, git, go, here, package};

    /// A git repository holding the render of the `smoke-detach` fixture, committed.
    fn detachable() -> tempfile::TempDir {
        let repo = tempfile::tempdir().unwrap();
        git(repo.path(), &["init", "-q", "-b", "main"]);
        std::fs::write(
            repo.path().join(".gitignore"),
            ".pkl-gen/lock\n.pkl-gen/stage/\n.pkl-gen/cache/\n",
        )
        .unwrap();
        let config = checkout()
            .join("crates/scaffold-package-tests/fixtures/smoke-detach/scaffold.pkl")
            .display()
            .to_string();
        let (root, package) = (repo.path().display().to_string(), package());
        let (code, _, err) = go(
            &[
                "render",
                &config,
                "--root",
                &root,
                "--allow-local-package",
                &package,
            ],
            &here(),
        );
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        git(repo.path(), &["add", "-A"]);
        git(repo.path(), &["commit", "-qm", "render"]);
        repo
    }

    fn detach_in(repo: &Path, extra: &[&str]) -> (i32, String, String) {
        let root = repo.display().to_string();
        let mut items = vec!["detach", "--root", root.as_str()];
        items.extend_from_slice(extra);
        go(&items, &here())
    }

    #[test]
    fn detach_without_a_manifest_has_nothing_to_do() {
        let repo = tempfile::tempdir().unwrap();
        let (code, out, err) = detach_in(repo.path(), &[]);
        assert_eq!((code, out.as_str()), (EXIT_ERROR, ""));
        assert_eq!(
            err,
            "no manifest found (.scaffold/manifest.json or .pkl-gen/manifest.json), there is nothing to detach\n"
        );
    }

    #[test]
    fn a_dry_run_of_detach_lists_the_plan_and_changes_nothing() {
        let repo = detachable();
        let (code, out, err) = detach_in(repo.path(), &["--dry-run"]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.starts_with("delete    "), "{out}");
        assert!(out.contains("manifest  .scaffold/manifest.json\n"), "{out}");
        assert!(
            out.ends_with("dry run: would delete 1 file(s) and remove the manifest\n"),
            "{out}"
        );
        assert!(repo.path().join(".scaffold/manifest.json").exists());
    }

    #[test]
    fn detach_deletes_the_marked_files_and_removes_the_manifest() {
        let repo = detachable();
        let (code, out, err) = detach_in(repo.path(), &[]);
        assert_eq!((code, err.as_str()), (EXIT_OK, ""));
        assert!(out.ends_with("detached: deleted 1 file(s) and removed the manifest, every other file is a plain file now\n"), "{out}");
        assert!(!repo.path().join(".pkl-gen").exists() && !repo.path().join(".scaffold").exists());
    }

    #[test]
    fn detach_counts_only_the_files_it_deletes() {
        let repo = detachable();
        std::fs::remove_file(repo.path().join("tool.txt")).unwrap();
        git(repo.path(), &["commit", "-qam", "removed by hand"]);
        let (code, out, _) = detach_in(repo.path(), &["--dry-run"]);
        assert_eq!(code, EXIT_OK);
        assert_eq!(
            out,
            "forget    tool.txt\nmanifest  .scaffold/manifest.json\ndry run: would delete 0 file(s) and remove the manifest\n"
        );
        let (_, out, _) = detach_in(repo.path(), &[]);
        assert!(out.ends_with("detached: deleted 0 file(s) and removed the manifest, every other file is a plain file now\n"), "{out}");
    }

    #[test]
    fn detach_refuses_a_marked_file_that_was_edited_by_hand() {
        let repo = detachable();
        let marked = detach_in(repo.path(), &["--dry-run"])
            .1
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .to_owned();
        std::fs::write(repo.path().join(&marked), "edited\n").unwrap();
        git(repo.path(), &["commit", "-qam", "edit"]);
        let (code, out, err) = detach_in(repo.path(), &[]);
        assert_eq!(code, EXIT_REFUSED);
        // A refused file is not an action, so only the manifest line is listed.
        assert_eq!(out, "manifest  .scaffold/manifest.json\n");
        assert!(
            err.starts_with("refused, nothing was changed:\n  "),
            "{err}"
        );
        assert!(
            err.contains(
                "edited by hand since the last render, so detach will not delete it (use --force)"
            ),
            "{err}"
        );
        assert_eq!(detach_in(repo.path(), &["--force"]).0, EXIT_OK);
    }
}
