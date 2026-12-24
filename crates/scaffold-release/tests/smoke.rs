//! The smoke suite against the real runner. The runner is built once, by the cargo that runs these tests, and the suite is run through
//! the built `scaffold-release` binary, so what is tested is what the workflows run. It needs `pkl` and `git` on the PATH, as the
//! tests of `scaffold-core` do.

mod common;

use common::settle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The cargo that runs these tests. Under `mitts nextest run` that is Mitts, whose JSON messages name no executable for a unit it
/// restored, so the cargo on the PATH builds instead, as it does under `mitts test`.
fn cargo() -> &'static str {
    let running = env!("CARGO");
    if Path::new(running)
        .file_stem()
        .is_some_and(|name| name == "mitts")
    {
        "cargo"
    } else {
        running
    }
}

/// The runner binary: built on first use, in the target folder these tests run from. Its path is the one cargo reports for
/// the artifact, because where cargo puts a test binary and a built binary depends on its version (cargo 1.100 moved test
/// binaries out of `<target>/debug/deps`).
fn runner() -> &'static Path {
    static RUNNER: OnceLock<PathBuf> = OnceLock::new();
    RUNNER.get_or_init(|| {
        let output = Command::new(cargo())
            .args([
                "build",
                "-p",
                "scaffold-cli",
                "--locked",
                "--message-format=json-render-diagnostics",
            ])
            .current_dir(workspace())
            .stderr(Stdio::inherit())
            .output()
            .unwrap();
        assert!(output.status.success(), "the runner builds");
        let binary = executable(
            &String::from_utf8_lossy(&output.stdout),
            "pantheon-scaffold",
        )
        .expect("cargo reports the runner's executable");
        assert!(binary.exists(), "{} exists", binary.display());
        binary
    })
}

/// The executable cargo reports for the target `name` in its JSON `messages`, one message per line.
fn executable(messages: &str, name: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| {
            message["reason"] == "compiler-artifact" && message["target"]["name"] == name
        })
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
}

struct Outcome {
    code: Option<i32>,
    out: String,
    err: String,
}

fn smoke(binary: &Path, extra: &[&str]) -> Outcome {
    let output = Command::new(env!("CARGO_BIN_EXE_scaffold-release"))
        .arg("smoke")
        .arg(binary)
        .args(extra)
        .arg("--repo")
        .arg(workspace())
        .output()
        .unwrap();
    Outcome {
        code: output.status.code(),
        out: String::from_utf8_lossy(&output.stdout).into_owned(),
        err: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn names(out: &str, verdict: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| l.strip_prefix(&format!("{verdict}  ")))
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_check_passes_on_the_runner_and_the_report_names_the_binary_and_the_filesystem() {
    let result = smoke(runner(), &["--version", "0.0.0"]);
    assert_eq!(
        (result.code, result.err.as_str()),
        (Some(0), ""),
        "{}",
        result.out
    );
    let passed = names(&result.out, "PASS");
    assert_eq!(passed.len(), 16, "{}", result.out);
    assert_eq!(
        passed[0],
        "--version prints the version the binary was built for"
    );
    assert_eq!(
        passed[15],
        "a dirty tracked tree refuses the deletion (exit 3) and keeps the file"
    );
    assert!(names(&result.out, "FAIL").is_empty());
    let mut lines = result.out.lines();
    assert_eq!(
        lines.next(),
        Some(format!("binary {}", runner().display()).as_str())
    );
    let filesystem = lines.next().unwrap();
    assert!(
        filesystem.starts_with("filesystem: case-") && filesystem.contains(", platform "),
        "{filesystem}"
    );
    assert!(result.out.ends_with("\nall passed\n"), "{}", result.out);
}

#[test]
fn a_binary_built_for_another_version_fails_the_first_check_and_only_that_one() {
    let result = smoke(runner(), &["--version", "9.9.9"]);
    assert_eq!(result.code, Some(1));
    assert_eq!(
        names(&result.out, "FAIL"),
        ["--version prints the version the binary was built for"]
    );
    assert_eq!(names(&result.out, "PASS").len(), 15);
    assert!(result.out.contains("FAIL  --version prints the version the binary was built for\n      exit 0\n      stdout: 0.0.0\n      stderr: \n"), "{}", result.out);
    assert!(result.out.ends_with("\n1 failing\n"), "{}", result.out);
}

#[test]
fn a_binary_that_finds_no_drift_and_cannot_detach_fails_those_two_checks() {
    let dir = tempfile::tempdir().unwrap();
    let wrapper = dir.path().join("broken");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  check) \"{r}\" \"$@\"; exit 0 ;;\n  detach) echo 'detach is broken' >&2; exit 1 ;;\n  *) exec \"{r}\" \"$@\" ;;\nesac\n",
            r = runner().display()
        ),
    )
    .unwrap();
    settle(&wrapper);
    let result = smoke(&wrapper, &["--version", "0.0.0"]);
    assert_eq!(result.code, Some(1));
    assert_eq!(
        names(&result.out, "FAIL"),
        [
            "check reports a hand edit as drift (exit 4)",
            "detach removes the manifest and leaves the files"
        ]
    );
    assert_eq!(names(&result.out, "PASS").len(), 14);
    assert!(
        result.out.contains("      stderr: detach is broken\n"),
        "{}",
        result.out
    );
    assert!(result.out.ends_with("\n2 failing\n"), "{}", result.out);
}

#[test]
fn a_binary_that_cannot_be_run_is_an_error_and_no_binary_is_a_usage_error() {
    let result = smoke(Path::new("/no/such/runner"), &[]);
    assert_eq!(result.code, Some(1));
    assert!(result.err.contains("/no/such/runner"), "{}", result.err);
    let usage = Command::new(env!("CARGO_BIN_EXE_scaffold-release"))
        .arg("smoke")
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
    let err = String::from_utf8_lossy(&usage.stderr);
    assert!(
        err.contains("BINARY") && err.contains("scaffold-release smoke"),
        "{err}"
    );
}

#[test]
fn a_scenario_whose_setup_fails_is_one_failed_check_named_after_it_and_the_others_still_run() {
    let output = Command::new(env!("CARGO_BIN_EXE_scaffold-release"))
        .args(["smoke"])
        .arg(runner())
        .args(["--version", "0.0.0", "--repo", "/no/such/checkout"])
        .output()
        .unwrap();
    let out = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{out}");
    let failed = names(&out, "FAIL");
    assert!(
        failed.contains(&"orphan deletion in a clean git repository".to_owned()),
        "{out}"
    );
    assert!(
        failed.contains(&"a dirty tracked tree refuses the deletion".to_owned()),
        "{out}"
    );
    assert!(
        out.contains("      setup render of smoke-orphan-a failed: exit "),
        "{out}"
    );
    assert!(
        names(&out, "PASS")
            .contains(&"--version prints the version the binary was built for".to_owned()),
        "the checks that need no fixture still pass: {out}"
    );
}

#[test]
fn the_runner_is_found_where_cargo_reports_it_in_either_target_layout() {
    let messages = [
        r#"{"reason":"compiler-artifact","target":{"name":"scaffold_core"},"executable":null}"#,
        r#"{"reason":"compiler-artifact","target":{"name":"pantheon-scaffold"},"executable":"/t/debug/pantheon-scaffold"}"#,
        r#"{"reason":"build-finished","success":true}"#,
    ]
    .join("\n");
    assert_eq!(
        executable(&messages, "pantheon-scaffold"),
        Some(PathBuf::from("/t/debug/pantheon-scaffold"))
    );
    let newer = messages.replace(
        "/t/debug/pantheon-scaffold",
        "/t/debug/build/scaffold-cli/0123/pantheon-scaffold",
    );
    assert_eq!(
        executable(&newer, "pantheon-scaffold"),
        Some(PathBuf::from(
            "/t/debug/build/scaffold-cli/0123/pantheon-scaffold"
        ))
    );
    assert_eq!(executable("not json\n", "pantheon-scaffold"), None);
    assert_eq!(
        executable(&messages, "scaffold_core"),
        None,
        "a library has no executable"
    );
}
