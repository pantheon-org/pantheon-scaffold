//! The one place that downloads the built release tool and checks its digest (#914): `.github/actions/download-tool`. Its script
//! is run here as the runner runs it, with `bash -eo pipefail`.

use scaffold_package_tests::pkg::read;
use std::path::Path;
use std::process::Command;

const ACTION: &str = ".github/actions/download-tool/action.yml";

/// The `run` block of the action's check step.
fn script() -> String {
    let action = read(ACTION);
    let (_, run) = action.split_once("      run: |\n").expect("a run block");
    run.lines().map(|l| format!("{}\n", l.trim())).collect()
}

fn check(dir: &Path, digests: &str) -> (bool, String) {
    let out = Command::new("bash")
        .args(["-eo", "pipefail", "-c", &script()])
        .env("TOOL_DIR", dir)
        .env("DIGESTS", digests)
        .output()
        .expect("bash runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(unix)]
#[test]
fn a_right_digest_passes_and_makes_each_named_file_executable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("one"), "one").unwrap();
    std::fs::write(dir.path().join("two"), "two").unwrap();
    let digests = format!("{}  one\n{}  two\n", digest(b"one"), digest(b"two"));
    let (ok, out) = check(dir.path(), &digests);
    assert!(ok, "{out}");
    for name in ["one", "two"] {
        let mode = std::fs::metadata(dir.path().join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o111, 0o111, "{name}");
    }
}

#[test]
fn a_wrong_or_missing_digest_fails_the_step() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("one"), "one").unwrap();
    let right = digest(b"one");
    std::fs::write(dir.path().join("two"), "two").unwrap();
    for digests in [
        format!("{}  one\n", digest(b"other")),
        "  one\n".to_owned(),
        String::new(),
        // One right line does not carry a second whose digest a job did not pass.
        format!("{right}  one\n  two\n"),
    ] {
        assert!(!check(dir.path(), &digests).0, "{digests:?}");
    }
}
