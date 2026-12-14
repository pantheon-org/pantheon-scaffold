//! The backlog command, run the way the binary runs it: a checkout, a saved `gh issue list` payload, and the writers.
//! The payload is a file rather than a live tracker so the tests say the same thing on a machine with no `gh` and no network.

use std::path::{Path, PathBuf};

fn issue(number: u64, labels: &[&str]) -> String {
    let labels: Vec<String> = labels
        .iter()
        .map(|name| format!(r#"{{"name":"{name}"}}"#))
        .collect();
    format!(
        r#"{{"number":{number},"title":"issue {number}","url":"https://example.com/{number}","createdAt":"2026-12-14T01:00:00Z","labels":[{}]}}"#,
        labels.join(",")
    )
}

/// A checkout with `docs/` and the given issues saved as the payload `--issues` reads.
fn project(issues: &[String]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    let payload = dir.path().join("issues.json");
    std::fs::write(&payload, format!("[{}]", issues.join(","))).unwrap();
    (dir, payload)
}

fn run(root: &Path, args: &[&str]) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = scaffold_release::run(&args, root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn render_prints_the_page_and_writes_nothing() {
    let (dir, payload) = project(&[issue(1, &["priority: now", "effort: small"])]);
    let issues = payload.display().to_string();

    let (code, out, err) = run(dir.path(), &["backlog", "render", "--issues", &issues]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.starts_with("# Backlog\n"), "{out}");
    assert!(out.contains("## priority: now (1)"), "{out}");
    assert!(
        out.contains("| [#1](https://example.com/1) | effort: small |"),
        "{out}"
    );
    assert!(
        !dir.path().join("docs/backlog.md").exists(),
        "render printed the page it also wrote"
    );
}

#[test]
fn render_write_writes_the_page_the_check_then_accepts() {
    let (dir, payload) = project(&[issue(1, &["priority: next", "effort: days"])]);
    let issues = payload.display().to_string();

    let (code, out, err) = run(
        dir.path(),
        &["backlog", "render", "--issues", &issues, "--write"],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("wrote docs/backlog.md (1 issue)"), "{out}");

    let page = std::fs::read_to_string(dir.path().join("docs/backlog.md")).unwrap();
    assert!(page.contains("## priority: next (1)"), "{page}");
    assert!(page.ends_with("|\n"), "{page:?}");
}

#[test]
fn check_passes_when_every_issue_is_rated() {
    let (dir, payload) = project(&[
        issue(1, &["priority: now", "effort: small"]),
        issue(2, &["priority: later", "effort: days"]),
    ]);
    let (code, out, err) = run(
        dir.path(),
        &[
            "backlog",
            "check",
            "--issues",
            &payload.display().to_string(),
        ],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("every open issue carries a priority and an effort (2 issues)"),
        "{out}"
    );
}

#[test]
fn check_fails_and_names_each_unrated_issue() {
    let (dir, payload) = project(&[issue(3, &[]), issue(4, &["priority: now"])]);
    let (code, out, err) = run(
        dir.path(),
        &[
            "backlog",
            "check",
            "--issues",
            &payload.display().to_string(),
        ],
    );
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("#3: no `priority:` label"), "{err}");
    assert!(err.contains("#3: no `effort:` label"), "{err}");
    assert!(err.contains("#4: no `effort:` label"), "{err}");
    assert!(!err.contains("#4: no `priority:` label"), "{err}");
}

#[test]
fn a_missing_payload_is_a_refusal_not_a_usage_error() {
    let (dir, _) = project(&[]);
    let (code, out, err) = run(dir.path(), &["backlog", "render", "--issues", "nope.json"]);
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("nope.json"), "{err}");
}

#[test]
fn an_unknown_action_is_usage() {
    let (dir, _) = project(&[]);
    let (code, _, err) = run(dir.path(), &["backlog", "nope"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("usage: scaffold-release backlog"), "{err}");
}
