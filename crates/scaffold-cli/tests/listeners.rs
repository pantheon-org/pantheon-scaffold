//! A renamed workflow (ADR-0084) through the real binary, with a fake `pkl` on the PATH whose contract lists one former name.
//! What counts as a stale listener is tested in `scaffold_core::renamed_workflows`.

use scaffold_core::paths::WORKFLOWS_DIR;
use scaffold_core::workflow_path;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const FAKE_PKL: &str = r#"#!/bin/sh
cat <<'JSON'
{"schemaVersion":4,"files":[],"pins":[],"escapeHatch":{"uses":0,"constructs":0},"renamedWorkflows":[{"from":"Rust CI","to":"CI: Rust"}]}
JSON
"#;

const LISTENER: &str = "name: Mine\non:\n  workflow_run:\n    workflows: [\"Rust CI\"]\n";

/// A consumer whose own workflow still waits for `Rust CI`.
fn setup() -> (tempfile::TempDir, tempfile::TempDir) {
    let bin = tempfile::tempdir().unwrap();
    let pkl = bin.path().join("pkl");
    std::fs::write(&pkl, FAKE_PKL).unwrap();
    std::fs::set_permissions(&pkl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo.path().join(".scaffold")).unwrap();
    std::fs::create_dir_all(repo.path().join(WORKFLOWS_DIR)).unwrap();
    std::fs::write(
        repo.path().join(".scaffold/config.pkl"),
        "amends \"x\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    std::fs::write(repo.path().join(workflow_path!("mine.yml")), LISTENER).unwrap();
    (bin, repo)
}

fn run(bin: &Path, repo: &Path, args: &[&str]) -> (i32, String) {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(env!("CARGO_BIN_EXE_pantheon-scaffold"))
        .args(args)
        .current_dir(repo)
        .env("PATH", path)
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn check_fails_with_exit_4_naming_the_listener_and_the_new_name() {
    let (bin, repo) = setup();
    let (code, err) = run(bin.path(), repo.path(), &["check"]);
    assert_eq!(code, 4, "{err}");
    assert!(err.contains("check: 1 workflow listener(s)"), "{err}");
    assert!(
        err.contains("mine.yml") && err.contains("CI: Rust"),
        "{err}"
    );
}

#[test]
fn render_warns_and_strict_render_refuses() {
    let (bin, repo) = setup();
    let (code, err) = run(bin.path(), repo.path(), &["render", "--dry-run"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("mine.yml"), "{err}");
    let (code, err) = run(
        bin.path(),
        repo.path(),
        &["render", "--dry-run", "--strict"],
    );
    assert_eq!(code, 3, "{err}");
}

#[test]
fn check_passes_once_the_listener_names_the_new_workflow() {
    let (bin, repo) = setup();
    let listener = LISTENER.replace("Rust CI", "CI: Rust");
    std::fs::write(repo.path().join(workflow_path!("mine.yml")), listener).unwrap();
    let (code, err) = run(bin.path(), repo.path(), &["check"]);
    assert!(!err.contains("listener"), "{code} {err}");
}
