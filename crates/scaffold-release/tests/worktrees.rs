//! The worktrees command, run against real git repositories: an origin, a checkout and linked worktrees in the states
//! the command has to tell apart. What is checked is what the command lists, what it refuses and what is still on disk
//! afterwards, not its internals.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

/// What cargo writes into the `CACHEDIR.TAG` of a target directory.
const CARGO_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n";

/// Runs git in `cwd` and returns its output, failing the test when git does.
fn git(cwd: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// An origin and a checkout of it. `target/` is ignored, as in the repository, so build output never counts as untracked.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        let origin = base.join("origin.git");
        let root = base.join("checkout");
        std::fs::create_dir_all(&origin).unwrap();
        git(&origin, &["init", "--bare", "--initial-branch=main"]);
        git(
            &base,
            &["clone", origin.to_str().unwrap(), root.to_str().unwrap()],
        );
        git(&root, &["checkout", "-B", "main"]);
        std::fs::write(root.join(".gitignore"), "target/\n.opencode/\n").unwrap();
        std::fs::write(root.join("README.md"), "start\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-m", "start"]);
        git(&root, &["push", "-u", "origin", "main"]);
        Self { _dir: dir, root }
    }

    fn worktrees(&self) -> PathBuf {
        self.root.join(".opencode/worktrees")
    }

    /// A linked worktree on a new branch cut from origin/main, with `bytes` of build output under `target/`.
    fn add(&self, name: &str, bytes: usize) -> PathBuf {
        let path = self.worktrees().join(name);
        git(
            &self.root,
            &[
                "worktree",
                "add",
                "-b",
                name,
                path.to_str().unwrap(),
                "origin/main",
            ],
        );
        std::fs::create_dir_all(path.join("target")).unwrap();
        std::fs::write(path.join("target/out.bin"), vec![0u8; bytes]).unwrap();
        path
    }

    /// Commits a new file in a worktree and returns the commit.
    fn commit(&self, worktree: &Path, file: &str) -> String {
        std::fs::write(worktree.join(file), format!("{file}\n")).unwrap();
        git(worktree, &["add", file]);
        git(worktree, &["commit", "-m", file]);
        git(worktree, &["rev-parse", "HEAD"])
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    fn run_with(&self, args: &[&str], env: &[(&str, &Path)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_scaffold-release"));
        command
            .arg("worktrees")
            .args(args)
            .current_dir(&self.root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("SCAFFOLD_GH", "/nonexistent/gh");
        for (key, value) in env {
            command.env(key, value);
        }
        let output = command.output().unwrap();
        Output {
            code: output.status.code(),
            out: String::from_utf8(output.stdout).unwrap(),
            err: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

struct Output {
    code: Option<i32>,
    out: String,
    err: String,
}

impl Output {
    /// The listing row that starts with `name`.
    fn row(&self, name: &str) -> &str {
        self.out
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("no row for {name} in:\n{}", self.out))
    }
}

#[test]
fn the_list_shows_each_state_with_sizes_and_totals() {
    let fx = Fixture::new();
    fx.add("clean", 1000);
    let dirty = fx.add("dirty", 0);
    std::fs::write(dirty.join("README.md"), "changed\n").unwrap();
    std::fs::write(dirty.join("new.txt"), "new\n").unwrap();
    let ahead = fx.add("ahead", 0);
    fx.commit(&ahead, "ahead.txt");
    let pushed = fx.add("pushed", 0);
    fx.commit(&pushed, "pushed.txt");
    git(&pushed, &["push", "origin", "pushed"]);

    let result = fx.run(&["list"]);

    assert_eq!((result.code, result.err.as_str()), (Some(0), ""));
    let clean = result.row("clean");
    assert!(
        clean.contains("merged") && clean.contains("1000 B"),
        "{clean}"
    );
    let dirty = result.row("dirty");
    assert!(
        dirty.contains(" 1 ") && dirty.contains("merged"),
        "one modified, one untracked: {dirty}"
    );
    assert!(
        result.row("ahead").contains("local-only"),
        "{result:?}",
        result = result.out
    );
    assert!(result.row("pushed").contains("pushed"));
    assert!(
        result.out.contains("4 worktrees, 1000 B of build output"),
        "{}",
        result.out
    );
    assert!(
        !result.out.contains("git worktree prune"),
        "nothing is missing, so there is no hint: {}",
        result.out
    );
}

#[test]
fn a_dry_run_is_the_default_and_removes_nothing() {
    let fx = Fixture::new();
    let clean = fx.add("clean", 500);

    let result = fx.run(&["prune"]);

    assert_eq!((result.code, result.err.as_str()), (Some(0), ""));
    assert!(
        result.out.contains("would remove clean (500 B)"),
        "{}",
        result.out
    );
    assert!(result.out.contains("would free 500 B"), "{}", result.out);
    assert!(clean.exists(), "a dry run removed the worktree");
}

#[test]
fn apply_removes_a_merged_worktree_together_with_its_target() {
    let fx = Fixture::new();
    let clean = fx.add("clean", 500);
    let keeper = fx.add("keeper", 0);
    fx.commit(&keeper, "keeper.txt");

    let result = fx.run(&["prune", "--apply"]);

    assert_eq!((result.code, result.err.as_str()), (Some(0), ""));
    assert!(
        result.out.contains("removed clean (500 B)"),
        "{}",
        result.out
    );
    assert!(result.out.contains("freed 500 B"), "{}", result.out);
    assert!(!clean.exists(), "the worktree and its target are gone");
    assert!(keeper.exists(), "local-only work must stay");
    assert!(
        !git(&fx.root, &["worktree", "list"]).contains("clean"),
        "git still lists the worktree"
    );
}

#[test]
fn uncommitted_and_untracked_files_stop_a_removal_until_forced() {
    let fx = Fixture::new();
    let modified = fx.add("modified", 0);
    std::fs::write(modified.join("README.md"), "changed\n").unwrap();
    let untracked = fx.add("untracked", 0);
    std::fs::write(untracked.join("scratch.txt"), "x\n").unwrap();

    let refused = fx.run(&["prune", "--apply"]);

    assert_eq!(refused.code, Some(0));
    assert!(
        refused.out.contains("keep modified: 1 modified file"),
        "{}",
        refused.out
    );
    assert!(
        refused.out.contains("keep untracked: 1 untracked file"),
        "{}",
        refused.out
    );
    assert!(modified.exists() && untracked.exists());

    let forced = fx.run(&["prune", "--apply", "--force"]);

    assert_eq!(forced.code, Some(0), "{}", forced.err);
    assert!(!modified.exists() && !untracked.exists());
}

#[test]
fn commits_on_no_remote_stop_a_removal_until_forced() {
    let fx = Fixture::new();
    let ahead = fx.add("ahead", 0);
    fx.commit(&ahead, "one.txt");
    fx.commit(&ahead, "two.txt");

    let refused = fx.run(&["prune", "--apply"]);

    assert!(
        refused.out.contains("keep ahead: 2 commits on no remote"),
        "{}",
        refused.out
    );
    assert!(ahead.exists());

    let forced = fx.run(&["prune", "--apply", "--force"]);

    assert_eq!(forced.code, Some(0), "{}", forced.err);
    assert!(!ahead.exists());
}

#[test]
fn a_pushed_branch_still_in_review_is_kept_without_force() {
    let fx = Fixture::new();
    let pushed = fx.add("pushed", 0);
    fx.commit(&pushed, "pushed.txt");
    git(&pushed, &["push", "origin", "pushed"]);

    let result = fx.run(&["prune", "--apply"]);

    assert!(
        result.out.contains("keep pushed: pushed but not merged"),
        "{}",
        result.out
    );
    assert!(pushed.exists());
}

#[test]
fn a_squash_merged_branch_counts_as_merged_through_its_patch_on_main() {
    let fx = Fixture::new();
    let branch = fx.add("squashed", 0);
    let commit = fx.commit(&branch, "feature.txt");
    // The squash merge lands the same change on main as a different commit: main moved on first, so the hash differs.
    std::fs::write(fx.root.join("moved.txt"), "moved\n").unwrap();
    git(&fx.root, &["add", "moved.txt"]);
    git(&fx.root, &["commit", "-m", "main moved on"]);
    git(&fx.root, &["cherry-pick", &commit]);
    git(&fx.root, &["push", "origin", "main"]);

    let list = fx.run(&["list"]);
    assert!(list.row("squashed").contains("applied"), "{}", list.out);

    let result = fx.run(&["prune", "--apply"]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(!branch.exists(), "{}", result.out);
}

#[test]
fn a_merged_pull_request_with_the_same_head_counts_as_merged() {
    let fx = Fixture::new();
    let branch = fx.add("by-pr", 0);
    let head = fx.commit(&branch, "work.txt");
    let other = fx.add("moved-on", 0);
    fx.commit(&other, "other.txt");
    let bin = tempfile::tempdir().unwrap();
    let gh = bin.path().join("gh");
    // Answers for by-pr with its head, and for any other branch with a head it never had.
    std::fs::write(
        &gh,
        format!(
            "#!/bin/sh\ncase \"$*\" in\n  *by-pr*) printf '{head}\\n' ;;\n  *) printf '0000000000000000000000000000000000000000\\n' ;;\nesac\n"
        ),
    )
    .unwrap();
    common::settle(&gh);

    let result = fx.run_with(&["prune", "--apply"], &[("SCAFFOLD_GH", &gh)]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(!branch.exists(), "{}", result.out);
    assert!(
        other.exists(),
        "a pull request for another head proves nothing"
    );
    assert!(
        result.out.contains("keep moved-on: 1 commit on no remote"),
        "{}",
        result.out
    );
}

#[test]
fn a_directory_with_its_own_git_directory_is_never_touched() {
    let fx = Fixture::new();
    let clone = fx.worktrees().join("independent");
    std::fs::create_dir_all(&clone).unwrap();
    git(&clone, &["init", "--initial-branch=main"]);
    std::fs::create_dir_all(clone.join("target")).unwrap();
    std::fs::write(
        clone.join("target/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();

    let result = fx.run(&["prune", "--apply", "--force", "--sweep-targets"]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(
        result.out.contains("left alone ") && result.out.contains("independent clone"),
        "{}",
        result.out
    );
    assert!(clone.join(".git").is_dir() && clone.join("target/CACHEDIR.TAG").exists());
}

#[test]
fn a_worktree_that_belongs_to_another_repository_is_never_removed() {
    let fx = Fixture::new();
    let other = Fixture::new();
    let foreign = other.add("foreign", 0);
    // A worktree of another repository, moved to where this one keeps its own, is not registered here.
    let moved = fx.worktrees().join("foreign");
    std::fs::create_dir_all(fx.worktrees()).unwrap();
    std::fs::rename(&foreign, &moved).unwrap();

    let result = fx.run(&["prune", "--apply", "--force", "--sweep-targets"]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(moved.join(".git").exists(), "{}", result.out);
}

#[test]
fn unclaimed_build_output_is_reported_and_swept_only_when_asked() {
    let fx = Fixture::new();
    let stray = fx.worktrees().join("gone-worktree");
    std::fs::create_dir_all(stray.join("target/debug")).unwrap();
    std::fs::write(stray.join("target/CACHEDIR.TAG"), CARGO_TAG).unwrap();
    std::fs::write(stray.join("target/debug/out.bin"), vec![0u8; 300]).unwrap();
    // Not cargo output, so it is not provably a target directory.
    let odd = fx.worktrees().join("odd");
    std::fs::create_dir_all(odd.join("target")).unwrap();
    std::fs::write(odd.join("target/data"), "keep\n").unwrap();

    let listed = fx.run(&["list"]);
    assert!(listed.out.contains("unclaimed target"), "{}", listed.out);
    assert!(listed.out.contains("gone-worktree"), "{}", listed.out);

    let swept_bytes = 300 + CARGO_TAG.len();
    let dry = fx.run(&["prune", "--sweep-targets"]);
    assert!(dry.out.contains("would sweep"), "{}", dry.out);
    assert!(
        dry.out.contains(&format!("would free {swept_bytes} B")),
        "{}",
        dry.out
    );
    assert!(stray.join("target").exists());

    let applied = fx.run(&["prune", "--apply", "--sweep-targets"]);

    assert_eq!(applied.code, Some(0), "{}", applied.err);
    assert!(applied.out.contains("swept"), "{}", applied.out);
    assert!(
        applied.out.contains(&format!("freed {swept_bytes} B")),
        "{}",
        applied.out
    );
    assert!(
        !stray.exists(),
        "the emptied directory goes with its target"
    );
    assert!(odd.join("target/data").exists(), "{}", applied.out);
    assert!(
        applied.out.contains("keep") && applied.out.contains("not a cargo target"),
        "{}",
        applied.out
    );
}

#[test]
fn unclaimed_build_output_is_left_alone_without_the_sweep_flag() {
    let fx = Fixture::new();
    let stray = fx.worktrees().join("gone-worktree");
    std::fs::create_dir_all(stray.join("target")).unwrap();
    std::fs::write(
        stray.join("target/CACHEDIR.TAG"),
        "Signature: 8a477f597d28d172789f06886806bc55\n",
    )
    .unwrap();

    let result = fx.run(&["prune", "--apply"]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(stray.join("target/CACHEDIR.TAG").exists());
}

#[test]
fn files_owned_by_another_user_stop_a_removal_even_when_forced() {
    let fx = Fixture::new();
    let clean = fx.add("clean", 10);
    let theirs = clean.join("target/out.bin");
    let me = std::fs::metadata(&clean).unwrap();
    use std::os::unix::fs::MetadataExt;
    if std::os::unix::fs::chown(&theirs, Some(me.uid() + 4242), None).is_err() {
        return; // only root may give a file away, and the test needs that
    }

    let result = fx.run(&["prune", "--apply", "--force"]);

    assert_eq!(result.code, Some(0), "{}", result.err);
    assert!(
        result.out.contains("keep clean: owned by another user"),
        "{}",
        result.out
    );
    assert!(clean.exists());
}

#[test]
fn the_checkout_the_command_runs_in_is_never_removed() {
    let fx = Fixture::new();
    let clean = fx.add("clean", 0);

    let mut command = Command::new(env!("CARGO_BIN_EXE_scaffold-release"));
    let output = command
        .args(["worktrees", "prune", "--apply", "--force"])
        .current_dir(&clean)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("SCAFFOLD_GH", "/nonexistent/gh")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    let out = String::from_utf8(output.stdout).unwrap();
    assert!(
        out.contains("keep clean: this is the current checkout"),
        "{out}"
    );
    assert!(clean.exists());
}

#[test]
fn a_git_failure_is_reported_and_the_worktree_is_left_in_place() {
    let fx = Fixture::new();
    let first = fx.add("first", 0);
    let second = fx.add("second", 0);
    let bin = tempfile::tempdir().unwrap();
    let wrapper = bin.path().join("git");
    std::fs::write(
        &wrapper,
        "#!/bin/sh\nif [ \"$1\" = worktree ] && [ \"$2\" = remove ]; then echo 'fatal: cannot remove it' >&2; exit 1; fi\nexec git \"$@\"\n",
    )
    .unwrap();
    common::settle(&wrapper);
    // The wrapper finds the real git by name, so it must not find itself first.
    let path = format!(
        "{}:{}",
        "/usr/bin",
        std::env::var("PATH").unwrap_or_default()
    );

    let mut command = Command::new(env!("CARGO_BIN_EXE_scaffold-release"));
    let output = command
        .args(["worktrees", "prune", "--apply"])
        .current_dir(&fx.root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("SCAFFOLD_GH", "/nonexistent/gh")
        .env("SCAFFOLD_GIT", &wrapper)
        .env("PATH", path)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(
        err.contains("first: git worktree remove failed: fatal: cannot remove it"),
        "{err}"
    );
    assert!(err.contains("second: git worktree remove failed"), "{err}");
    assert!(first.exists() && second.exists());
    assert!(
        git(&fx.root, &["worktree", "list"]).contains("first"),
        "the worktree must stay registered"
    );
}

#[test]
fn a_missing_base_ref_is_a_clear_error() {
    let fx = Fixture::new();
    fx.add("clean", 0);

    let result = fx.run(&["list", "--base", "origin/nope"]);

    assert_eq!(result.code, Some(1));
    assert!(result.err.contains("origin/nope"), "{}", result.err);
}

#[test]
fn a_registered_worktree_whose_directory_is_gone_is_reported_not_analysed() {
    let fx = Fixture::new();
    let gone = fx.add("gone", 0);
    std::fs::remove_dir_all(&gone).unwrap();

    let result = fx.run(&["list"]);

    assert_eq!((result.code, result.err.as_str()), (Some(0), ""));
    assert!(result.row("gone").contains("missing"), "{}", result.out);
    assert!(result.out.contains("git worktree prune"), "{}", result.out);
}
