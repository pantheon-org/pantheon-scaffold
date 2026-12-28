//! The delete guard. It is evaluated once, before the runner writes anything, and it only ever answers "refuse, and
//! why". git is a required tool of the runner, so a root that is not a git work tree cannot delete. Ported from
//! `runner/src/guard.ts`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::path_moves::is_pkl;
use crate::pins::package_version_in;
use crate::relocate::text_with_import;

/// Runs git in `root` with every GIT_* variable removed, so a hook or a linked worktree cannot redirect it. `None` when
/// git fails or cannot be started.
pub(crate) fn git(root: &Path, args: &[&str]) -> Option<String> {
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(root).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Returns the reasons deletion is refused, empty when it is allowed. The tracked tree must be clean, a sparse or
/// partial checkout counts as not clean, and a file git does not track is never deleted. A shallow checkout is fine.
pub fn delete_guard(root: &Path, paths: &[&str]) -> Vec<String> {
    if !is_work_tree(root) {
        return vec!["not a git repository: orphan files cannot be deleted without git to confirm the tree is clean".to_owned()];
    }
    let mut reasons = unclean_tree(root, "deleted");
    reasons.extend(untracked(root, paths, "it is never deleted"));
    reasons
}

/// Returns the reasons replacing the files at `paths` is refused, empty when it is allowed. The same checks as
/// [`delete_guard`]: git holds what the files held, so the diff of the commit that follows is the record of what was lost and the
/// way back, because a write that fails part-way does not restore the files it already replaced.
pub fn replace_guard(root: &Path, paths: &[&str]) -> Vec<String> {
    if !is_work_tree(root) {
        return vec![
            "not a git repository: files cannot be replaced without git to keep what they held"
                .to_owned(),
        ];
    }
    let mut reasons = unclean_tree(root, "replaced");
    reasons.extend(untracked(root, paths, "its content would be lost"));
    reasons
}

/// Returns the reasons moving the paths at `paths` with `git mv` is refused, empty when it is allowed. The same checks as
/// [`delete_guard`]: the move is a rename git records, so the commit that follows shows it and is the way back (ADR-0062).
pub fn move_guard(root: &Path, paths: &[&str]) -> Vec<String> {
    if !is_work_tree(root) {
        return vec![
            "not a git repository: the layout is moved with git mv, so nothing is moved without git".to_owned(),
        ];
    }
    let mut reasons = unclean_tree(root, "moved");
    reasons.extend(untracked(root, paths, "it is not moved"));
    reasons
}

/// Returns the reasons a move the contract declares is refused (ADR-0074). Only the files being moved must be tracked and
/// unchanged: `upgrade` has just rewritten the pins when its render runs, and a rename of another, committed file loses nothing.
pub fn declared_move_guard(root: &Path, paths: &[&str]) -> Vec<String> {
    if !is_work_tree(root) {
        return vec![
            "not a git repository: a file is moved with git mv, so nothing is moved without git"
                .to_owned(),
        ];
    }
    let mut reasons = untracked(root, paths, "it is not moved");
    for path in paths {
        let status = git(
            root,
            &["status", "--porcelain", "--untracked-files=no", "--", path],
        );
        if status.is_none_or(|out| !out.trim().is_empty()) {
            reasons.push(format!(
                "{path}: has uncommitted changes, commit or stash them so it can be moved"
            ));
        }
    }
    reasons
}

/// The changes a `render` that stopped before it wrote the manifest may have left uncommitted, by path (ADR-0082).
#[derive(Debug, Default)]
pub struct Unfinished<'a> {
    /// The owned files that equal the render, content and mode.
    pub rendered: BTreeSet<&'a str>,
    /// The files the manifest records as owned, the config no longer renders and the disk no longer holds.
    pub deleted: BTreeSet<&'a str>,
    /// The declared moves already made, as new path to old path.
    pub moved: BTreeMap<&'a str, &'a str>,
    /// The seeded files whose imports a move of a pkl module rewrites.
    pub repointed: BTreeSet<&'a str>,
}

impl Unfinished<'_> {
    /// Keeps the moves whose staged content is the committed content of the old path: what `git mv` of an unchanged file
    /// leaves. Anything else staged there is the owner's.
    fn verify_moves(&mut self, root: &Path) {
        let blob = |spec: String| git(root, &["rev-parse", "--verify", "--quiet", &spec]);
        self.moved.retain(|to, from| {
            let staged = blob(format!(":./{to}"));
            staged.is_some() && staged == blob(format!("HEAD:./{from}"))
        });
    }

    /// Keeps the seeded files that hold exactly what was committed, with the imports of the verified moves rewritten. A file
    /// that still imports an old path was not rewritten for that move, so it must hold the committed line. Anything else in the
    /// file, a changed mode included, is the owner's.
    fn verify_imports(&mut self, root: &Path) {
        let moved = &self.moved;
        self.repointed.retain(|path| {
            let (Ok(disk), Some(committed), Some(modes)) = (
                std::fs::read_to_string(root.join(path)),
                git(root, &["show", &format!("HEAD:./{path}")]),
                git(root, &["diff", "HEAD", "--summary", "--", path]),
            ) else {
                return false;
            };
            let expected = moved
                .iter()
                .filter(|(_, from)| is_pkl(from))
                .filter(|(to, from)| text_with_import(&disk, from, to) == disk)
                .fold(committed, |text, (to, from)| {
                    text_with_import(&text, from, to)
                });
            modes.is_empty() && disk == expected
        });
    }

    /// Whether a porcelain status line is a change the interrupted render made, or one that loses nothing because the disk
    /// already holds the render. Staged content the disk does not hold is never one, except that of a verified move.
    fn made(&self, line: &str) -> bool {
        let (Some(state), Some(paths)) = (line.get(..2), line.get(3..)) else {
            return false;
        };
        let (from, path) = paths
            .split_once(" -> ")
            .map_or((None, paths), |(from, to)| (Some(from), to));
        let gone = |path| self.deleted.contains(path) || self.moved.values().any(|f| *f == path);
        let rendered = self.rendered.contains(path);
        let moved = self.moved.contains_key(path);
        let repointed = self.repointed.contains(path);
        let expected = match state {
            " D" | "D " => gone(path),
            " M" => rendered || repointed,
            _ if state.ends_with(' ') => rendered || moved || repointed,
            _ if state.ends_with('M') => rendered && moved,
            _ => false,
        };
        expected && from.is_none_or(gone)
    }
}

/// The guard of the orphan deletion a `render` does: [`delete_guard`], except that the scaffold's own uncommitted changes
/// ([`own_changes`]) do not count, unless one of them is to be deleted (ADR-0076), and neither do those of an interrupted render
/// (ADR-0082).
pub fn render_delete_guard(
    root: &Path,
    paths: &[&str],
    mut unfinished: Unfinished<'_>,
) -> Vec<String> {
    if !is_work_tree(root) {
        return delete_guard(root, paths);
    }
    unfinished.verify_moves(root);
    unfinished.verify_imports(root);
    let mut reasons =
        unclean_tree_but(root, "deleted", &|path| !paths.contains(&path), &unfinished);
    reasons.extend(untracked(root, paths, "it is never deleted"));
    reasons
}

/// The guard of the layout move a `render` does: [`move_guard`], except that the scaffold's own uncommitted changes do not
/// count. `git mv` carries an uncommitted change to the new path, so a moved file keeps it.
pub fn render_move_guard(root: &Path, paths: &[&str]) -> Vec<String> {
    if !is_work_tree(root) {
        return move_guard(root, paths);
    }
    let mut reasons = unclean_tree_but(root, "moved", &|_| true, &Unfinished::default());
    reasons.extend(untracked(root, paths, "it is not moved"));
    reasons
}

/// Where a consumer's config can be, the oldest layout first.
const CONFIGS: [&str; 3] = ["scaffold.pkl", ".scaffold.pkl", ".scaffold/config.pkl"];

/// A file `upgrade` or the layout move writes: the config, its Presets, the runner pin, the lock and the manifest.
fn is_scaffold_input(path: &str) -> bool {
    let preset = (path.starts_with("presets/") || path.starts_with(".scaffold/presets/"))
        && path.ends_with(".pkl");
    preset
        || CONFIGS.contains(&path)
        || [
            ".mise.toml",
            "mise.lock",
            ".pkl-gen/manifest.json",
            ".scaffold/manifest.json",
        ]
        .contains(&path)
}

/// Whether the scaffold is part-way through its own change: `upgrade` has moved the package pin and nothing is committed
/// yet, or the layout move to `.scaffold/` is staged.
fn own_changes(root: &Path, status: &str) -> bool {
    let staged_move = status.lines().any(|line| {
        line.strip_prefix("R")
            .and_then(|rest| rest.get(2..))
            .and_then(|paths| paths.split_once(" -> "))
            .is_some_and(|(from, to)| is_scaffold_input(from) && to.starts_with(".scaffold/"))
    });
    let committed = CONFIGS
        .iter()
        .find_map(|config| git(root, &["show", &format!("HEAD:{config}")]));
    let current = CONFIGS
        .iter()
        .find_map(|config| std::fs::read_to_string(root.join(config)).ok());
    let version = |text: Option<String>| text.as_deref().and_then(package_version_in);
    let pins_moved = matches!(
        (version(committed), version(current)),
        (Some(before), Some(after)) if before != after
    );
    staged_move || pins_moved
}

fn is_work_tree(root: &Path) -> bool {
    git(root, &["rev-parse", "--is-inside-work-tree"]).is_some_and(|out| out.trim() == "true")
}

/// A sparse or partial checkout, a failing `git status`, or uncommitted changes to tracked files. `done` completes "so nothing is …".
fn unclean_tree(root: &Path, done: &str) -> Vec<String> {
    tree_reasons(root, done, None, &Unfinished::default())
}

/// [`unclean_tree`] for a `render`: a change to a scaffold input that `allowed` accepts does not count while
/// [`own_changes`] holds, and neither does a change `unfinished` accounts for.
fn unclean_tree_but(
    root: &Path,
    done: &str,
    allowed: &dyn Fn(&str) -> bool,
    unfinished: &Unfinished<'_>,
) -> Vec<String> {
    tree_reasons(root, done, Some(allowed), unfinished)
}

fn tree_reasons(
    root: &Path,
    done: &str,
    allowed: Option<&dyn Fn(&str) -> bool>,
    unfinished: &Unfinished<'_>,
) -> Vec<String> {
    let mut reasons = Vec::new();
    let sparse = git(root, &["config", "--get", "core.sparseCheckout"])
        .is_some_and(|out| out.trim() == "true");
    let partial = git(root, &["config", "--get", "extensions.partialClone"])
        .is_some_and(|out| !out.trim().is_empty());
    if sparse || partial {
        reasons.push(format!(
            "a sparse or partial checkout is treated as not clean, so nothing is {done}"
        ));
    }
    let Some(status) = git(root, &["status", "--porcelain", "--untracked-files=no"]) else {
        reasons.push("git status failed, so the tree cannot be confirmed clean".to_owned());
        return reasons;
    };
    let own = allowed.filter(|_| own_changes(root, &status));
    let lines: Vec<String> = status
        .lines()
        .filter(|line| !own.is_some_and(|allowed| is_own(line, allowed)))
        .filter(|line| own.is_none() || !is_old_runner_pin(root, line))
        .filter(|line| !unfinished.made(line))
        .map(|line| format!("    {line}"))
        .collect();
    if !lines.is_empty() {
        reasons.push(format!(
            "the tracked tree is not clean, commit or stash first:\n{}",
            lines.join("\n")
        ));
    }
    reasons
}

/// Whether every path of a porcelain status line is a scaffold input that `allowed` accepts.
fn is_own(line: &str, allowed: &dyn Fn(&str) -> bool) -> bool {
    line.get(3..).is_some_and(|paths| {
        paths
            .split(" -> ")
            .all(|path| is_scaffold_input(path) && allowed(path))
    })
}

/// Whether a porcelain status line is `mise.toml` with nothing changed but the runner pin. A runner before 0.5.0 keeps its
/// pin there, so its `upgrade` leaves that one edit for the render of the new runner. Any other edit of the file is the
/// person's own.
fn is_old_runner_pin(root: &Path, line: &str) -> bool {
    let pin = format!("\"{}\"", crate::pins::RUNNER_TOOL);
    let without_pin = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|line| !line.trim_start().starts_with(&pin))
            .map(str::to_owned)
            .collect()
    };
    line == " M mise.toml"
        && matches!(
            (
                git(root, &["show", "HEAD:./mise.toml"]),
                std::fs::read_to_string(root.join("mise.toml")),
            ),
            (Some(committed), Ok(disk)) if without_pin(&committed) == without_pin(&disk)
        )
}

/// One reason per path git does not track, ending "so `because`".
fn untracked(root: &Path, paths: &[&str], because: &str) -> Vec<String> {
    paths
        .iter()
        .filter(|path| git(root, &["ls-files", "--error-unmatch", "--", path]).is_none())
        .map(|path| format!("{path}: not tracked by git, so {because}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{git, git_repo, put};

    fn joined(root: &Path, paths: &[&str]) -> String {
        delete_guard(root, paths).join("\n")
    }

    #[test]
    fn the_move_guard_passes_a_clean_tree_and_names_what_it_refuses() {
        let repo = git_repo(&[("scaffold.pkl", "x\n"), ("presets/a.pkl", "y\n")]);
        assert!(move_guard(&repo.root, &["scaffold.pkl", "presets"]).is_empty());
        put(&repo.root, "scaffold.pkl", "changed\n");
        put(&repo.root, "new.pkl", "z\n");
        assert_eq!(
            move_guard(&repo.root, &["scaffold.pkl", "new.pkl"]).join("\n"),
            "the tracked tree is not clean, commit or stash first:\n     M scaffold.pkl\nnew.pkl: not tracked by git, so it is not moved"
        );
        let bare = tempfile::tempdir().unwrap();
        assert_eq!(
            move_guard(bare.path(), &["scaffold.pkl"]),
            [
                "not a git repository: the layout is moved with git mv, so nothing is moved without git"
            ]
        );
    }

    #[test]
    fn a_clean_tracked_tree_with_a_tracked_file_passes() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        assert!(delete_guard(&repo.root, &["a.txt"]).is_empty());
    }

    #[test]
    fn a_modified_tracked_file_makes_the_tree_not_clean_and_is_listed_indented() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        put(&repo.root, "a.txt", "changed\n");
        assert_eq!(
            joined(&repo.root, &["a.txt"]),
            "the tracked tree is not clean, commit or stash first:\n     M a.txt"
        );
    }

    #[test]
    fn a_staged_change_makes_the_tree_not_clean() {
        let repo = git_repo(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
        put(&repo.root, "b.txt", "changed\n");
        git(&repo.root, &["add", "b.txt"]);
        assert!(joined(&repo.root, &["a.txt"]).contains("not clean"));
    }

    #[test]
    fn an_untracked_file_is_never_deleted_and_does_not_block_a_tracked_one() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        put(&repo.root, "new.txt", "u\n");
        assert_eq!(
            joined(&repo.root, &["new.txt"]),
            "new.txt: not tracked by git, so it is never deleted"
        );
        assert!(delete_guard(&repo.root, &["a.txt"]).is_empty());
    }

    #[test]
    fn a_directory_that_is_not_a_git_repository_refuses() {
        let dir = tempfile::tempdir().unwrap();
        put(dir.path(), "a.txt", "a\n");
        assert_eq!(
            joined(dir.path(), &["a.txt"]),
            "not a git repository: orphan files cannot be deleted without git to confirm the tree is clean"
        );
    }

    #[test]
    fn a_sparse_checkout_counts_as_not_clean() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        git(&repo.root, &["config", "core.sparseCheckout", "true"]);
        assert!(
            joined(&repo.root, &["a.txt"])
                .contains("a sparse or partial checkout is treated as not clean")
        );
    }

    #[test]
    fn a_partial_clone_counts_as_not_clean() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        git(&repo.root, &["config", "extensions.partialClone", "origin"]);
        assert!(joined(&repo.root, &["a.txt"]).contains("sparse or partial"));
    }

    #[test]
    fn a_shallow_checkout_is_not_refused() {
        let source = git_repo(&[("a.txt", "a\n")]);
        put(&source.root, "a.txt", "two\n");
        git(&source.root, &["commit", "-qam", "second"]);
        let parent = tempfile::tempdir().unwrap();
        let clone = parent.path().join("clone");
        git(
            &source.root,
            &[
                "clone",
                "-q",
                "--depth",
                "1",
                &format!("file://{}", source.root.display()),
                clone.to_str().unwrap(),
            ],
        );
        assert_eq!(
            git(&clone, &["rev-parse", "--is-shallow-repository"]).trim(),
            "true"
        );
        assert!(delete_guard(&clone, &["a.txt"]).is_empty());
    }

    #[test]
    fn a_tracked_file_in_a_subfolder_is_found() {
        let repo = git_repo(&[("dir/a.txt", "a\n")]);
        assert!(delete_guard(&repo.root, &["dir/a.txt"]).is_empty());
    }

    #[test]
    fn a_missing_file_is_not_tracked() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        assert_eq!(
            joined(&repo.root, &["gone.txt"]),
            "gone.txt: not tracked by git, so it is never deleted"
        );
    }

    fn replace_reasons(root: &Path, paths: &[&str]) -> String {
        replace_guard(root, paths).join("\n")
    }

    #[test]
    fn replacing_tracked_files_in_a_clean_tree_is_allowed() {
        let repo = git_repo(&[("a.txt", "a\n"), ("dir/b.txt", "b\n")]);
        assert!(replace_guard(&repo.root, &["a.txt", "dir/b.txt"]).is_empty());
    }

    #[test]
    fn replacing_is_refused_while_a_tracked_file_has_uncommitted_changes() {
        let repo = git_repo(&[("a.txt", "a\n"), ("b.txt", "b\n")]);
        put(&repo.root, "b.txt", "changed\n");
        assert_eq!(
            replace_reasons(&repo.root, &["a.txt"]),
            "the tracked tree is not clean, commit or stash first:\n     M b.txt"
        );
    }

    #[test]
    fn replacing_an_untracked_file_is_refused_and_names_the_file_once_per_path() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        put(&repo.root, "new.txt", "u\n");
        assert_eq!(
            replace_reasons(&repo.root, &["a.txt", "new.txt"]),
            "new.txt: not tracked by git, so its content would be lost"
        );
    }

    #[test]
    fn replacing_outside_a_git_repository_is_refused() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        put(dir.path(), "a.txt", "a\n");
        assert_eq!(
            replace_reasons(dir.path(), &["a.txt"]),
            "not a git repository: files cannot be replaced without git to keep what they held"
        );
    }

    #[test]
    fn a_sparse_checkout_stops_a_replace_and_a_delete_each_in_its_own_words() {
        let repo = git_repo(&[("a.txt", "a\n")]);
        git(&repo.root, &["config", "core.sparseCheckout", "true"]);
        assert_eq!(
            replace_reasons(&repo.root, &["a.txt"]),
            "a sparse or partial checkout is treated as not clean, so nothing is replaced"
        );
        assert_eq!(
            joined(&repo.root, &["a.txt"]),
            "a sparse or partial checkout is treated as not clean, so nothing is deleted"
        );
    }

    #[test]
    fn a_git_dir_in_the_environment_cannot_redirect_the_guard() {
        // Run the guard in a child process with GIT_DIR pointing at another repository, because changing this
        // process's environment would affect the other tests.
        let other = git_repo(&[("x.txt", "x\n")]);
        let repo = git_repo(&[("a.txt", "a\n")]);
        let exe = std::env::current_exe().unwrap();
        let output = std::process::Command::new(exe)
            .args([
                "guard::tests::child_for_the_git_dir_test",
                "--exact",
                "--nocapture",
                "--include-ignored",
            ])
            .env("SCAFFOLD_GUARD_CHILD_ROOT", &repo.root)
            .env("GIT_DIR", other.root.join(".git"))
            .env("GIT_WORK_TREE", &other.root)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    #[ignore = "run only by the test above, in a child process"]
    fn child_for_the_git_dir_test() {
        let root = std::env::var("SCAFFOLD_GUARD_CHILD_ROOT").unwrap();
        assert!(delete_guard(Path::new(&root), &["a.txt"]).is_empty());
    }

    fn pinned(version: &str) -> String {
        format!(
            "amends \"package://github.com/pantheon-org/pantheon-scaffold/releases/download/v{version}/pantheon-scaffold@{version}#/Config.pkl\"\n"
        )
    }

    /// A committed consumer on 0.9.0 with an old workflow.
    fn on_090() -> crate::testutil::Repo {
        git_repo(&[
            ("scaffold.pkl", &pinned("0.9.0")),
            (".mise.toml", "a\n"),
            ("presets/ci.pkl", "p\n"),
            (".pkl-gen/manifest.json", "{}\n"),
            ("old.yml", "o\n"),
            ("README.md", "r\n"),
        ])
    }

    fn upgrade_pins(root: &Path) {
        put(root, "scaffold.pkl", &pinned("0.10.0"));
        put(root, ".mise.toml", "b\n");
        put(root, "presets/ci.pkl", "q\n");
        put(root, ".pkl-gen/manifest.json", "{ }\n");
    }

    #[test]
    fn a_render_after_an_upgrade_may_delete_and_move_with_the_pins_uncommitted() {
        let repo = on_090();
        upgrade_pins(&repo.root);
        assert!(render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()).is_empty());
        assert!(render_move_guard(&repo.root, &["scaffold.pkl", "presets"]).is_empty());
        // Every other command still wants a clean tree.
        assert!(!delete_guard(&repo.root, &["old.yml"]).is_empty());
        assert!(!move_guard(&repo.root, &["scaffold.pkl"]).is_empty());
    }

    #[test]
    fn a_render_may_delete_after_it_moved_the_layout() {
        let repo = on_090();
        std::fs::create_dir(repo.root.join(".scaffold")).unwrap();
        git(&repo.root, &["mv", "scaffold.pkl", ".scaffold/config.pkl"]);
        assert_eq!(
            render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()),
            Vec::<String>::new()
        );
    }

    #[test]
    fn other_uncommitted_changes_still_refuse_and_are_the_only_ones_named() {
        let repo = on_090();
        upgrade_pins(&repo.root);
        put(&repo.root, "README.md", "mine\n");
        assert_eq!(
            render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()),
            ["the tracked tree is not clean, commit or stash first:\n     M README.md"]
        );
    }

    #[test]
    fn an_edited_config_on_the_same_package_is_not_the_scaffolds_own_change() {
        let repo = on_090();
        put(
            &repo.root,
            "scaffold.pkl",
            &format!("{}// mine\n", pinned("0.9.0")),
        );
        assert!(!render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()).is_empty());
        assert!(!render_move_guard(&repo.root, &["scaffold.pkl"]).is_empty());
    }

    #[test]
    fn a_file_to_delete_that_has_an_uncommitted_change_still_refuses() {
        let repo = on_090();
        upgrade_pins(&repo.root);
        assert!(
            !render_delete_guard(&repo.root, &[".mise.toml"], Unfinished::default()).is_empty()
        );
    }

    fn on_042() -> crate::testutil::Repo {
        git_repo(&[
            ("scaffold.pkl", &pinned("0.4.2")),
            ("mise.toml", OLD_MISE),
            ("old.yml", "o\n"),
        ])
    }

    const OLD_MISE: &str =
        "[tools]\npkl = \"latest\"\n\"github:pantheon-org/pantheon-scaffold\" = \"0.4.2\"\n";

    #[test]
    fn a_render_after_a_0_4_upgrade_passes_the_runner_pin_in_mise_toml() {
        let repo = on_042();
        put(&repo.root, "scaffold.pkl", &pinned("0.13.0"));
        put(
            &repo.root,
            "mise.toml",
            &OLD_MISE.replace("0.4.2", "0.13.0"),
        );
        assert_eq!(
            render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()),
            Vec::<String>::new()
        );
        assert_eq!(
            render_move_guard(&repo.root, &["scaffold.pkl"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_mise_toml_with_the_persons_own_edit_is_still_refused() {
        let repo = on_042();
        put(&repo.root, "scaffold.pkl", &pinned("0.13.0"));
        put(
            &repo.root,
            "mise.toml",
            &OLD_MISE
                .replace("0.4.2", "0.13.0")
                .replace("latest", "0.32.0"),
        );
        assert_eq!(
            render_delete_guard(&repo.root, &["old.yml"], Unfinished::default()),
            ["the tracked tree is not clean, commit or stash first:\n     M mise.toml"]
        );
    }

    #[test]
    fn a_runner_pin_edit_without_an_upgrade_is_still_refused() {
        let repo = on_042();
        put(
            &repo.root,
            "mise.toml",
            &OLD_MISE.replace("0.4.2", "0.13.0"),
        );
        assert!(!render_move_guard(&repo.root, &["scaffold.pkl"]).is_empty());
    }

    #[test]
    fn only_a_pkl_file_among_the_presets_is_a_scaffold_input() {
        assert!(is_scaffold_input("presets/ci.pkl"));
        assert!(!is_scaffold_input("presets/notes.md"));
        assert!(!is_scaffold_input("docs/other.pkl"));
    }

    #[test]
    fn a_consumers_own_move_into_scaffold_does_not_excuse_a_changed_pin_file() {
        let repo = on_090();
        std::fs::create_dir(repo.root.join(".scaffold")).unwrap();
        git(&repo.root, &["mv", "README.md", ".scaffold/README.md"]);
        put(&repo.root, ".mise.toml", "b\n");
        let reasons = render_delete_guard(&repo.root, &["old.yml"], Unfinished::default());
        assert!(reasons[0].contains(".mise.toml"), "{reasons:?}");
    }

    /// The status lines `Unfinished` accounts for: `i` had its imports rewritten, `r` equals the render, `d` is a deleted orphan, `o` was moved to `m`, and `mr`
    /// was moved from `x` and already holds the render.
    #[test]
    fn a_status_line_is_the_interrupted_renders_only_when_nothing_of_the_owners_is_in_it() {
        let unfinished = Unfinished {
            rendered: ["r", "mr"].into(),
            deleted: ["d"].into(),
            moved: [("m", "o"), ("mr", "x")].into(),
            repointed: ["i"].into(),
        };
        for line in [
            " M r",
            "M  r",
            "A  r",
            " D d",
            "D  d",
            "D  o",
            "R  o -> m",
            "A  m",
            "RM x -> mr",
            "AM mr",
            "R  d -> r",
            "R  x -> m",
            " M i",
            "M  i",
        ] {
            assert!(unfinished.made(line), "{line}");
        }
        for line in [
            " M other",
            "MM r",
            "MM i",
            " D i",
            "R  other -> i",
            "AM r",
            " T r",
            " D r",
            "MD d",
            "AD d",
            "UD d",
            "UU r",
            " M d",
            " M m",
            "RM o -> m",
            "R  other -> m",
            "R  other -> r",
            "R  o -> other",
            "D  other",
            "RM o -> r",
            "C  r -> m",
            "RD o -> m",
            "RT x -> mr",
            "AD mr",
            "",
            "??",
        ] {
            assert!(!unfinished.made(line), "{line}");
        }
    }

    #[test]
    fn a_move_counts_only_while_the_index_holds_what_was_committed_at_the_old_path() {
        let repo = git_repo(&[("o", "1\n2\n3\n4\n"), ("gone", "g\n")]);
        let refused = || {
            let unfinished = Unfinished {
                moved: [("m", "o")].into(),
                ..Unfinished::default()
            };
            render_delete_guard(&repo.root, &["gone"], unfinished)
        };
        git(&repo.root, &["mv", "o", "m"]);
        assert_eq!(refused(), Vec::<String>::new());
        put(&repo.root, "m", "1\n2\n3\n4\nmine\n");
        git(&repo.root, &["add", "m"]);
        assert_eq!(
            refused(),
            ["the tracked tree is not clean, commit or stash first:\n    R  o -> m"]
        );
        git(&repo.root, &["rm", "-q", "--cached", "m"]);
        assert_eq!(
            refused(),
            ["the tracked tree is not clean, commit or stash first:\n    D  o"],
            "nothing is staged at the new path"
        );
    }

    #[test]
    fn a_rewritten_import_counts_only_when_nothing_else_in_the_file_changed() {
        let committed = "import \"a.pkl\"\nimport \"b.pkl\"\nimport \"c.toml\"\nx = 1\n";
        let kept = |disk: &str, prepare: &dyn Fn(&Path)| {
            let repo = git_repo(&[
                ("a.pkl", "a\n"),
                ("b.pkl", "b\n"),
                ("c.toml", "c\n"),
                ("hk.pkl", committed),
            ]);
            std::fs::create_dir(repo.root.join("m")).unwrap();
            for name in ["a.pkl", "b.pkl", "c.toml"] {
                git(&repo.root, &["mv", name, &format!("m/{name}")]);
            }
            put(&repo.root, "hk.pkl", disk);
            prepare(&repo.root);
            let mut unfinished = Unfinished {
                moved: [
                    ("m/a.pkl", "a.pkl"),
                    ("m/b.pkl", "b.pkl"),
                    ("m/c.toml", "c.toml"),
                ]
                .into(),
                repointed: ["hk.pkl", "missing.pkl"].into(),
                ..Unfinished::default()
            };
            unfinished.verify_moves(&repo.root);
            unfinished.verify_imports(&repo.root);
            assert!(!unfinished.repointed.contains("missing.pkl"));
            unfinished.repointed.contains("hk.pkl")
        };
        let nothing = |_: &Path| {};
        let one = committed.replace("a.pkl", "m/a.pkl");
        let both = one.replace("b.pkl", "m/b.pkl");
        assert!(kept(committed, &nothing), "no import rewritten yet");
        assert!(kept(&one, &nothing), "stopped between two moves");
        assert!(kept(&both, &nothing));
        for (disk, why) in [
            (both.replace("= 1", "= 2"), "an owner's line"),
            (format!("{both}\n"), "an added line"),
            (both.replace("m/a.pkl", "n/a.pkl"), "another target"),
            (
                both.replace("c.toml", "m/c.toml"),
                "a module that is not pkl",
            ),
            (String::new(), "a truncated file"),
        ] {
            assert!(!kept(&disk, &nothing), "{why}");
        }
        let staged_owner_module = |root: &Path| {
            put(root, "m/a.pkl", "mine\n");
            git(root, &["add", "m/a.pkl"]);
        };
        assert!(!kept(&both, &staged_owner_module), "a move not verified");
        let executable = |root: &Path| {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(root.join("hk.pkl"), mode).unwrap();
        };
        assert!(!kept(&both, &executable), "a changed mode");
    }

    #[test]
    fn an_import_the_owner_pointed_back_at_the_old_path_is_an_edit() {
        let repo = git_repo(&[("a.pkl", "a\n"), ("hk.pkl", "import \"m/a.pkl\"\n")]);
        std::fs::create_dir(repo.root.join("m")).unwrap();
        git(&repo.root, &["mv", "a.pkl", "m/a.pkl"]);
        put(&repo.root, "hk.pkl", "import \"a.pkl\"\n");
        let mut unfinished = Unfinished {
            moved: [("m/a.pkl", "a.pkl")].into(),
            repointed: ["hk.pkl"].into(),
            ..Unfinished::default()
        };
        unfinished.verify_imports(&repo.root);
        assert!(unfinished.repointed.is_empty());
    }

    #[test]
    fn an_interrupted_render_does_not_excuse_a_sparse_checkout_or_an_untracked_orphan() {
        let repo = git_repo(&[("r", "1\n"), ("gone", "g\n")]);
        put(&repo.root, "r", "2\n");
        put(&repo.root, "new", "n\n");
        git(&repo.root, &["config", "core.sparseCheckout", "true"]);
        let unfinished = Unfinished {
            rendered: ["r"].into(),
            ..Unfinished::default()
        };
        assert_eq!(
            render_delete_guard(&repo.root, &["gone", "new"], unfinished),
            [
                "a sparse or partial checkout is treated as not clean, so nothing is deleted",
                "new: not tracked by git, so it is never deleted"
            ]
        );
    }

    #[test]
    fn the_render_guards_refuse_without_git() {
        let bare = tempfile::tempdir().unwrap();
        assert!(!render_delete_guard(bare.path(), &["a"], Unfinished::default()).is_empty());
        assert!(!render_move_guard(bare.path(), &["a"]).is_empty());
    }
}
