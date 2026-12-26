//! A render that fails part-way, then the next one (ADR-0082), through the real binary with a fake `pkl` on the PATH that prints
//! `contract.json`. Every point a render can stop at is a test of `scaffold_core::apply`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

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

fn git(root: &Path, args: &[&str]) -> String {
    let out = command("git", root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn commit_all(root: &Path) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "snapshot"]);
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

/// Writes the contract the fake `pkl` answers with: owned files, and moves from an old path to a new one.
fn contract(bin: &Path, files: &[(&str, &str)], moves: &[(&str, &str)]) {
    let files: Vec<_> = files
        .iter()
        .map(|(path, content)| {
            serde_json::json!({"path": path, "class": "owned", "mode": "0644", "content": content})
        })
        .collect();
    let moves: Vec<_> = moves
        .iter()
        .map(|(from, to)| serde_json::json!({"from": from, "to": to, "since": "0.11.0", "reason": "r"}))
        .collect();
    let doc = serde_json::json!({
        "schemaVersion": 4, "files": files, "moves": moves, "pins": [],
        "escapeHatch": {"uses": 0, "constructs": 0}
    });
    std::fs::write(bin.join("contract.json"), doc.to_string()).unwrap();
}

#[test]
fn a_render_that_failed_after_a_move_and_a_write_is_finished_by_the_next_without_force() {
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
    std::fs::write(root.join(".gitignore"), ".pkl-gen/\n").unwrap();
    git(root, &["init", "-q"]);
    git(root, &["config", "user.name", "test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    let old = [
        ("a.txt", "a1\n"),
        ("deny.toml", "d1\n"),
        ("gone.txt", "g\n"),
    ];
    contract(bin.path(), &old, &[]);
    assert_eq!(run(bin.path(), root, &["render"]).0, 0);
    commit_all(root);

    // `z` is a file, so `z/new.txt` cannot be written: `a.txt` is by then, `.scaffold/deny.toml` is moved but not yet written.
    let new = [
        ("a.txt", "a2\n"),
        ("z/new.txt", "z\n"),
        (".scaffold/deny.toml", "d2\n"),
    ];
    contract(bin.path(), &new, &[("deny.toml", ".scaffold/deny.toml")]);
    std::fs::write(root.join("z"), "in the way\n").unwrap();
    let (code, text) = run(bin.path(), root, &["render"]);
    assert_eq!(code, 1, "{text}");
    assert!(text.contains("z/new.txt: "), "{text}");
    assert_eq!(
        git(root, &["status", "--porcelain"]),
        "R  deny.toml -> .scaffold/deny.toml\n M a.txt\n?? z\n"
    );
    std::fs::remove_file(root.join("z")).unwrap();

    let (code, text) = run(bin.path(), root, &["render", "--dry-run"]);
    assert_eq!(code, 0, "{text}");
    let (code, text) = run(bin.path(), root, &["render"]);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("written 2 file(s), deleted 1"), "{text}");
    let (code, text) = run(bin.path(), root, &["check"]);
    assert_eq!(code, 0, "{text}");
    commit_all(root);
    assert_eq!(
        git(root, &["ls-files"]),
        ".gitignore\n.scaffold/config.pkl\n.scaffold/deny.toml\n.scaffold/manifest.json\na.txt\nz/new.txt\n"
    );
}
