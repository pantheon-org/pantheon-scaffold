//! `options.plumberComments`: the findings the Plumber gate does not block on are shown where a review sees them, as one rolling issue for
//! what is on main and one comment on each pull request from the same repository. On by default; off keeps the findings in the Security tab.
//! pkl/Builtins/plumber/tests/plumber-comments.feature shows it through the runner. The scripts run here against a fake `gh`.

use scaffold_core::workflow_path;
use scaffold_package_tests::parse_yaml;
use scaffold_package_tests::pkg::{actionlint, content, eval, mode, paths, root};
use scaffold_package_tests::repo::temp_dir;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const ISSUES_SCRIPT: &str = ".github/scripts/plumber-file-issues.sh";
const COMMENT_SCRIPT: &str = ".github/scripts/plumber-assemble-comment.sh";

fn config(options: &str, layout: &str) -> String {
    format!(
        "amends \"file://{root}/pkl/Config.pkl\"\nimport \"file://{root}/pkl/Builtins.pkl\"\n\
         options {{ ecosystem = \"typescript\"; runnerVersion = \"0.4.0\"; checksSummary = false; {options} {layout} }}\n\
         workflows {{ ...Builtins.standardWorkflows(options) }}\nfiles {{ ...Builtins.standardFiles(options); ...Builtins.toolingFiles(options) }}\n",
        root = root().to_string_lossy()
    )
}

fn try_render(options: &str, layout: &str) -> Result<Value, String> {
    let dir = temp_dir();
    let path = dir.path().join("plumber-comments.pkl");
    std::fs::write(&path, config(options, layout)).unwrap();
    eval(&path)
}

const SEPARATE: &str = "workflowLayout { [\"analysis\"] = \"separate\" }";

fn render(options: &str) -> Value {
    try_render(options, SEPARATE).unwrap_or_else(|e| panic!("{options}: {e}"))
}

fn plumber(contract: &Value) -> Value {
    parse_yaml(content(contract, workflow_path!("scan-plumber.yml"))).expect("the workflow parses")
}

fn steps(workflow: &Value) -> Vec<Value> {
    workflow["jobs"]["plumber"]["steps"]
        .as_array()
        .unwrap()
        .clone()
}

fn step<'a>(steps: &'a [Value], name: &str) -> &'a Value {
    steps
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("no step named {name}"))
}

#[test]
fn by_default_the_job_may_write_issues_and_comments_and_runs_the_two_scripts() {
    let contract = render("");
    let workflow = plumber(&contract);
    assert_eq!(
        workflow["jobs"]["plumber"]["permissions"],
        json!({
            "contents": "read",
            "security-events": "write",
            "issues": "write",
            "pull-requests": "write"
        })
    );
    // The workflow itself stays read-only: the write scopes are on the job.
    assert_eq!(workflow["permissions"], json!({"contents": "read"}));
    let steps = steps(&workflow);
    assert_eq!(
        step(&steps, "Keep the findings issue")["run"],
        json!("bash .github/scripts/plumber-file-issues.sh results.json")
    );
    assert_eq!(
        step(&steps, "Assemble the pull request comment")["run"],
        json!("bash .github/scripts/plumber-assemble-comment.sh results.json")
    );
    for path in [ISSUES_SCRIPT, COMMENT_SCRIPT] {
        assert_eq!(mode(&contract, path), "0755", "{path}");
    }
}

#[test]
fn the_issue_is_kept_on_a_push_or_a_schedule_and_never_on_a_pull_request() {
    let steps = steps(&plumber(&render("")));
    let issue = step(&steps, "Keep the findings issue");
    assert_eq!(
        issue["if"],
        json!("!cancelled() && github.event_name != 'pull_request'")
    );
    // Filing never blocks a pull request or the Critical gate.
    assert_eq!(issue["continue-on-error"], json!(true));
}

#[test]
fn the_comment_skips_forks_and_dependabot_and_they_get_a_notice() {
    let steps = steps(&plumber(&render("")));
    for name in [
        "Assemble the pull request comment",
        "Find the Plumber comment",
        "Post or update the Plumber comment",
    ] {
        let guard = step(&steps, name)["if"].as_str().unwrap().to_owned();
        assert!(
            guard.contains("github.event_name == 'pull_request'"),
            "{name}"
        );
        assert!(
            guard.contains("github.event.pull_request.head.repo.fork == false"),
            "{name}"
        );
        assert!(
            guard.contains("github.actor != 'dependabot[bot]'"),
            "{name}"
        );
        assert_eq!(
            step(&steps, name)["continue-on-error"],
            json!(true),
            "{name}"
        );
    }
    let notice = step(&steps, "Say why there is no comment");
    let guard = notice["if"].as_str().unwrap();
    // The notice is for exactly the pull requests the comment steps skip.
    assert!(guard.contains("head.repo.fork == true"), "{guard}");
    // The author, not `github.actor`: zizmor's bot-conditions audit flags an `==` on the actor as spoofable.
    assert!(
        guard.contains("github.event.pull_request.user.login == 'dependabot[bot]'"),
        "{guard}"
    );
    assert!(notice["run"].as_str().unwrap().contains("::notice::"));
}

#[test]
fn the_findings_are_shown_after_a_critical_finding_failed_the_gate() {
    // A failed step skips the steps after it unless they say otherwise, and a Critical finding is when the comment matters most.
    let steps = steps(&plumber(&render("")));
    for name in [
        "Keep the findings issue",
        "Assemble the pull request comment",
        "Find the Plumber comment",
        "Post or update the Plumber comment",
        "Say why there is no comment",
    ] {
        let guard = step(&steps, name)["if"].as_str().unwrap();
        assert!(guard.starts_with("!cancelled() && "), "{name}: {guard}");
    }
}

#[test]
fn the_comment_is_found_by_its_author_and_heading_and_updated_in_place() {
    let steps = steps(&plumber(&render("")));
    let find = step(&steps, "Find the Plumber comment");
    assert_eq!(find["with"]["comment-author"], json!("github-actions[bot]"));
    assert_eq!(find["with"]["body-includes"], json!("## Plumber"));
    let post = step(&steps, "Post or update the Plumber comment");
    assert_eq!(post["with"]["edit-mode"], json!("replace"));
    assert_eq!(post["with"]["body-path"], json!("comment.md"));
    assert_eq!(
        post["with"]["comment-id"],
        json!("${{ steps.find-comment.outputs.comment-id }}")
    );
    for s in [find, post] {
        let uses = s["uses"].as_str().unwrap();
        let sha = uses.split('@').nth(1).unwrap();
        assert_eq!(sha.len(), 40, "{uses}: pinned by commit");
    }
}

#[test]
fn the_gate_steps_are_unchanged_and_come_first() {
    let with = steps(&plumber(&render("")));
    let without = steps(&plumber(&render("plumberComments = false")));
    assert_eq!(with[..without.len()], without[..]);
}

#[test]
fn turned_off_the_job_is_what_it_was() {
    let contract = render("plumberComments = false");
    let workflow = plumber(&contract);
    assert_eq!(
        workflow["jobs"]["plumber"]["permissions"],
        json!({"contents": "read", "security-events": "write"})
    );
    let steps = steps(&workflow);
    assert_eq!(steps.len(), 3, "checkout, the action and the Critical gate");
    let all = paths(&contract);
    assert!(!all.contains(&ISSUES_SCRIPT.to_owned()));
    assert!(!all.contains(&COMMENT_SCRIPT.to_owned()));
    let text = content(&contract, workflow_path!("scan-plumber.yml"));
    assert!(!text.contains("rolling issue"), "{text}");
}

#[test]
fn the_header_says_where_the_findings_are_shown() {
    let on = content(&render(""), workflow_path!("scan-plumber.yml")).to_owned();
    let header: String = on.lines().take(30).collect::<Vec<_>>().join("\n");
    assert!(header.contains("rolling issue"), "{header}");
    assert!(header.contains("read-only token"), "{header}");
    assert!(
        header.contains("Generated by pantheon-scaffold"),
        "{header}"
    );
}

#[test]
fn without_plumber_there_are_no_scripts() {
    let all = paths(&render("without { \"plumber\" }"));
    assert!(!all.contains(&ISSUES_SCRIPT.to_owned()));
    assert!(!all.contains(&COMMENT_SCRIPT.to_owned()));
}

#[test]
fn the_merged_analysis_layout_carries_the_steps_and_the_permissions_on_the_job() {
    let contract = try_render("", "workflowLayout { [\"analysis\"] = \"merged\" }")
        .expect("the merged layout renders");
    let analysis = parse_yaml(content(&contract, workflow_path!("scan-analysis.yml")))
        .expect("analysis parses");
    let job = &analysis["jobs"]["plumber"];
    assert_eq!(job["permissions"]["issues"], json!("write"));
    assert_eq!(job["permissions"]["pull-requests"], json!("write"));
    assert!(
        job["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "Keep the findings issue")
    );
    // Only plumber writes: the other jobs read, and so does the workflow.
    assert_eq!(analysis["permissions"], json!({"contents": "read"}));
}

#[test]
fn no_run_block_is_longer_than_the_limit_of_the_ci_scripts_rule() {
    for step in steps(&plumber(&render(""))) {
        let Some(run) = step["run"].as_str() else {
            continue;
        };
        let code = run
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            .count();
        assert!(code <= 15, "{}: {code} lines", step["name"]);
    }
}

#[test]
fn the_rendered_workflow_passes_actionlint_with_and_without_the_comments() {
    for options in ["", "plumberComments = false", "plumberMinPoints = 90"] {
        let contract = render(options);
        let text = content(&contract, workflow_path!("scan-plumber.yml"));
        let report = actionlint(&[(workflow_path!("scan-plumber.yml"), text)]);
        assert_eq!(report, "", "{options}");
    }
}

// --- The scripts, against a fake `gh` -------------------------------------------------------------------------------------------------

fn script(contract: &Value, path: &str) -> String {
    content(contract, path).to_owned()
}

/// A scratch directory with the script, a report, a fake `gh` and the state the fake reads and writes: `issues.json` is what
/// `gh issue list` prints, `calls.log` is every call, `bodies/` the bodies it was sent, and `stored.md` what `gh issue view` prints.
struct Scratch {
    dir: tempfile::TempDir,
}

impl Scratch {
    fn new(script_path: &str, report: Option<&Value>, issues: &Value) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let contract = render("");
        let name = Path::new(script_path).file_name().unwrap();
        std::fs::write(dir.path().join(name), script(&contract, script_path)).unwrap();
        if let Some(report) = report {
            std::fs::write(dir.path().join("results.json"), report.to_string()).unwrap();
        }
        std::fs::write(dir.path().join("issues.json"), issues.to_string()).unwrap();
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let gh = dir.path().join("bin/gh");
        std::fs::write(&gh, FAKE_GH).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        Scratch { dir }
    }

    fn run(&self, script_path: &str) -> (i32, String, String) {
        let name = Path::new(script_path).file_name().unwrap();
        let path = format!(
            "{}:{}",
            self.dir.path().join("bin").display(),
            std::env::var("PATH").unwrap()
        );
        let out = Command::new("bash")
            .arg(name)
            .arg("results.json")
            .current_dir(self.dir.path())
            .env("PATH", path)
            .env("GITHUB_REPOSITORY", "pantheon-org/example")
            .env("RUN_URL", "https://example.test/run/1")
            .env("FAKE_DIR", self.dir.path())
            .output()
            .unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(name)).unwrap()
    }
}

/// `gh issue list` prints issues.json; `create` and `edit` keep the body they are sent (the `view` after it prints it back); `close` and `edit` log
/// their arguments. A failing `list` is `FAKE_LIST_FAILS`.
const FAKE_GH: &str = r##"#!/usr/bin/env bash
echo "$*" >> "$FAKE_DIR/calls.log"
mkdir -p "$FAKE_DIR/bodies"
body_file() { while [ $# -gt 0 ]; do [ "$1" = "--body-file" ] && { echo "$2"; return; }; shift; done; }
case "$1 $2" in
  "issue list") [ -n "${FAKE_LIST_FAILS:-}" ] && exit 1; cat "$FAKE_DIR/issues.json" ;;
  "issue create") cp "$(body_file "$@")" "$FAKE_DIR/bodies/new.md"; cp "$FAKE_DIR/bodies/new.md" "$FAKE_DIR/stored.md"; echo "https://github.com/pantheon-org/example/issues/42" ;;
  "issue edit") cp "$(body_file "$@")" "$FAKE_DIR/bodies/edit.md"; cp "$FAKE_DIR/bodies/edit.md" "$FAKE_DIR/stored.md" ;;
  "issue view") cat "$FAKE_DIR/stored.md" ;;
  "issue close") ;;
  *) echo "unexpected gh call: $*" >&2; exit 9 ;;
esac
"##;

fn report(counts: Value, losses: Value) -> Value {
    json!({"plumberScore": {"counts": counts, "codeLosses": losses}})
}

fn findings() -> Value {
    report(
        json!({"critical": 0, "high": 1, "medium": 2, "low": 0}),
        json!([
            {"code": "ISSUE-102", "severity": "medium", "count": 2},
            {"code": "ISSUE-101", "severity": "high", "count": 1}
        ]),
    )
}

fn clean() -> Value {
    report(
        json!({"critical": 0, "high": 0, "medium": 0, "low": 0}),
        json!([]),
    )
}

const TITLE: &str = "Plumber findings (High, Medium, Low)";

fn issue(number: u64, state: &str, body: &str) -> Value {
    json!({
        "number": number,
        "title": TITLE,
        "state": state,
        "body": body,
        "author": {"login": "app/github-actions", "is_bot": true}
    })
}

fn calls_of(s: &Scratch, verb: &str) -> usize {
    s.calls()
        .iter()
        .filter(|c| c.starts_with(&format!("issue {verb}")))
        .count()
}

#[test]
fn findings_and_no_issue_file_one_listing_the_controls_by_severity() {
    let s = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    let (code, out, err) = s.run(ISSUES_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(calls_of(&s, "create"), 1, "{:?}", s.calls());
    let body = s.body_named("new");
    assert!(body.contains("1 High, 2 Medium and 0 Low"), "{body}");
    let high = body.find("| High | `ISSUE-101` | 1 |").expect("high row");
    let medium = body
        .find("| Medium | `ISSUE-102` | 2 |")
        .expect("medium row");
    assert!(high < medium, "high first: {body}");
    assert!(body.contains("<!-- plumber-findings: "), "{body}");
    assert!(
        !body.contains("example.test/run"),
        "the body holds no run link: {body}"
    );
    // The created issue is read back.
    assert!(
        s.calls().iter().any(|c| c.starts_with("issue view 42")),
        "{:?}",
        s.calls()
    );
    // The title is the one the lookup uses, and no label that might not exist.
    let create = s
        .calls()
        .into_iter()
        .find(|c| c.starts_with("issue create"))
        .unwrap();
    assert!(create.contains(TITLE), "{create}");
    assert!(!create.contains("--label"), "{create}");
}

#[test]
fn a_critical_finding_is_not_in_the_issue() {
    let r = report(
        json!({"critical": 1, "high": 0, "medium": 0, "low": 1}),
        json!([
            {"code": "ISSUE-900", "severity": "critical", "count": 1},
            {"code": "ISSUE-300", "severity": "low", "count": 1}
        ]),
    );
    let s = Scratch::new(ISSUES_SCRIPT, Some(&r), &json!([]));
    assert_eq!(s.run(ISSUES_SCRIPT).0, 0);
    let body = s.body_named("new");
    assert!(body.contains("ISSUE-300"), "{body}");
    assert!(!body.contains("ISSUE-900"), "{body}");
}

#[test]
fn an_open_issue_with_the_same_body_is_left_alone() {
    let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    first.run(ISSUES_SCRIPT);
    let body = first.body_named("new");
    let s = Scratch::new(
        ISSUES_SCRIPT,
        Some(&findings()),
        &json!([issue(7, "OPEN", &body)]),
    );
    let (code, out, err) = s.run(ISSUES_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(
        calls_of(&s, "create") + calls_of(&s, "edit") + calls_of(&s, "close"),
        0,
        "{:?}",
        s.calls()
    );
}

#[test]
fn an_open_issue_is_refreshed_when_the_counts_change_and_not_duplicated() {
    let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    first.run(ISSUES_SCRIPT);
    let body = first.body_named("new");
    let more = report(
        json!({"critical": 0, "high": 3, "medium": 2, "low": 0}),
        json!([
            {"code": "ISSUE-102", "severity": "medium", "count": 2},
            {"code": "ISSUE-101", "severity": "high", "count": 3}
        ]),
    );
    let s = Scratch::new(
        ISSUES_SCRIPT,
        Some(&more),
        &json!([issue(7, "OPEN", &body)]),
    );
    assert_eq!(s.run(ISSUES_SCRIPT).0, 0);
    assert_eq!(calls_of(&s, "create"), 0, "{:?}", s.calls());
    assert_eq!(calls_of(&s, "edit"), 1, "{:?}", s.calls());
    assert!(s.body_named("edit").contains("| High | `ISSUE-101` | 3 |"));
}

#[test]
fn the_issue_is_closed_when_the_findings_are_gone_and_marked_so_they_come_back_as_a_new_one() {
    let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    first.run(ISSUES_SCRIPT);
    let body = first.body_named("new");
    let s = Scratch::new(
        ISSUES_SCRIPT,
        Some(&clean()),
        &json!([issue(7, "OPEN", &body)]),
    );
    let (code, out, err) = s.run(ISSUES_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(calls_of(&s, "close"), 1, "{:?}", s.calls());
    assert!(
        s.body_named("edit")
            .contains("<!-- plumber-findings: none -->")
    );
    // Findings come back: the newest issue is closed, with the fingerprint "none", so a new one is filed.
    let closed = s.body_named("edit");
    let again = Scratch::new(
        ISSUES_SCRIPT,
        Some(&findings()),
        &json!([issue(7, "CLOSED", &closed)]),
    );
    assert_eq!(again.run(ISSUES_SCRIPT).0, 0);
    assert_eq!(calls_of(&again, "create"), 1, "{:?}", again.calls());
}

#[test]
fn an_issue_a_person_closed_stays_closed_while_the_controls_are_the_same_and_a_new_one_is_filed_when_they_differ()
 {
    let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    first.run(ISSUES_SCRIPT);
    let body = first.body_named("new");
    let same = Scratch::new(
        ISSUES_SCRIPT,
        Some(&findings()),
        &json!([issue(7, "CLOSED", &body)]),
    );
    assert_eq!(same.run(ISSUES_SCRIPT).0, 0);
    assert_eq!(
        calls_of(&same, "create") + calls_of(&same, "edit"),
        0,
        "{:?}",
        same.calls()
    );
    // The counts change but not the controls: still the person's decision.
    let more = report(
        json!({"critical": 0, "high": 5, "medium": 2, "low": 0}),
        json!([
            {"code": "ISSUE-102", "severity": "medium", "count": 2},
            {"code": "ISSUE-101", "severity": "high", "count": 5}
        ]),
    );
    let counts = Scratch::new(
        ISSUES_SCRIPT,
        Some(&more),
        &json!([issue(7, "CLOSED", &body)]),
    );
    counts.run(ISSUES_SCRIPT);
    assert_eq!(calls_of(&counts, "create"), 0, "{:?}", counts.calls());
    // A new control: a new issue.
    let new_control = report(
        json!({"critical": 0, "high": 1, "medium": 2, "low": 1}),
        json!([
            {"code": "ISSUE-102", "severity": "medium", "count": 2},
            {"code": "ISSUE-101", "severity": "high", "count": 1},
            {"code": "ISSUE-777", "severity": "low", "count": 1}
        ]),
    );
    let differs = Scratch::new(
        ISSUES_SCRIPT,
        Some(&new_control),
        &json!([issue(7, "CLOSED", &body)]),
    );
    differs.run(ISSUES_SCRIPT);
    assert_eq!(calls_of(&differs, "create"), 1, "{:?}", differs.calls());
}

#[test]
fn an_issue_a_person_wrote_with_the_same_title_is_never_edited() {
    let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    first.run(ISSUES_SCRIPT);
    let body = first.body_named("new");
    let mut human = issue(7, "OPEN", &body);
    human["author"] = json!({"login": "someone", "is_bot": false});
    let no_marker = issue(8, "OPEN", "I am tracking Plumber by hand.");
    let s = Scratch::new(ISSUES_SCRIPT, Some(&clean()), &json!([human, no_marker]));
    assert_eq!(s.run(ISSUES_SCRIPT).0, 0);
    assert_eq!(
        calls_of(&s, "edit") + calls_of(&s, "close"),
        0,
        "{:?}",
        s.calls()
    );
}

#[test]
fn a_missing_or_unreadable_report_changes_nothing_and_does_not_fail() {
    for r in [None, Some(json!({"unexpected": true}))] {
        let first = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
        first.run(ISSUES_SCRIPT);
        let body = first.body_named("new");
        let s = Scratch::new(ISSUES_SCRIPT, r.as_ref(), &json!([issue(7, "OPEN", &body)]));
        let (code, out, err) = s.run(ISSUES_SCRIPT);
        assert_eq!(code, 0, "{out}{err}");
        assert!(format!("{out}{err}").contains("::warning::"), "{out}{err}");
        assert!(s.calls().is_empty(), "{:?}", s.calls());
    }
}

#[test]
fn a_listing_that_fails_files_nothing() {
    let s = Scratch::new(ISSUES_SCRIPT, Some(&findings()), &json!([]));
    let path = format!(
        "{}:{}",
        s.dir.path().join("bin").display(),
        std::env::var("PATH").unwrap()
    );
    let out = Command::new("bash")
        .arg("plumber-file-issues.sh")
        .arg("results.json")
        .current_dir(s.dir.path())
        .env("PATH", path)
        .env("GITHUB_REPOSITORY", "pantheon-org/example")
        .env("FAKE_DIR", s.dir.path())
        .env("FAKE_LIST_FAILS", "1")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        calls_of(&s, "create") + calls_of(&s, "edit") + calls_of(&s, "close"),
        0
    );
}

#[test]
fn a_code_that_is_not_a_plain_identifier_never_reaches_the_body() {
    let r = report(
        json!({"critical": 0, "high": 2, "medium": 0, "low": 0}),
        json!([
            {"code": "ISSUE-1", "severity": "high", "count": 1},
            {"code": "x | @someone <b>", "severity": "high", "count": 1}
        ]),
    );
    let s = Scratch::new(ISSUES_SCRIPT, Some(&r), &json!([]));
    let (code, out, err) = s.run(ISSUES_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    let body = s.body_named("new");
    assert!(body.contains("ISSUE-1"), "{body}");
    assert!(!body.contains("@someone"), "{body}");
    assert!(
        format!("{out}{err}").contains("Skipping 1 finding"),
        "{out}{err}"
    );
}

#[test]
fn the_comment_says_whether_a_critical_finding_blocks_and_counts_each_severity() {
    let r = report(
        json!({"critical": 1, "high": 1, "medium": 2, "low": 0}),
        json!([
            {"code": "ISSUE-900", "severity": "critical", "count": 1},
            {"code": "ISSUE-101", "severity": "high", "count": 1}
        ]),
    );
    let s = Scratch::new(COMMENT_SCRIPT, Some(&r), &json!([]));
    let (code, out, err) = s.run(COMMENT_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    let comment = s.text("comment.md");
    assert!(comment.starts_with("## Plumber\n"), "{comment}");
    assert!(
        comment.contains("**1 Critical finding(s)** block this pull request"),
        "{comment}"
    );
    assert!(comment.contains("| 1 | 1 | 2 | 0 |"), "{comment}");
    assert!(
        comment.contains("| Critical | `ISSUE-900` | 1 |"),
        "{comment}"
    );
    assert!(comment.contains("https://example.test/run/1"), "{comment}");

    let ok = Scratch::new(COMMENT_SCRIPT, Some(&clean()), &json!([]));
    assert_eq!(ok.run(COMMENT_SCRIPT).0, 0);
    let comment = ok.text("comment.md");
    assert!(comment.contains("No Critical findings"), "{comment}");
    assert!(!comment.contains("<details>"), "{comment}");
}

#[test]
fn the_comment_without_a_report_says_so_rather_than_keeping_old_findings() {
    let s = Scratch::new(COMMENT_SCRIPT, None, &json!([]));
    let (code, out, err) = s.run(COMMENT_SCRIPT);
    assert_eq!(code, 0, "{out}{err}");
    let comment = s.text("comment.md");
    assert!(comment.starts_with("## Plumber\n"), "{comment}");
    assert!(comment.contains("no report"), "{comment}");
}

#[test]
fn the_comment_lists_at_most_twenty_five_controls() {
    let losses: Vec<Value> = (0..40)
        .map(|i| json!({"code": format!("ISSUE-{i:03}"), "severity": "low", "count": 1}))
        .collect();
    let r = report(
        json!({"critical": 0, "high": 0, "medium": 0, "low": 40}),
        Value::Array(losses),
    );
    let s = Scratch::new(COMMENT_SCRIPT, Some(&r), &json!([]));
    assert_eq!(s.run(COMMENT_SCRIPT).0, 0);
    let comment = s.text("comment.md");
    assert_eq!(comment.matches("| Low | `ISSUE-").count(), 25, "{comment}");
    assert!(comment.contains("and 15 more controls"), "{comment}");
}

impl Scratch {
    fn body_named(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(format!("bodies/{name}.md"))).unwrap()
    }
}
