//! `options.localFiles` (ADR-0100) through the real binary, with a fake `pkl` on the PATH that answers with a contract listing one local
//! file. The rules of the comparison are the tests of `scaffold_core::local_files`.

use std::path::Path;
use std::process::Command;

mod common;
use common::program;

const FAKE_PKL: &str = r#"#!/bin/sh
cat <<'JSON'
{"schemaVersion":4,"files":[{"path":"a.txt","class":"owned","mode":"0644","content":"a"}],"pins":[],"escapeHatch":{"uses":0,"constructs":0},"localFiles":[{"path":".github/scripts/own.sh","reason":"only this repository needs it"}]}
JSON
"#;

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

/// Runs `check` in a repository that tracks `own`, and returns its exit code and what it wrote to stderr.
fn check(own: &[&str]) -> (Option<i32>, String) {
    let bin = tempfile::tempdir().unwrap();
    program(&bin.path().join("pkl"), FAKE_PKL);
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::create_dir_all(root.join(".scaffold")).unwrap();
    std::fs::create_dir_all(root.join(".github/scripts")).unwrap();
    std::fs::write(root.join(".scaffold/config.pkl"), "amends \"x\"\n").unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();
    for path in own {
        std::fs::write(root.join(path), "x").unwrap();
    }
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    let path = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
        .arg("check")
        .current_dir(root)
        .env("PATH", path)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn check_passes_when_every_local_file_has_a_reason() {
    let (code, err) = check(&[".github/scripts/own.sh"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(!err.contains("localFiles"), "{err}");
}

#[test]
fn check_exits_4_on_a_local_file_without_a_reason() {
    let (code, err) = check(&[".github/scripts/own.sh", ".github/scripts/new.sh"]);
    assert_eq!(code, Some(4), "{err}");
    assert!(
        err.contains("error: .github/scripts/new.sh is not rendered by the scaffold"),
        "{err}"
    );
}
