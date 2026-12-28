//! The warnings of a dry run about workflows a recipe merged (#1038), through the real binary with a fake `pkl` on the PATH that
//! prints `contract.json`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

const ZIZMOR: &str = ".github/workflows/scan-zizmor.yml";
const AGNIX: &str = ".github/workflows/scan-agnix.yml";
const MERGED: &str = ".github/workflows/scan-analysis.yml";

fn command(program: &str, root: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(root);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
}

fn git(root: &Path, args: &[&str]) {
    let out = command("git", root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}");
}

/// Runs the binary and returns its exit code with everything it printed.
fn run(bin: &Path, root: &Path, args: &[&str]) -> (i32, String) {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = command(env!("CARGO_BIN_EXE_pantheon-scaffold"), root)
        .args(args)
        .env("PATH", path)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&text).into_owned(),
    )
}

/// Writes the contract the fake `pkl` answers with: owned files that both tools render into.
fn contract(bin: &Path, paths: &[&str]) {
    let files: Vec<_> = paths
        .iter()
        .map(|path| {
            serde_json::json!({"path": path, "class": "owned", "mode": "0644", "content": "x\n", "builtins": ["zizmor", "agnix"]})
        })
        .collect();
    let doc = serde_json::json!({
        "schemaVersion": 4, "files": files, "pins": [], "escapeHatch": {"uses": 0, "constructs": 0}
    });
    std::fs::write(bin.join("contract.json"), doc.to_string()).unwrap();
}

#[test]
fn a_dry_run_warns_about_the_workflow_it_keeps_and_not_the_one_it_deletes() {
    let bin = tempfile::tempdir().unwrap();
    let pkl = bin.path().join("pkl");
    std::fs::write(&pkl, "#!/bin/sh\ncat \"$(dirname \"$0\")/contract.json\"\n").unwrap();
    std::fs::set_permissions(&pkl, std::fs::Permissions::from_mode(0o755)).unwrap();
    let repo = tempfile::tempdir().unwrap();
    let root = repo.path();
    std::fs::create_dir(root.join(".scaffold")).unwrap();
    std::fs::write(
        root.join(".scaffold/config.pkl"),
        "amends \"x\"\nreleaseAutomerge = \"variable\"\n",
    )
    .unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    contract(bin.path(), &[ZIZMOR]);
    assert_eq!(run(bin.path(), root, &["render"]).0, 0);
    // A file the manifest does not record, as a hand-edited one is once it is kept.
    std::fs::write(root.join(AGNIX), "mine\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "snapshot"]);

    contract(bin.path(), &[MERGED]);
    let (code, text) = run(bin.path(), root, &["render", "--dry-run"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(&format!("{AGNIX} is still there")), "{text}");
    assert!(
        !text.contains(&format!("{ZIZMOR} is still there")),
        "{text}"
    );
}
