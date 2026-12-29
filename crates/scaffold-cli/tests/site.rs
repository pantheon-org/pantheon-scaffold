//! `site prepare` through the command line: which repository the site is for. What it writes is tested in `scaffold_core::site`, and what
//! a person sees in `features/site-prepare.feature`.

use std::fs;
use std::path::Path;
use std::process::Command;

use scaffold_cli::{Env, run_with_env};

fn git(root: &Path, args: &[&str]) {
    let mut command = Command::new("git");
    command.arg("-C").arg(root).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    assert!(command.output().unwrap().status.success(), "git {args:?}");
}

/// A repository with one page, whose `origin` is `remote`.
fn repository(remote: &str) -> tempfile::TempDir {
    let repo = tempfile::tempdir().unwrap();
    git(repo.path(), &["init", "-q"]);
    git(repo.path(), &["remote", "add", "origin", remote]);
    fs::create_dir(repo.path().join("site")).unwrap();
    for (path, text) in [
        ("README.md", "# Home\n"),
        ("site/site.json", "{}"),
        ("site/.gitignore", "prepared/\nsrc/content/docs/\n"),
    ] {
        fs::write(repo.path().join(path), text).unwrap();
    }
    repo
}

/// The exit code, standard output and standard error of `site prepare` in a workflow for `named`.
fn prepare(args: &[&str], cwd: &Path, named: Option<&str>) -> (i32, String, String) {
    let env = Env {
        github_repository: named.map(str::to_owned),
        ..Env::default()
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let words = [&["site", "prepare"], args].concat();
    let code = run_with_env(&words, cwd, &env, &mut out, &mut err);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (code, text(out), text(err))
}

#[test]
fn the_workflow_names_the_repository_and_the_remote_does_otherwise() {
    let repo = repository("git@github.com:someone/something.git");
    for (named, address) in [
        (Some("other/fork"), "https://other.github.io/fork/"),
        (Some(""), "https://someone.github.io/something/"),
        (None, "https://someone.github.io/something/"),
    ] {
        let (code, out, err) = prepare(&[], repo.path(), named);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.ends_with(&format!(" for {address}\n")), "{out}");
    }
}

#[test]
fn the_root_is_read_from_the_working_directory() {
    let repo = repository("https://github.com/someone/something");
    let (parent, name) = (
        repo.path().parent().unwrap(),
        repo.path().file_name().unwrap(),
    );
    let (code, _, err) = prepare(&["--root", name.to_str().unwrap()], parent, None);
    assert_eq!((code, err.as_str()), (0, ""));
}

#[test]
fn a_repository_that_is_not_on_github_is_told_what_to_set() {
    let repo = repository("https://git.example.org/someone/something");
    let (code, out, err) = prepare(&[], repo.path(), None);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("GITHUB_REPOSITORY"), "{err}");
}
