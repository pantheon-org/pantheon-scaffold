//! The backlog command, run the way the binary runs it: a checkout, a saved GraphQL payload, and the writers.
//! The payload is a file rather than a live tracker so the tests say the same thing on a machine with no `gh` and no network.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// One `repository.issues.nodes` entry: a type, the two fields when they are set, any labels, and a body that answers the
/// consumer-impact question and carries a definition of done, so only the tests about those sections see an issue without
/// one.
fn issue(
    number: u64,
    kind: &str,
    priority: Option<&str>,
    effort: Option<&str>,
    labels: &[&str],
) -> Value {
    let mut fields = Vec::new();
    if let Some(priority) = priority {
        fields.push(json!({"__typename": "IssueFieldSingleSelectValue", "field": {"name": "Priority"}, "value": priority}));
    }
    if let Some(effort) = effort {
        fields.push(json!({"__typename": "IssueFieldSingleSelectValue", "field": {"name": "Effort"}, "value": effort}));
    }
    json!({
        "number": number,
        "title": format!("issue {number}"),
        "url": format!("https://example.com/{number}"),
        "createdAt": "2026-12-14T01:00:00Z",
        "state": "OPEN",
        "issueType": {"name": kind},
        "body": "## Consumer impact\n\nNone: a test issue.\n\n## Acceptance criteria\n\n- [ ] It works.\n\n## Conditions of satisfaction\n\nThe outcome is visible.",
        "labels": {"nodes": labels.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()},
        "issueFieldValues": {"nodes": fields},
    })
}

/// Renovate's pinned Dependency Dashboard, which is not work: untyped, unrated and carrying Renovate's body signature.
fn dashboard(number: u64) -> Value {
    let mut node = issue(number, "Task", None, None, &[]);
    node["title"] = Value::from("Dependency Dashboard");
    node["issueType"] = Value::Null;
    node["isPinned"] = Value::from(true);
    node["body"] = Value::from(
        "This issue lists Renovate updates and detected dependencies. Read the [Dependency Dashboard](https://docs.renovatebot.com/key-concepts/dashboard/) docs to learn more.",
    );
    node
}

/// An issue closed with a reason. The body is embedded as JSON, so a line break in it is written `\\n` here, the way the
/// payload carries it.
fn closed(number: u64, reason: &str, body: &str) -> Value {
    json!({
        "number": number,
        "title": format!("issue {number}"),
        "url": format!("https://example.com/{number}"),
        "createdAt": "2026-12-14T01:00:00Z",
        "state": "CLOSED",
        "stateReason": reason,
        "body": body,
        "labels": {"nodes": []},
        "issueFieldValues": {"nodes": []},
    })
}

/// A checkout with `docs/` and the given issues saved as the payload `--issues` reads.
fn project(issues: &[Value]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    let payload = dir.path().join("issues.json");
    let page = json!({
        "data": {"repository": {"issues": {
            "pageInfo": {"hasNextPage": false, "endCursor": null},
            "nodes": issues,
        }}}
    });
    std::fs::write(&payload, page.to_string()).unwrap();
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
    let (dir, payload) = project(&[issue(1, "Task", Some("Urgent"), Some("Low"), &[])]);
    let issues = payload.display().to_string();

    let (code, out, err) = run(dir.path(), &["backlog", "render", "--issues", &issues]);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.starts_with("<!-- pantheon-scaffold:backlog -->\n# Backlog\n"),
        "the page is the runner's, marker line first: {out}"
    );
    assert!(out.contains("## Urgent (1)"), "{out}");
    assert!(
        out.contains(concat!(
            "| [#1](https://example.com/1) | ",
            "![Task](https://raw.githubusercontent.com/pantheon-org/pantheon-scaffold/main/docs/assets/pills/type-task.svg)",
            " | ",
            "![Low](https://raw.githubusercontent.com/pantheon-org/pantheon-scaffold/main/docs/assets/pills/effort-low.svg)",
            " |"
        )),
        "{out}"
    );
    assert!(
        !dir.path().join("docs/backlog.md").exists(),
        "render printed the page it also wrote"
    );
    assert!(
        !out.contains("Rendered on"),
        "the order is printed on demand, so it carries no stamp that ages: {out}"
    );
    assert!(
        !out.contains("--write"),
        "the printed page names no command that stores it: {out}"
    );
}

#[test]
fn render_refuses_the_write_flag_it_no_longer_has() {
    let (dir, payload) = project(&[issue(1, "Feature", Some("High"), Some("High"), &[])]);
    let issues = payload.display().to_string();

    let (code, out, err) = run(
        dir.path(),
        &["backlog", "render", "--issues", &issues, "--write"],
    );
    assert_eq!(code, 2, "{out}");
    assert!(err.contains("unexpected argument '--write' found"), "{err}");
    assert!(
        err.contains("Usage: scaffold-release backlog render"),
        "a removed flag is a usage error, and per-command help lists what is left: {err}"
    );
    assert!(!out.contains("## High (1)"), "{out}");
}

#[test]
fn check_passes_when_every_issue_is_rated() {
    let (dir, payload) = project(&[
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
        issue(2, "Bug", Some("Low"), Some("High"), &[]),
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
        out.contains("every open issue carries a type, a priority and an effort (2 issues)"),
        "{out}"
    );
}

#[test]
fn check_fails_and_names_each_unrated_issue() {
    let (dir, payload) = project(&[
        issue(3, "Task", None, None, &[]),
        issue(4, "Task", Some("Urgent"), None, &[]),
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
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("#3: no Priority field"), "{err}");
    assert!(err.contains("#3: no Effort field"), "{err}");
    assert!(err.contains("#4: no Effort field"), "{err}");
    assert!(!err.contains("#4: no Priority field"), "{err}");
}

#[test]
fn check_names_an_issue_with_no_type_and_one_still_carrying_a_retired_label() {
    let mut untyped = issue(5, "Task", Some("Low"), Some("Low"), &[]);
    untyped["issueType"] = Value::Null;
    let (dir, payload) = project(&[
        untyped,
        issue(6, "Feature", Some("Low"), Some("Low"), &["enhancement"]),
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
    assert_eq!(code, 1, "{out}");
    assert!(err.contains("#5: no issue type"), "{err}");
    assert!(
        err.contains("#6: label \"enhancement\" is retired"),
        "{err}"
    );
}

#[test]
fn check_names_a_change_with_no_consumer_impact_section_and_spares_a_spike() {
    let mut feature = issue(7, "Feature", Some("Low"), Some("Low"), &[]);
    feature["body"] = Value::from("## Gap\n\nSomething.");
    let mut spike = issue(8, "Spike", Some("Low"), Some("Low"), &[]);
    spike["body"] = Value::Null;
    let (dir, payload) = project(&[feature, spike]);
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
    assert!(err.contains("#7: no `## Consumer impact` section"), "{err}");
    assert!(!err.contains("#8:"), "{err}");
}

#[test]
fn check_names_a_work_issue_with_no_acceptance_criteria_or_conditions() {
    let mut prose = issue(7, "Task", Some("Low"), Some("Low"), &[]);
    prose["body"] = Value::from(
        "## Consumer impact\n\nNone.\n\n## Acceptance criteria\n\nprose only.\n\n## Conditions of satisfaction\n\n---",
    );
    let (dir, payload) = project(&[prose]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!(code, 1, "{out}");
    assert!(
        err.contains("#7: no `## Acceptance criteria` checkbox list"),
        "{err}"
    );
    assert!(
        err.contains("#7: no `## Conditions of satisfaction` answer"),
        "{err}"
    );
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
    assert!(err.contains("unrecognized subcommand 'nope'"), "{err}");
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
fn project_with_record(issues: &[Value]) -> (tempfile::TempDir, PathBuf) {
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
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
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
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
        closed(
            9,
            "NOT_PLANNED",
            "Duplicate of #12, which does the same work.\nSuperseded-by: #12",
        ),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
}

#[test]
fn check_accepts_a_not_planned_close_that_names_an_entry() {
    let (dir, payload) = project_with_record(&[
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
        closed(
            9,
            "NOT_PLANNED",
            "CodeQL cannot scan Rust.\nNot-doing: no-codeql-for-rust",
        ),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""));
    assert!(
        out.contains("every open issue carries a type, a priority and an effort"),
        "{out}"
    );
}

#[test]
fn check_fails_when_the_entry_a_close_names_does_not_exist() {
    let (dir, payload) = project_with_record(&[
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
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
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
        closed(9, "COMPLETED", "Done."),
    ]);
    let (code, _, err) = check(dir.path(), &payload);
    assert_eq!(code, 0, "{err}");
}

#[test]
fn render_leaves_a_closed_issue_off_the_page() {
    let (dir, payload) = project(&[
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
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

#[test]
fn check_leaves_the_dependency_dashboard_out_and_still_reports_a_pinned_work_issue() {
    let mut pinned = issue(4, "Task", None, None, &[]);
    pinned["isPinned"] = Value::from(true);
    let (dir, payload) = project(&[dashboard(3), pinned]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!(code, 1, "{out}");
    assert!(!err.contains("#3:"), "{err}");
    assert!(err.contains("#4: no Priority field"), "{err}");
}

#[test]
fn check_passes_with_the_dependency_dashboard_left_out_of_its_count() {
    let (dir, payload) = project(&[
        dashboard(3),
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("(1 issue)"), "{out}");
}

#[test]
fn a_dashboard_typed_issue_is_left_out_with_an_ordinary_title_and_body() {
    let (dir, payload) = project(&[
        issue(8, "Dashboard", None, None, &[]),
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!((code, err.as_str()), (0, ""), "{out}");
    assert!(out.contains("(1 issue)"), "{out}");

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
    assert!(!out.contains("issues/8"), "{out}");
}

#[test]
fn render_leaves_the_dependency_dashboard_off_the_page() {
    let (dir, payload) = project(&[
        dashboard(3),
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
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
    assert!(!out.contains("issues/3"), "{out}");
}

#[test]
fn check_leaves_the_backlog_issue_and_closed_issues_out_of_its_count() {
    let mut page = issue(5, "Task", None, None, &[]);
    page["issueType"] = Value::Null;
    page["body"] = Value::from("<!-- pantheon-scaffold:backlog -->\n# Backlog");
    let (dir, payload) = project(&[
        issue(1, "Task", Some("Urgent"), Some("Low"), &[]),
        page,
        closed(9, "COMPLETED", "Done."),
    ]);
    let (code, out, err) = check(dir.path(), &payload);
    assert_eq!(
        (code, err.as_str()),
        (0, ""),
        "the unrated backlog issue is not work: {out}"
    );
    assert!(out.contains("(1 issue)"), "{out}");
}
