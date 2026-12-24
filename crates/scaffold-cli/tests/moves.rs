//! A moved file (ADR-0074) through the real binary, with a fake `pkl` on the PATH that answers with a contract listing one move.
//! The rules of the move itself are the tests of `scaffold_core::path_moves`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const FAKE_PKL: &str = r#"#!/bin/sh
# cat, not echo: dash's echo would turn the JSON's \n into a line break.
cat <<'JSON'
{"schemaVersion":4,"files":[{"path":".scaffold/deny.toml","class":"owned","mode":"0644","content":"a = 1\n"}],"pins":[],"escapeHatch":{"uses":0,"constructs":0},"moves":[{"from":"deny.toml","to":".scaffold/deny.toml","since":"0.11.0","reason":"consumer config lives under .scaffold/"}]}
JSON
"#;

struct Setup {
    bin: tempfile::TempDir,
    repo: tempfile::TempDir,
}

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

/// A committed consumer repository that still has `deny.toml` at its root.
fn setup() -> Setup {
    let bin = tempfile::tempdir().unwrap();
    let pkl = bin.path().join("pkl");
    std::fs::write(&pkl, FAKE_PKL).unwrap();
    std::fs::set_permissions(&pkl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    // releaseAutomerge is answered, so `--strict` has only the move to say something about.
    std::fs::write(
        root.join("scaffold.pkl"),
        "amends \"x\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    std::fs::write(root.join("deny.toml"), "a = 1\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    // The config moves to `.scaffold/` first (ADR-0062), so it is put there already.
    std::fs::create_dir(root.join(".scaffold")).unwrap();
    std::fs::rename(root.join("scaffold.pkl"), root.join(".scaffold/config.pkl")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "initial"]);
    Setup { bin, repo }
}

impl Setup {
    fn run(&self, args: &[&str]) -> (i32, String, String) {
        let path = format!(
            "{}:{}",
            self.bin.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
            .args(args)
            .current_dir(self.repo.path())
            .env("PATH", path)
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn has(&self, path: &str) -> bool {
        self.repo.path().join(path).exists()
    }
}

#[test]
fn check_fails_with_exit_4_and_names_the_path_and_the_fix() {
    let (code, _, err) = setup().run(&["check"]);
    assert_eq!(code, 4, "{err}");
    assert!(
        err.contains("deny.toml is at a path retired in 0.11.0 (now .scaffold/deny.toml)"),
        "{err}"
    );
    assert!(err.contains("pantheon-scaffold render"), "{err}");
}

#[test]
fn a_dry_run_lists_the_move_warns_and_fails_under_strict() {
    let s = setup();
    let (code, out, err) = s.run(&["render", "--dry-run"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(
        out.contains("move      deny.toml -> .scaffold/deny.toml"),
        "{out}"
    );
    assert!(
        err.contains("warning: deny.toml is at a path retired"),
        "{err}"
    );
    let (code, _, err) = s.run(&["render", "--dry-run", "--strict"]);
    assert_eq!(code, 3, "{err}");
    assert!(s.has("deny.toml"));
}

#[test]
fn render_moves_the_file_and_check_then_passes() {
    let s = setup();
    let (code, out, err) = s.run(&["render", "--strict"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!err.contains("retired"), "{err}");
    assert!(!s.has("deny.toml") && s.has(".scaffold/deny.toml"));
    let (code, out, err) = s.run(&["check"]);
    assert_eq!(code, 0, "{out}{err}");
}

#[test]
fn a_downgrade_with_force_moves_the_file_back_first() {
    let s = setup();
    assert_eq!(s.run(&["render"]).0, 0);
    git(s.repo.path(), &["add", "-A"]);
    git(s.repo.path(), &["commit", "-q", "-m", "moved"]);
    // The upgrade itself then fails, as this config has no pins to move: what matters is what happened before it.
    let (_, out, err) = s.run(&["upgrade", "0.10.0", "--force"]);
    assert!(
        out.contains("changed  move .scaffold/deny.toml -> deny.toml"),
        "{out}{err}"
    );
    assert!(s.has("deny.toml") && !s.has(".scaffold/deny.toml"));
}

#[test]
fn the_packages_own_repository_moves_nothing() {
    let s = setup();
    let root = s.repo.path();
    std::fs::create_dir(root.join("pkl")).unwrap();
    std::fs::write(root.join("pkl/PklProject"), "").unwrap();
    std::fs::write(root.join("pkl/Config.pkl"), "").unwrap();
    std::fs::remove_file(root.join(".scaffold/config.pkl")).unwrap();
    std::fs::write(
        root.join("scaffold.pkl"),
        "amends \"pkl/Config.pkl\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "package repository"]);
    let (code, out, err) = s.run(&["render"]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!out.contains("move "), "{out}");
    assert!(s.has("deny.toml") && s.has(".scaffold/deny.toml"));
    assert_eq!(s.run(&["check"]).0, 0);
}
