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

/// An issue as `gh issue list --state all` prints a closed one. The body is embedded as JSON, so a line break in it is
/// written `\\n` here, the way the payload carries it.
fn closed(number: u64, reason: &str, body: &str) -> String {
    format!(
        r#"{{"number":{number},"title":"issue {number}","url":"https://example.com/{number}","createdAt":"2026-12-14T01:00:00Z","labels":[],"state":"CLOSED","stateReason":"{reason}","body":"{body}"}}"#
    )
}

/// One valid entry, so `Not-doing: no-codeql-for-rust` names something that exists.
const NOT_DOING: &str = r##"version: 1
entries:
  - id: no-codeql-for-rust
    what: CodeQL code scanning for this repository
    why: CodeQL has no Rust support, so it could only scan what zizmor already covers.
    decided: "2026-12-04"
    status: active
    reopen_if: CodeQL ships Rust support, or a Python consumer adopts the scaffold.
    decided_in:
      text: "#213"
      url: https://github.com/pantheon-org/pantheon-scaffold/pull/213
"##;

/// A checkout with the not-doing record written, for the checks that consult it. The schema is the repository's own, because
/// the record is validated before an id is trusted.
fn project_with_record(issues: &[String]) -> (tempfile::TempDir, PathBuf) {
    const SCHEMA: &str = include_str!("../../../docs/not-doing.schema.json");
    let (dir, payload) = project(issues);
    std::fs::write(dir.path().join("docs/not-doing.yaml"), NOT_DOING).unwrap();
    std::fs::write(dir.path().join("docs/not-doing.schema.json"), SCHEMA).unwrap();
    (dir, payload)
}

fn check(root: &Path, payload: &Path) -> (i32, String, String) {
    run(
        root,
        &[
            "backlog",
            "check",
            "--issues",
            &payload.display().to_string(),
        ],
    )
}

#[test]
fn check_fails_when_a_not_planned_close_names_no_not_doing_entry() {
    let (dir, payload) = project_with_record(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(9, "NOT_PLANNED", "We looked at this and did not do it."),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("#9"), "{err}");
    assert!(err.contains("Not-doing:"), "{err}");
    assert!(err.contains("Superseded-by:"), "{err}");
    assert!(err.contains("not-doing.yaml"), "{err}");
}

#[test]
fn check_accepts_a_not_planned_close_that_redirects_to_a_successor() {
    let (dir, payload) = project_with_record(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(
            9,
            "NOT_PLANNED",
            "Duplicate of #12, which does the same work.\\nSuperseded-by: #12",
        ),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
}

#[test]
fn check_accepts_a_not_planned_close_that_names_an_entry() {
    let (dir, payload) = project_with_record(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(
            9,
            "NOT_PLANNED",
            "CodeQL cannot scan Rust.\\nNot-doing: no-codeql-for-rust",
        ),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("every open issue carries a priority and an effort"),
        "{out}"
    );
}

#[test]
fn check_fails_when_the_entry_a_close_names_does_not_exist() {
    let (dir, payload) = project_with_record(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(9, "NOT_PLANNED", "Not-doing: no-such-entry"),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("#9"), "{err}");
    assert!(err.contains("no-such-entry"), "{err}");
}

#[test]
fn check_does_not_ask_a_completed_close_for_an_entry() {
    let (dir, payload) = project_with_record(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(9, "COMPLETED", "Done."),
    ]);
    let (code, _, err) = check(dir.path(), &payload);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn render_leaves_a_closed_issue_off_the_page() {
    let (dir, payload) = project(&[
        issue(1, &["priority: now", "effort: small"]),
        closed(9, "NOT_PLANNED", "Not-doing: no-codeql-for-rust"),
    ]);
    let (code, out, err) = run(
        dir.path(),
        &[
            "backlog",
            "render",
            "--issues",
            &payload.display().to_string(),
        ],
    );
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(out.contains("1 open"), "{out}");
    assert!(!out.contains("issues/9"), "{out}");
}
